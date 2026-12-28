#![doc = include_str!("../README.md")]

mod attrs;
mod html;
mod markdown;
mod render;

use std::path::PathBuf;

use attrs::{Edit, EditError};
use proc_macro::TokenStream;
use quote::quote;

/// rustdoc makes the children of a doc block scrollable, so formulas that are slightly taller
/// than their line would get a vertical scroll bar.
const STYLE: &str = ".docblock > :has(math) { overflow-y: hidden; padding-block: 0.2em; } \
                     .typst-block { margin-bottom: 0.75em; }";

/// Renders the Typst formulas in all doc comments of an item, including those on
/// fields, variants, methods and the contents of inline modules.
///
/// Inline formulas are written as `` `$...$` ``, blocks as code blocks with the
/// language `typst_render`.
///
/// Formulas are only rendered while rustdoc builds documentation. Other builds, including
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
        #[cfg_attr(all(doc, not(doctest)), ::rustdoc_typst::__render)]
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
            // Keep the item, so that only the formula is reported and not every use of the item.
            let error = error.into_compile_error();
            quote!(#item #error).into()
        }
    }
}

/// Renders the Typst formulas in a string of Markdown and expands to a string literal.
///
/// Attribute macros cannot be applied to `//!` comments. Use this macro there instead:
/// `#![doc = rustdoc_typst::typst!("Area: `$pi r^2$`")]`.
#[proc_macro]
pub fn typst(input: TokenStream) -> TokenStream {
    let literal = syn::parse_macro_input!(input as syn::LitStr);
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

/// The replacements that turn the formulas in `markdown` into HTML.
fn edits(markdown: &str) -> Result<Vec<Edit>, EditError> {
    let mut edits = Vec::new();
    let mut styles: Vec<String> = Vec::new();
    for formula in markdown::find(markdown) {
        let fail = |message| EditError {
            offset: formula.range.start,
            message,
        };
        let output = render::render(&formula.source, &cache_dir().map_err(fail)?).map_err(fail)?;
        let fragment = html::extract(&output, formula.kind).map_err(fail)?;
        if !fragment.css.is_empty() && !styles.contains(&fragment.css) {
            styles.push(fragment.css);
        }
        edits.push(Edit {
            range: formula.range,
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
