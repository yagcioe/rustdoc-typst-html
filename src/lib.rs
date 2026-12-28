#![doc = include_str!("../README.md")]

mod attrs;
mod html;
mod markdown;
mod render;

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use attrs::{Edit, EditError};
use proc_macro::TokenStream;
use quote::quote;

/// rustdoc makes the children of a doc block scrollable, so content that is slightly taller
/// than its line would get a vertical scroll bar.
const STYLE: &str = ".docblock > :has(math), .docblock > .typst-block \
                     { overflow-y: hidden; padding-block: 0.2em; } \
                     .typst-block { margin-bottom: 0.75em; }";

/// Renders the Typst code in all doc comments of an item, including those on
/// fields, variants, methods and the contents of inline modules.
///
/// Any Typst markup can be written in code blocks with the language `typst_render`, inline
/// formulas as `` `$...$` ``.
///
/// Typst only runs while rustdoc builds documentation. Other builds, including
/// doctests, get the item unchanged and do not need Typst.
#[proc_macro_attribute]
pub fn typst_doc(args: TokenStream, item: TokenStream) -> TokenStream {
    let item = proc_macro2::TokenStream::from(item);
    if !args.is_empty() {
        let error = syn::Error::new(
            proc_macro2::Span::call_site(),
            "`typst_doc` takes no arguments",
        )
        .into_compile_error();
        return quote!(#error #item).into();
    }
    // A macro cannot see the `cfg` of the crate that uses it, but the compiler can. rustdoc
    // also sets `doc` when it collects doctests.
    quote! {
        #[cfg_attr(all(doc, not(doctest)), ::rustdoc_typst_html::__render)]
        #item
    }
    .into()
}

/// Implementation detail of [`macro@typst_doc`].
#[doc(hidden)]
#[proc_macro_attribute]
pub fn __render(_args: TokenStream, item: TokenStream) -> TokenStream {
    let item = proc_macro2::TokenStream::from(item);
    match attrs::rewrite(item.clone(), &mut edits) {
        Ok(tokens) => tokens.into(),
        Err(error) => {
            // Keep the item, so that only the Typst code is reported and not every use of the item.
            let error = error.into_compile_error();
            quote!(#item #error).into()
        }
    }
}

/// Renders the Typst code in a string of Markdown and expands to a string literal.
///
/// Attribute macros cannot be applied to `//!` comments. Use this macro there instead:
/// `#![doc = rustdoc_typst_html::typst!("Area: `$pi r^2$`")]`.
///
/// Like [`macro@typst_doc`], this only renders while rustdoc builds documentation. Other
/// builds get the text unchanged.
#[proc_macro]
pub fn typst(input: TokenStream) -> TokenStream {
    let literal = syn::parse_macro_input!(input as syn::LitStr);
    if !builds_docs(std::env::args_os()) {
        return quote!(#literal).into();
    }
    let mut text = literal.value();
    match edits(&text) {
        Ok(edits) => {
            for edit in edits.into_iter().rev() {
                text.replace_range(edit.range, &edit.text);
            }
            quote!(#text).into()
        }
        Err(error) => syn::Error::new(literal.span(), error.message)
            .into_compile_error()
            .into(),
    }
}

/// Whether `args` are those of a rustdoc process that does not collect doctests.
///
/// `#[doc = ..]` only accepts a macro that expands to a literal, so `typst!` cannot leave the
/// decision to a `cfg` as `typst_doc` does. Macros run in the process of the compiler.
fn builds_docs(args: impl IntoIterator<Item = OsString>) -> bool {
    let mut args = args.into_iter();
    let is_rustdoc = args
        .next()
        .is_some_and(|program| Path::new(&program).file_stem() == Some("rustdoc".as_ref()));
    is_rustdoc && !args.any(|arg| arg == "--test" || file_contains_test_flag(&arg))
}

/// Cargo passes long command lines as `@path`, a file with one argument per line.
fn file_contains_test_flag(arg: &OsStr) -> bool {
    arg.to_str()
        .and_then(|arg| arg.strip_prefix('@'))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .is_some_and(|args| args.lines().any(|arg| arg == "--test"))
}

/// The replacements that turn the Typst code in `markdown` into HTML.
fn edits(markdown: &str) -> Result<Vec<Edit>, EditError> {
    let mut edits = Vec::new();
    let mut styles: Vec<String> = Vec::new();
    for snippet in markdown::find(markdown) {
        let fail = |message| EditError {
            offset: snippet.range.start,
            message,
        };
        let output = render::render(&snippet.source, &cache_dir().map_err(fail)?).map_err(fail)?;
        let fragment = html::extract(&output, snippet.kind).map_err(fail)?;
        if !fragment.css.is_empty() && !styles.contains(&fragment.css) {
            styles.push(fragment.css);
        }
        edits.push(Edit {
            range: snippet.range,
            text: fragment.html,
        });
    }
    if !edits.is_empty() {
        // rustdoc strips the common indentation of all lines, so new lines need it as well.
        let indent = " ".repeat(indentation(markdown));
        edits.push(Edit {
            range: markdown.len()..markdown.len(),
            text: format!("\n\n{indent}<style>{STYLE} {}</style>", styles.join(" ")),
        });
    }
    Ok(edits)
}

fn indentation(text: &str) -> usize {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0)
}

fn cache_dir() -> Result<PathBuf, String> {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .map(|dir| PathBuf::from(dir).join("typst-doc"))
        .ok_or_else(|| "`CARGO_MANIFEST_DIR` is not set; build the docs with Cargo".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(args: &[&str]) -> bool {
        builds_docs(args.iter().map(OsString::from))
    }

    #[test]
    fn detects_documentation_builds() {
        assert!(check(&["rustdoc", "--crate-name", "test"]));
        assert!(check(&["/usr/bin/rustdoc"]));
        #[cfg(windows)]
        assert!(check(&[r"C:\bin\rustdoc.exe", "src\\lib.rs"]));
        assert!(!check(&["rustdoc", "src/lib.rs", "--test"]));
        assert!(!check(&["rustc", "--crate-name", "rustdoc"]));
        assert!(!check(&["clippy-driver", "rustc"]));
        assert!(!check(&["rust-analyzer-proc-macro-srv"]));
        assert!(!check(&[]));
    }

    #[test]
    fn detects_doctests_in_argument_files() {
        let path =
            std::env::temp_dir().join(format!("rustdoc-typst-html-args-{}", std::process::id()));
        std::fs::write(&path, "src/lib.rs\n--test\n").unwrap();
        let arg = format!("@{}", path.display());
        let builds_docs = check(&["rustdoc", &arg]);
        std::fs::remove_file(path).unwrap();
        assert!(!builds_docs);
    }
}
