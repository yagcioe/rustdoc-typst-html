//! Finds and rewrites the doc attributes in a token stream.

use std::ops::Range;

use proc_macro2::TokenStream;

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
    let _ = (item, edit);
    todo!()
}
