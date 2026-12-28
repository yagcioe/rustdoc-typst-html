# rustdoc-typst

Write math in Rust doc comments with [Typst](https://typst.app) syntax. While the
documentation is built, each formula is replaced by static MathML. The generated
pages need no JavaScript.

````rust
use rustdoc_typst::typst_doc;

#[typst_doc]
/// The area of a circle is `$A = pi r^2$`.
///
/// ```typst_render
/// $ A = integral_0^r 2 pi x dif x $
/// ```
pub fn circle_area(r: f64) -> f64 {
    std::f64::consts::PI * r * r
}
````

## Setup

1. Install Typst 0.15 (see the [installation instructions](https://github.com/typst/typst#installation))
   and check it with `typst --version`.
2. Add the dependency. rustdoc-typst is not on crates.io yet, so point to a local
   checkout:

   ```toml
   [dependencies]
   rustdoc-typst = { path = "../rustdoc-typst" }
   ```

   To publish your own crate, the dependency needs a version from a registry.

3. Put this attribute above the doc comment of each item that contains formulas:

   ```rust,ignore
   #[rustdoc_typst::typst_doc]
   ```

4. Run `cargo doc`.

The attribute covers the item and everything inside it: fields, variants, methods
and the contents of an inline module. It does not reach other items, so a struct
and its `impl` block each need their own.

The macro only renders formulas while documentation is built. `cargo build` and
`cargo test`, including doctests, do not need Typst. The dependency must keep the
name `rustdoc-typst`; renaming it in `Cargo.toml` does not work.

## Syntax

| What          | Written as                                       |
|---------------|--------------------------------------------------|
| Inline        | `` `$a^2 + b^2$` `` (a formula in backticks)     |
| Block         | a code block with the language `typst_render`    |

The content of a `typst_render` block is Typst markup, so the formula needs its
dollar signs. In Typst, `$ x $` (with spaces) is a displayed equation and `$x$`
is an inline one.

Other code, including Rust doctests that contain dollar signs, is not changed.
An invalid formula is a compile error that shows Typst's message.

## Crate and module documentation

An attribute macro cannot be applied to `//!` comments. Use the `typst!` macro,
which takes a string of Markdown:

```rust,ignore
#![cfg_attr(
    all(doc, not(doctest)),
    doc = rustdoc_typst::typst!("Areas are computed as `$A = pi r^2$`.")
)]
```

The condition has to be written out here. `not(doctest)` is needed because `doc` is
also set while doctests are collected; without it, `cargo test` would need Typst.

Use a raw string (`r#"..."#`) if the text contains quotes or backslashes. The
text in the macro appears only in documentation builds.

## Stored results and docs.rs

The output for each formula is stored in `typst-doc/` next to your `Cargo.toml`,
named by a hash of the formula. Typst only runs if there is no stored file.

docs.rs has neither Typst nor network access. It can build your documentation
only if `typst-doc/` is part of the published crate and complete. A missing
formula is a compile error there. There are two ways to achieve this.

### Render in CI

Keep `typst-doc/` out of the repository and add it to `.gitignore`:

```gitignore
/typst-doc
```

Cargo would then leave it out of the package, so name it in `include` in
`Cargo.toml`. `include` replaces the default file selection, so list everything
the crate needs:

```toml
[package]
include = ["/src", "/typst-doc", "/README.md", "/LICENSE*"]
```

Publish from a workflow, for example `.github/workflows/release.yml` in your repository:

```yaml
name: Release

on:
  push:
    tags: ["v*"]

permissions:
  contents: read

jobs:
  publish:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: typst-community/setup-typst@v5
        with:
          typst-version: "0.15.1"
      - run: rustup toolchain install stable --profile minimal
      - run: cargo +stable doc --no-deps
      - name: Check that the formulas are in the package
        run: cargo +stable package --list --allow-dirty | grep '^typst-doc/'
      - run: cargo +stable publish --allow-dirty
        env:
          CARGO_REGISTRY_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN }}
```

Do not cache `target/` in this job. Cargo would consider the documentation up to
date, skip the macro and leave `typst-doc/` empty. The check only confirms that
the directory is in the package, not that it is complete: `cargo doc` has to
document the same items as docs.rs does. If you configure features or targets
for docs.rs, pass the same ones here.

`--allow-dirty` is needed because the packaged files are not committed.

### Commit the results

Alternatively, commit `typst-doc/`. Run `cargo doc` after changing formulas and
commit the new files. Publishing then needs no Typst. If your manifest has an
`include` list, it must contain `/typst-doc`. Files of formulas that no longer
exist stay until you delete the directory and rebuild.

## Configuration

The environment variable `TYPST` overrides the program to run (default: `typst`):

```sh
TYPST=/opt/typst/bin/typst cargo doc
```

## Limitations

- Only formulas and simple text are supported, no diagrams or other graphics.
- Layout commands such as `#set text(size: ..)` have no effect.
- Typst's HTML export is experimental and its output can change.
- Stored files are reused after a Typst update. To render everything again,
  delete `typst-doc/`, run `cargo clean --doc` and rebuild.
- The same applies if a formula imports another file and only that file changes.
- Cargo does not watch `typst-doc/`. After deleting it, `cargo clean --doc` is
  needed for the same reason.

## Comparison with KaTeX

A common alternative is to add KaTeX to the pages with rustdoc's
`--html-in-header` option, which typesets LaTeX formulas with JavaScript in the
reader's browser. rustdoc-typst instead produces MathML when the documentation
is built, so pages need no scripts, but you write Typst and need it installed
wherever new formulas are rendered.

## License

Licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or
the [MIT license](LICENSE-MIT), at your option.
