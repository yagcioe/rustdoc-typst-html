//! Renders Typst markup to HTML with the installed `typst`, or takes it from the cache.

use std::path::Path;

/// Returns the complete HTML document that Typst produces for `source`.
///
/// Results are stored in `cache_dir`; Typst only runs if there is no stored result.
pub fn render(source: &str, cache_dir: &Path) -> Result<String, String> {
    let _ = (source, cache_dir);
    todo!()
}
