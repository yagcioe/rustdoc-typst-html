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
    let _ = (typst_html, kind);
    todo!()
}
