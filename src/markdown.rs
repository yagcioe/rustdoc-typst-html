//! Finds Typst formulas in Markdown.

use std::ops::Range;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Inline,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Formula {
    /// Byte range of the whole construct: the code span with its backticks, or the
    /// code block from its opening to its closing fence, without a trailing newline.
    pub range: Range<usize>,
    /// Typst markup. Includes the dollar signs of inline formulas.
    pub source: String,
    pub kind: Kind,
}

/// Returns all formulas in the order in which they occur. Ranges do not overlap.
pub fn find(markdown: &str) -> Vec<Formula> {
    let text = Unindented::new(markdown);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_SMART_PUNCTUATION;

    let mut formulas = Vec::new();
    let mut block: Option<Formula> = None;
    // HTML cannot be put into the alt text of an image.
    let mut images = 0;
    for (event, range) in Parser::new_ext(&text.text, options).into_offset_iter() {
        match event {
            Event::Start(Tag::Image { .. }) => images += 1,
            Event::End(TagEnd::Image) => images -= 1,
            Event::Code(code) if images == 0 && is_inline_formula(&code) => {
                formulas.push(Formula {
                    range: text.original(range),
                    source: code.into_string(),
                    kind: Kind::Inline,
                });
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if is_typst(&info) => {
                block = Some(Formula {
                    range: text.original(range),
                    source: String::new(),
                    kind: Kind::Block,
                });
            }
            Event::Text(part) => {
                if let Some(block) = &mut block {
                    block.source.push_str(&part);
                }
            }
            Event::End(TagEnd::CodeBlock) => {
                formulas.extend(block.take().filter(|b| !b.source.trim().is_empty()));
            }
            _ => {}
        }
    }
    formulas
}

fn is_inline_formula(code: &str) -> bool {
    code.strip_prefix('$')
        .and_then(|rest| rest.strip_suffix('$'))
        .is_some_and(|body| !body.trim().is_empty())
}

fn is_typst(info: &str) -> bool {
    info.split(|c: char| c == ',' || c.is_whitespace()).next() == Some("typst_render")
}

/// The Markdown without the indentation common to all lines, which is what rustdoc parses.
/// With the space after `///` left in, an indentation of 3 would turn into a code block.
struct Unindented {
    text: String,
    /// Where each line starts, in `text` and in the original.
    lines: Vec<(usize, usize)>,
}

impl Unindented {
    fn new(markdown: &str) -> Self {
        let indent = crate::indentation(markdown);
        let mut text = String::with_capacity(markdown.len());
        let mut lines = Vec::new();
        let mut offset = 0;
        for line in markdown.split_inclusive('\n') {
            let spaces = line.bytes().take(indent).take_while(|&b| b == b' ').count();
            lines.push((text.len(), offset + spaces));
            text.push_str(&line[spaces..]);
            offset += line.len();
        }
        Self { text, lines }
    }

    /// Maps a non-empty range of `text` to the original, leaving out trailing whitespace.
    fn original(&self, range: Range<usize>) -> Range<usize> {
        let end = range.start + self.text[range.clone()].trim_end().len();
        self.position(range.start)..self.position(end - 1) + 1
    }

    fn position(&self, position: usize) -> usize {
        let line = self.lines.partition_point(|&(start, _)| start <= position) - 1;
        let (start, original) = self.lines[line];
        original + (position - start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text of each range together with the source and kind.
    fn found(input: &str) -> Vec<(&str, String, Kind)> {
        let formulas = find(input);
        assert!(
            formulas
                .windows(2)
                .all(|w| w[0].range.end <= w[1].range.start)
        );
        formulas
            .into_iter()
            .map(|f| (&input[f.range], f.source, f.kind))
            .collect()
    }

    fn inline<'a>(range: &'a str, source: &str) -> (&'a str, String, Kind) {
        (range, source.to_owned(), Kind::Inline)
    }

    fn block<'a>(range: &'a str, source: &str) -> (&'a str, String, Kind) {
        (range, source.to_owned(), Kind::Block)
    }

    #[test]
    fn inline_formulas() {
        assert_eq!(
            found(" Area `$pi r^2$`, ``$x_1$`` and ` $y$ `."),
            [
                inline("`$pi r^2$`", "$pi r^2$"),
                inline("``$x_1$``", "$x_1$"),
                inline("` $y$ `", "$y$"),
            ]
        );
        assert_eq!(
            found("`$a$ and $b$`"),
            [inline("`$a$ and $b$`", "$a$ and $b$")]
        );
    }

    #[test]
    fn other_code_spans() {
        assert_eq!(
            found("`$HOME` `$` `$$` `$ $` `x$` `a $x$` $x$ \\`$x$\\`"),
            []
        );
        assert_eq!(found("![`$x$`](a.png) <!-- `$x$` -->"), []);
    }

    #[test]
    fn blocks() {
        let input =
            " Sum:\n\n ```typst_render\n $ sum_(i=1)^n i $\n   indented\n\n end\n ```\n\n `$x$`";
        assert_eq!(
            found(input),
            [
                block(
                    "```typst_render\n $ sum_(i=1)^n i $\n   indented\n\n end\n ```",
                    "$ sum_(i=1)^n i $\n  indented\n\nend\n"
                ),
                inline("`$x$`", "$x$"),
            ]
        );
    }

    #[test]
    fn info_strings_and_fences() {
        for input in [
            "~~~typst_render\n$x$\n~~~",
            "```typst_render,ignore\n$x$\n```",
            "``` typst_render extra\n$x$\n```",
            "````typst_render\n$x$\n````",
        ] {
            assert_eq!(found(input), [block(input, "$x$\n")]);
        }
        assert_eq!(
            found("```typst_render\n$x$"),
            [block("```typst_render\n$x$", "$x$")]
        );
        assert_eq!(found("```typst_renderer\n$x$\n```"), []);
        assert_eq!(found("```rust,typst_render\n$x$\n```"), []);
    }

    #[test]
    fn empty_blocks() {
        assert_eq!(found("```typst_render\n```"), []);
        assert_eq!(found(" ```typst_render\n\n   \n ```\n"), []);
    }

    #[test]
    fn other_blocks_stay_untouched() {
        for input in [
            " ```rust\n let a = \"`$x$`\";\n ```",
            " ```\n `$x$`\n ```",
            " Text\n\n     `$x$`\n     ```typst_render\n     $x$\n     ```",
            " ````text\n ```typst_render\n $x$\n ```\n ````",
        ] {
            assert_eq!(found(input), [], "{input}");
        }
    }

    #[test]
    fn indentation_is_relative_to_the_comment() {
        // Three spaces after the one from `///` are not yet an indented code block.
        assert_eq!(found(" a\n\n    `$x$`"), [inline("`$x$`", "$x$")]);
        assert_eq!(
            found(" a\n\n    ```typst_render\n    $x$\n    ```"),
            [block("```typst_render\n    $x$\n    ```", "$x$\n")]
        );
    }

    #[test]
    fn containers() {
        let input = " # Head `$h$`\n\n - item `$l$`\n\n   ```typst_render\n   $b$\n   ```\n - [x] ~~`$t$`~~\n\n | `$a$` | `$\\|x\\|$` |\n |-------|---------|\n | 1     | `$c$`   |\n\n [`$k$`](url) note[^1]\n\n [^1]: `$f$`\n\n > ~~~typst_render\n > $q$\n > ~~~\n";
        assert_eq!(
            found(input),
            [
                inline("`$h$`", "$h$"),
                inline("`$l$`", "$l$"),
                block("```typst_render\n   $b$\n   ```", "$b$\n"),
                inline("`$t$`", "$t$"),
                inline("`$a$`", "$a$"),
                inline("`$\\|x\\|$`", "$|x|$"),
                inline("`$c$`", "$c$"),
                inline("`$k$`", "$k$"),
                inline("`$f$`", "$f$"),
                block("~~~typst_render\n > $q$\n > ~~~", "$q$\n"),
            ]
        );
    }

    #[test]
    fn non_ascii() {
        assert_eq!(
            found(" Fläche 🎉 `$α + \"Maß\"$`\n ```typst_render\n $ π $\n ```\n ü"),
            [
                inline("`$α + \"Maß\"$`", "$α + \"Maß\"$"),
                block("```typst_render\n $ π $\n ```", "$ π $\n"),
            ]
        );
    }

    #[test]
    fn crlf() {
        assert_eq!(
            found(
                " a `$x$`\r\n\r\n ```typst_render\r\n $ y $\r\n z\r\n ```\r\n\r\n `$a\r\n b$`\r\n"
            ),
            [
                inline("`$x$`", "$x$"),
                block("```typst_render\r\n $ y $\r\n z\r\n ```", "$ y $\nz\n"),
                // pulldown-cmark turns each of the two bytes into a space.
                inline("`$a\r\n b$`", "$a  b$"),
            ]
        );
    }
}
