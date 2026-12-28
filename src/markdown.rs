//! Finds Typst formulas in Markdown.

use std::ops::Range;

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
    let _ = markdown;
    todo!()
}
