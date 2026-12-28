# rustdoc-typst-html

Write [Typst](https://typst.app) in Rust doc comments: tables, lists, formulas,
scripting and graphics. While the documentation is built, Typst turns it into static
HTML, MathML and SVG. The generated pages need no JavaScript.

````rust
use rustdoc_typst_html::typst_doc;

#[typst_doc]
/// The area of a circle is `$A = pi r^2$`.
///
/// ```typst_render
/// #let area(r) = calc.round(calc.pi * r * r, digits: 2)
/// #table(
///   columns: 2,
///   [*Radius*], [*Area*],
///   ..range(1, 4).map(r => ([#r], [#area(r)])).flatten(),
/// )
///
/// #html.frame(circle(radius: 1cm, fill: aqua))
/// ```
pub fn circle_area(r: f64) -> f64 {
    std::f64::consts::PI * r * r
}
````

## Setup

1. Install Typst 0.15 (see the [installation instructions](https://github.com/typst/typst#installation))
   and check it with `typst --version`.
2. Add the dependency (Rust 1.85 or newer):

   ```sh
   cargo add rustdoc-typst-html
   ```

3. Put this attribute above the doc comment of each item that uses Typst:

   ```rust,ignore
   #[rustdoc_typst_html::typst_doc]
   ```

4. Run `cargo doc`.

The attribute covers the item and everything inside it: fields, variants, methods
and the contents of an inline module. It does not reach other items, so a struct
and its `impl` block each need their own.

The macro only runs Typst while documentation is built. `cargo build` and
`cargo test`, including doctests, do not need Typst. The dependency must keep the
name `rustdoc-typst-html`; renaming it in `Cargo.toml` does not work.

## Syntax

| What          | Written as                                       |
|---------------|--------------------------------------------------|
| Block         | a code block with the language `typst_render`    |
| Inline        | `` `$a^2 + b^2$` `` (a formula in backticks)     |

A `typst_render` block can contain any Typst markup, including `#let`, `#import` and
formulas. Shapes, drawings and other content that depends on page layout must be
wrapped in `#html.frame(..)`, which embeds them as SVG.

Other code, including Rust doctests that contain dollar signs, is not changed.
Invalid Typst code is a compile error that shows Typst's message.

## Crate and module documentation

An attribute macro cannot be applied to `//!` comments. Use the `typst!` macro,
which takes a string of Markdown:

```rust,ignore
#![doc = rustdoc_typst_html::typst!("Areas are computed as `$A = pi r^2$`.")]
```

It can be mixed with `//!` lines. Use a raw string (`r#"..."#`) if the text contains
quotes or backslashes.

Outside of documentation builds, the macro returns the text unchanged. It recognizes
such builds by the name of the running program, `rustdoc`. If that ever fails, the
Typst code appears as source text.

## Stored results and docs.rs

The output for each block or inline formula is stored in `typst-doc/` next to your
`Cargo.toml`, named by a hash of its source. Typst only runs if there is no stored file.

docs.rs has neither Typst nor network access. It can build your documentation
only if `typst-doc/` is part of the published crate and complete. A missing
file is a compile error there. There are two ways to achieve this.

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
      - name: Check that the results are in the package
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

Alternatively, commit `typst-doc/`. Run `cargo doc` after changing Typst code and
commit the new files. Publishing then needs no Typst. If your manifest has an
`include` list, it must contain `/typst-doc`. Files of code that no longer
exists stay until you delete the directory and rebuild.

## Configuration

The environment variable `TYPST` overrides the program to run (default: `typst`):

```sh
TYPST=/opt/typst/bin/typst cargo doc
```

## Limitations

- Typst's HTML export is experimental and its output can change.
- Outside of `#html.frame(..)`, the export ignores shapes and layout commands such as
  `#set text(size: ..)`.
- Stored files are reused after a Typst update. To render everything again,
  delete `typst-doc/`, run `cargo clean --doc` and rebuild.
- The same applies if Typst code imports another file and only that file changes.
- Cargo does not watch `typst-doc/`. After deleting it, `cargo clean --doc` is
  needed for the same reason.

## Comparison with KaTeX

For formulas alone, a common alternative is to add KaTeX to the pages with rustdoc's
`--html-in-header` option, which typesets LaTeX formulas with JavaScript in the
reader's browser. rustdoc-typst-html renders when the documentation
is built, so pages need no scripts, but Typst must be installed wherever new code is
rendered.

## License

Licensed under either of the
[Apache License, Version 2.0](https://www.apache.org/licenses/LICENSE-2.0) or the
[MIT license](https://opensource.org/license/mit), at your option.
