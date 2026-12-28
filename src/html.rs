//! Turns Typst's HTML output into a fragment that can be placed in Markdown.

use crate::markdown::Kind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment {
    /// Single line of HTML that Markdown leaves unchanged.
    pub html: String,
    /// Contents of the document's `<style>` elements on a single line. May be empty.
    pub css: String,
}

pub fn extract(typst_html: &str, kind: Kind) -> Result<Fragment, String> {
    let (head, rest) = typst_html
        .split_once("<body")
        .ok_or("Typst's HTML output has no `<body>`")?;
    let body = rest
        .split_once('>')
        .and_then(|(_, rest)| rest.rsplit_once("</body>"))
        .ok_or("Typst's HTML output has an unclosed `<body>`")?
        .0
        .trim();
    if body.is_empty() {
        return Err(
            "Typst produced no visible output; shapes and other graphics need `#html.frame(..)`"
                .to_owned(),
        );
    }
    let html = match kind {
        Kind::Inline => escape(unwrap_paragraph(body)),
        Kind::Block => format!(r#"<div class="typst-block">{}</div>"#, escape(body)),
    };
    Ok(Fragment {
        html,
        css: css(head),
    })
}

fn unwrap_paragraph(body: &str) -> &str {
    body.strip_prefix("<p>")
        .and_then(|rest| rest.strip_suffix("</p>"))
        .filter(|inner| !inner.contains("</p>"))
        .unwrap_or(body)
}

fn css(head: &str) -> String {
    let mut css = String::new();
    for element in head.split("<style").skip(1) {
        let Some((_, content)) = element.split_once('>') else {
            continue;
        };
        let mut rest = content
            .split_once("</style>")
            .map_or(content, |(css, _)| css);
        while let Some((before, comment)) = rest.split_once("/*") {
            css.push_str(before);
            css.push(' ');
            rest = comment.split_once("*/").map_or("", |(_, after)| after);
        }
        css.push_str(rest);
        css.push(' ');
    }
    css.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Puts the HTML on one line and hides everything from Markdown that it would interpret.
fn escape(html: &str) -> String {
    let html = html.replace("\r\n", "\n");
    let mut out = String::with_capacity(html.len());
    // `Some` while inside a tag, holding the quote of the current attribute value.
    let mut tag: Option<Option<char>> = None;
    let mut preformatted = false;
    let mut chars = html.char_indices();
    while let Some((i, c)) = chars.next() {
        let line_break = matches!(c, '\n' | '\r');
        if line_break && preformatted && tag.is_none() {
            out.push_str("&#10;");
            continue;
        }
        let c = if line_break { ' ' } else { c };
        if let Some(quote) = &mut tag {
            match (*quote, c) {
                (None, '>') => tag = None,
                (None, '"' | '\'') => *quote = Some(c),
                (Some(open), _) if open == c => *quote = None,
                _ => {}
            }
            match c {
                '|' => out.push_str("&#124;"),
                _ => out.push(c),
            }
            continue;
        }
        match c {
            '<' => {
                if html[i..].starts_with("<pre") {
                    preformatted = true;
                } else if html[i..].starts_with("</pre") {
                    preformatted = false;
                }
                tag = Some(None);
                out.push(c);
            }
            '>' => out.push_str("&gt;"),
            '&' => match entity_len(&html[i..]) {
                Some(len) => {
                    out.push_str(&html[i..i + len]);
                    chars.nth(len - 2);
                }
                None => out.push_str("&amp;"),
            },
            '*' | '_' | '`' | '[' | ']' | '\\' | '~' | '$' | '|' | '!' | '^' | '#' | '\'' | '"'
            | '-' | '.' | ':' => out.push_str(&format!("&#{};", u32::from(c))),
            _ => out.push(c),
        }
    }
    out
}

/// Length of the character reference at the start of `text`, which begins with `&`.
fn entity_len(text: &str) -> Option<usize> {
    let end = text[1..].find(|c: char| !c.is_ascii_alphanumeric() && c != '#')? + 1;
    (end > 1 && text[end..].starts_with(';')).then_some(end + 1)
}

#[cfg(test)]
mod tests {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

    use super::*;

    const BLOCK: &str = include_str!("../tests/data/block.html");
    const CASES: &str = include_str!("../tests/data/cases.html");
    const INLINE: &str = include_str!("../tests/data/inline.html");
    const MARKDOWN_CHARS: &str = include_str!("../tests/data/markdown_chars.html");
    const MATRIX: &str = include_str!("../tests/data/matrix.html");
    const TEXT: &str = include_str!("../tests/data/text.html");

    fn cases() -> Vec<(&'static str, Kind)> {
        let mut cases = vec![
            (INLINE, Kind::Inline),
            (MARKDOWN_CHARS, Kind::Inline),
            (TEXT, Kind::Block),
        ];
        for data in [BLOCK, CASES, MATRIX] {
            cases.extend([(data, Kind::Inline), (data, Kind::Block)]);
        }
        cases
    }

    fn parse(markdown: &str) -> Vec<Event<'_>> {
        let options = Options::ENABLE_TABLES
            | Options::ENABLE_FOOTNOTES
            | Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_SMART_PUNCTUATION;
        Parser::new_ext(markdown, options).collect()
    }

    fn text_of(events: &[Event]) -> String {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Text(text) => Some(text.as_ref()),
                _ => None,
            })
            .collect()
    }

    fn strip_tags(html: &str) -> String {
        let body = html.split_once("<body>").unwrap().1;
        let body = body.split_once("</body>").unwrap().0;
        let mut parts = body.split('<');
        let mut text = parts.next().unwrap().to_owned();
        for part in parts {
            text.push_str(part.split_once('>').unwrap().1);
        }
        text
    }

    #[test]
    fn markdown_leaves_fragments_unchanged() {
        for (data, kind) in cases() {
            let html = extract(data, kind).unwrap().html;
            assert!(!html.contains(['\n', '\r']), "{html}");
            let markdown = format!("before {html} after");
            let events = parse(&markdown);
            for event in &events {
                assert!(
                    !matches!(
                        event,
                        Event::Code(_)
                            | Event::Start(
                                Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. }
                            )
                    ),
                    "{event:?} in {html}"
                );
            }
            assert_eq!(
                text_of(&events),
                format!("before {} after", strip_tags(data))
            );
        }
    }

    #[test]
    fn block_is_a_single_html_block() {
        for (data, kind) in cases() {
            if kind != Kind::Block {
                continue;
            }
            let html = extract(data, kind).unwrap().html;
            let markdown = format!(" {html}");
            let events = parse(&markdown);
            assert_eq!(events.first(), Some(&Event::Start(Tag::HtmlBlock)));
            assert_eq!(events.last(), Some(&Event::End(TagEnd::HtmlBlock)));
            assert!(
                events[1..events.len() - 1].iter().all(|event| match event {
                    Event::Html(_) => true,
                    // The leading space of the line.
                    Event::Text(text) => text.as_ref() == " ",
                    _ => false,
                }),
                "{events:?}"
            );
        }
    }

    #[test]
    fn unwraps_only_a_single_paragraph() {
        let inline = extract(INLINE, Kind::Inline).unwrap().html;
        assert!(inline.starts_with("<math>") && inline.ends_with("</math>"));
        let text = extract(TEXT, Kind::Inline).unwrap().html;
        assert!(text.starts_with("<p>"));
        let matrix = extract(MATRIX, Kind::Inline).unwrap().html;
        assert!(matrix.starts_with(r#"<math display="block">"#));
        let block = extract(INLINE, Kind::Block).unwrap().html;
        assert!(block.starts_with(r#"<div class="typst-block"><p>"#));
        let two = "<body><p>a</p><p>b</p></body>";
        assert_eq!(extract(two, Kind::Inline).unwrap().html, "<p>a</p><p>b</p>");
    }

    #[test]
    fn escapes_text_but_not_tags() {
        let data = "<body><a title=\"x|y  -> *z*\n\" data-a='>\"'>&lt;&#60;& a>b\r\nc|</a></body>";
        assert_eq!(
            extract(data, Kind::Inline).unwrap().html,
            "<a title=\"x&#124;y  -> *z* \" data-a='>\"'>&lt;&#60;&amp; a&gt;b c&#124;</a>"
        );
    }

    #[test]
    fn keeps_line_breaks_in_preformatted_text() {
        let data = "<body><pre\nid=\"a\">x\n  y\n\nz</pre>\n<p>a\nb</p></body>";
        assert_eq!(
            extract(data, Kind::Inline).unwrap().html,
            "<pre id=\"a\">x&#10;  y&#10;&#10;z</pre> <p>a b</p>"
        );
    }

    #[test]
    fn collects_css() {
        for (data, kind) in cases() {
            let css = extract(data, kind).unwrap().css;
            assert!(css.starts_with("mtable.right-align mtd, mtable"), "{css}");
            assert!(!css.contains("/*") && !css.contains('\n') && !css.contains("  "));
            assert!(css.ends_with("math-shift: inherit; }"), "{css}");
        }
        let two = "<head><style>a {}\n\n</style><style>/* x */b {}</style></head><body>y</body>";
        assert_eq!(extract(two, Kind::Inline).unwrap().css, "a {} b {}");
        assert_eq!(extract("<body>y</body>", Kind::Inline).unwrap().css, "");
    }

    #[test]
    fn rejects_missing_or_empty_body() {
        for data in ["", "<html></html>", "<body></body>", "<body> \n </body>"] {
            for kind in [Kind::Inline, Kind::Block] {
                assert!(!extract(data, kind).unwrap_err().is_empty());
            }
        }
    }
}
