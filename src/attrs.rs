//! Finds and rewrites the doc attributes in a token stream.

use std::ops::Range;

use proc_macro2::{Delimiter, Group, Literal, Span, TokenStream, TokenTree};

/// Replaces `range` in the text of a doc comment. An empty range inserts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditError {
    /// Byte offset in the text of the doc comment.
    pub offset: usize,
    pub message: String,
}

type EditFn<'a> = dyn FnMut(&str) -> Result<Vec<Edit>, EditError> + 'a;

/// Calls `edit` with the text of every doc comment in `item`, at any depth, and applies
/// the returned edits, which are sorted and do not overlap.
///
/// Consecutive `#[doc = "..."]` attributes form one doc comment; their values are joined
/// with `\n`. Attributes that no edit touches keep their tokens and spans. Errors point to
/// the attribute that contains the offset.
pub fn rewrite(
    item: TokenStream,
    edit: &mut dyn FnMut(&str) -> Result<Vec<Edit>, EditError>,
) -> syn::Result<TokenStream> {
    let mut errors = Vec::new();
    let (tokens, _) = walk(item, edit, &mut errors);
    match errors.into_iter().reduce(|mut all, error| {
        all.combine(error);
        all
    }) {
        Some(error) => Err(error),
        None => Ok(tokens),
    }
}

struct Attribute {
    /// `#`, `!` for the inner form, and the bracket group.
    tokens: Vec<TokenTree>,
    value: String,
    span: Span,
}

impl Attribute {
    /// Parses the attribute at the start of `tokens`.
    fn parse(tokens: &[TokenTree]) -> Option<Self> {
        let is_punct = |index: usize, c| matches!(tokens.get(index), Some(TokenTree::Punct(p)) if p.as_char() == c);
        if !is_punct(0, '#') {
            return None;
        }
        let len = if is_punct(1, '!') { 3 } else { 2 };
        let Some(TokenTree::Group(group)) = tokens.get(len - 1) else {
            return None;
        };
        if group.delimiter() != Delimiter::Bracket {
            return None;
        }
        let meta = flatten(group.stream());
        let [
            TokenTree::Ident(name),
            TokenTree::Punct(eq),
            TokenTree::Literal(literal),
        ] = &meta[..]
        else {
            return None;
        };
        if name != "doc" || eq.as_char() != '=' {
            return None;
        }
        let string: syn::LitStr = syn::parse2(TokenTree::from(literal.clone()).into()).ok()?;
        Some(Attribute {
            tokens: tokens[..len].to_vec(),
            value: string.value(),
            span: literal.span(),
        })
    }

    fn with_value(&self, value: &str) -> Vec<TokenTree> {
        let mut literal = Literal::string(value);
        literal.set_span(self.span);
        let mut tokens = self.tokens.clone();
        if let Some(TokenTree::Group(group)) = tokens.last_mut() {
            let stream = replace_literal(group.stream(), &literal);
            *group = rebuild(group, stream);
            group.set_span(self.span);
        }
        tokens
    }
}

/// The tokens with all None-delimited groups, as produced by `macro_rules!`, dissolved.
fn flatten(stream: TokenStream) -> Vec<TokenTree> {
    stream
        .into_iter()
        .flat_map(|token| match token {
            TokenTree::Group(group) if group.delimiter() == Delimiter::None => {
                flatten(group.stream())
            }
            token => vec![token],
        })
        .collect()
}

fn replace_literal(stream: TokenStream, literal: &Literal) -> TokenStream {
    stream
        .into_iter()
        .map(|token| match token {
            TokenTree::Literal(_) => literal.clone().into(),
            TokenTree::Group(group) => {
                rebuild(&group, replace_literal(group.stream(), literal)).into()
            }
            token => token,
        })
        .collect()
}

fn rebuild(group: &Group, stream: TokenStream) -> Group {
    let mut new = Group::new(group.delimiter(), stream);
    new.set_span(group.span());
    new
}

/// Returns the rewritten stream and whether it differs from the input.
fn walk(
    stream: TokenStream,
    edit: &mut EditFn,
    errors: &mut Vec<syn::Error>,
) -> (TokenStream, bool) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut output = Vec::with_capacity(tokens.len());
    let mut changed = false;
    let mut index = 0;
    while index < tokens.len() {
        if let Some(first) = Attribute::parse(&tokens[index..]) {
            let form = first.tokens.len();
            let mut comment = vec![first];
            index += form;
            while let Some(next) = Attribute::parse(&tokens[index..]) {
                if next.tokens.len() != form {
                    break;
                }
                comment.push(next);
                index += form;
            }
            changed |= rewrite_comment(&comment, edit, errors, &mut output);
            continue;
        }
        match &tokens[index] {
            TokenTree::Group(group) => {
                let (stream, inner_changed) = walk(group.stream(), edit, errors);
                output.push(if inner_changed {
                    rebuild(group, stream).into()
                } else {
                    group.clone().into()
                });
                changed |= inner_changed;
            }
            token => output.push(token.clone()),
        }
        index += 1;
    }
    (output.into_iter().collect(), changed)
}

/// Appends the attributes of one doc comment to `output`, returning whether any changed.
fn rewrite_comment(
    comment: &[Attribute],
    edit: &mut EditFn,
    errors: &mut Vec<syn::Error>,
    output: &mut Vec<TokenTree>,
) -> bool {
    let mut text = String::new();
    let mut starts = Vec::with_capacity(comment.len());
    for (index, attribute) in comment.iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        starts.push(text.len());
        text.push_str(&attribute.value);
    }
    let attribute_at = |offset| starts.partition_point(|&start| start <= offset) - 1;

    let edits = edit(&text).unwrap_or_else(|error| {
        let tokens: TokenStream = comment[attribute_at(error.offset)]
            .tokens
            .iter()
            .cloned()
            .collect();
        errors.push(syn::Error::new_spanned(tokens, error.message));
        Vec::new()
    });

    let mut copied = 0;
    let mut remaining = &edits[..];
    while let Some(edit) = remaining.first() {
        let first = attribute_at(edit.range.start);
        let mut last = attribute_at(edit.range.end);
        let mut count = 1;
        // Edits that share an attribute are applied together.
        while let Some(next) = remaining.get(count) {
            if attribute_at(next.range.start) > last {
                break;
            }
            last = attribute_at(next.range.end);
            count += 1;
        }

        let mut value = String::new();
        let mut position = starts[first];
        for edit in &remaining[..count] {
            value.push_str(&text[position..edit.range.start]);
            value.push_str(&edit.text);
            position = edit.range.end;
        }
        value.push_str(&text[position..starts[last] + comment[last].value.len()]);

        output.extend(comment[copied..first].iter().flat_map(|a| a.tokens.clone()));
        output.extend(comment[first].with_value(&value));
        copied = last + 1;
        remaining = &remaining[count..];
    }
    output.extend(comment[copied..].iter().flat_map(|a| a.tokens.clone()));
    !edits.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> TokenStream {
        source.parse().unwrap()
    }

    /// Replaces every occurrence of `from`.
    fn replace(from: &str, to: &str) -> impl Fn(&str) -> Vec<Edit> {
        move |text| {
            text.match_indices(from)
                .map(|(start, _)| Edit {
                    range: start..start + from.len(),
                    text: to.to_owned(),
                })
                .collect()
        }
    }

    fn comments(item: TokenStream) -> Vec<String> {
        let mut comments = Vec::new();
        rewrite(item, &mut |text| {
            comments.push(text.to_owned());
            Ok(Vec::new())
        })
        .unwrap();
        comments
    }

    /// Rewrites `source` and checks that every comment has exactly the edited text.
    fn check(source: &str, edits: impl Fn(&str) -> Vec<Edit>) -> TokenStream {
        let output = rewrite(parse(source), &mut |text| Ok(edits(text))).unwrap();
        let expected: Vec<String> = comments(parse(source))
            .into_iter()
            .map(|mut text| {
                for edit in edits(&text).into_iter().rev() {
                    text.replace_range(edit.range, &edit.text);
                }
                text
            })
            .collect();
        assert_eq!(comments(output.clone()), expected);
        output
    }

    fn assert_tokens(actual: TokenStream, expected: &str) {
        assert_eq!(actual.to_string(), parse(expected).to_string());
    }

    #[test]
    fn finds_comments_at_any_depth() {
        let source = "
            /// X item
            struct S { /// X field
                a: u8 }
            /// X tuple
            struct T(/// X tuple field
                u8);
            enum E { /// X variant
                A { /// X variant field
                    b: u8 } }
            impl S { /// X method
                fn f() {} }
            trait R { /// X trait method
                fn g(); }
            mod m { /// X in module
                fn h() {} }
        ";
        assert_eq!(comments(parse(source)).len(), 9);
        let output = check(source, replace("X", "Y"));
        assert_tokens(output, &source.replace('X', "Y"));
    }

    #[test]
    fn replaces_block_across_attributes() {
        let source = "
            /// before
            /// ```typst_render
            /// a + b
            /// ``` after
            /// last
            fn f() {}
        ";
        let output = check(source, |text| {
            let start = text.find("```").unwrap();
            let end = text.rfind("```").unwrap() + 3;
            vec![Edit {
                range: start..end,
                text: "<math>\n</math>".to_owned(),
            }]
        });
        assert_tokens(
            output,
            r#"#[doc = " before"] #[doc = " <math>\n</math> after"] #[doc = " last"] fn f() {}"#,
        );
    }

    #[test]
    fn joins_overlapping_clusters() {
        let source = "/// a[\n/// ]b[\n/// ]c X\n/// d\n/// X\nfn f() {}";
        check(source, |text| {
            let mut edits = replace("[\n ]", "-")(text);
            edits.extend(replace("X", "Y")(text));
            edits.sort_by_key(|edit| edit.range.start);
            edits
        });
    }

    #[test]
    fn edits_around_line_breaks() {
        let source = "/// ab\n/// cd\n/// ef\nfn f() {}";
        let length = " ab\n cd\n ef".len();
        for start in 0..=length {
            for end in start..=length {
                check(source, |_| {
                    vec![Edit {
                        range: start..end,
                        text: "1\n2".to_owned(),
                    }]
                });
            }
        }
    }

    #[test]
    fn two_edits_on_one_line() {
        let output = check("/// X and X\nfn f() {}", replace("X", "long"));
        assert_tokens(output, "/// long and long\nfn f() {}");
    }

    #[test]
    fn inserts_at_end() {
        let output = check("/// a\n/// b\nfn f() {}", |text| {
            vec![Edit {
                range: text.len()..text.len(),
                text: "\n\n <style></style>".to_owned(),
            }]
        });
        assert_tokens(
            output,
            r#"#[doc = " a"] #[doc = " b\n\n <style></style>"] fn f() {}"#,
        );
    }

    #[test]
    fn multi_line_value() {
        let source = "/** a X\n * b\n * X\n */\nfn f() {}";
        assert!(comments(parse(source))[0].contains('\n'));
        check(source, replace("X", "Y"));
    }

    #[test]
    fn raw_and_non_ascii_strings() {
        let source = r##"#[doc = r#"ä "π" X"#] #[doc = r"€ \X"] fn f() {}"##;
        let output = check(source, replace("X", "∑"));
        assert_eq!(comments(output), ["ä \"π\" ∑\n€ \\∑"]);
    }

    #[test]
    fn untouched_attributes_stay_identical() {
        let source = r##"#[doc = r#"raw"#] /// X
            /** block */
            fn f() {}"##;
        let output = check(source, replace("X", "Y"));
        assert_tokens(
            output,
            r##"#[doc = r#"raw"#] #[doc = " Y"] /** block */ fn f() {}"##,
        );
    }

    #[test]
    fn leaves_other_attributes_alone() {
        let source = r#"
            #[doc(hidden)]
            #[doc = include_str!("X.md")]
            #[deprecated = "X"]
            #[doc = 1]
            fn f() { let doc = "X"; }
        "#;
        let output = rewrite(parse(source), &mut |_| panic!("not a doc comment")).unwrap();
        assert_tokens(output, source);
    }

    #[test]
    fn inner_and_separate_comments_are_not_joined() {
        let source = "
            /// outer
            mod m {
                //! inner
                //! more
                /// next
                fn f() {}
            }
            #![doc = \"a\"] #[doc = \"b\"] #[inline] /// c
            fn g() {}
        ";
        assert_eq!(
            comments(parse(source)),
            [" outer", " inner\n more", " next", "a", "b", " c"]
        );
        let output = check(source, replace("inner", "X"));
        assert_tokens(output, &source.replace("inner", "X"));
    }

    #[test]
    fn keeps_none_delimited_groups() {
        let literal = TokenTree::from(Literal::string("X"));
        let wrapped = Group::new(Delimiter::None, literal.into());
        let mut meta = parse("doc =");
        meta.extend([TokenTree::from(wrapped)]);
        let mut item = parse("#");
        item.extend([TokenTree::from(Group::new(Delimiter::Bracket, meta))]);

        let output = rewrite(item, &mut |text| Ok(replace("X", "Y")(text))).unwrap();
        assert_eq!(comments(output.clone()), ["Y"]);
        let Some(TokenTree::Group(bracket)) = output.into_iter().nth(1) else {
            panic!("no bracket group");
        };
        assert!(matches!(
            bracket.stream().into_iter().nth(2),
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::None
        ));
    }

    #[test]
    fn combines_errors() {
        let source = "/// a\n/// b\nstruct S { /// ok\n a: u8, /// c\n b: u8 }";
        let error = rewrite(parse(source), &mut |text| {
            if text == " ok" {
                return Ok(Vec::new());
            }
            Err(EditError {
                offset: text.len(),
                message: format!("bad{text}"),
            })
        })
        .unwrap_err();
        let messages: Vec<String> = error.into_iter().map(|e| e.to_string()).collect();
        assert_eq!(messages, ["bad a\n b", "bad c"]);
    }
}
