//! Builds the documentation of `tests/fixture` with Cargo.
//!
//! All tests except those that run without Typst need the installed `typst`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const NO_TYPST: &str = "does-not-exist";

/// Number of formulas in the fixture, all of them different.
const FORMULAS: usize = 12;

/// Parts of the Typst sources that must not appear in the generated pages.
const SOURCES: &[&str] = &[
    "sum_(i=1)",
    "product_(j=1)",
    "pi r^2",
    "in RR^+",
    "2 dot r",
    "beta_1",
    "integral_0^1",
    "sum_(k=0)",
    "sqrt(a^2",
    "a_1 * [b]",
    "cases(",
    "mat(1",
    "typst_render",
];

/// A copy of the fixture in its own directory, with its own target directory.
/// The directory is kept if the test fails.
struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("{name}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("src")).unwrap();

        let fixture = root.join("tests/fixture");
        fs::copy(fixture.join("src/lib.rs"), dir.join("src/lib.rs")).unwrap();
        // Use the same versions of the dependencies as the crate itself.
        fs::copy(root.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();

        let manifest = fs::read_to_string(fixture.join("Cargo.toml")).unwrap();
        let relative = r#"path = "../..""#;
        assert!(manifest.contains(relative));
        let absolute = format!(
            r#"path = "{}", version = "{}""#,
            root.display().to_string().replace('\\', "/"),
            env!("CARGO_PKG_VERSION"),
        );
        fs::write(
            dir.join("Cargo.toml"),
            manifest.replace(relative, &absolute),
        )
        .unwrap();

        Self { dir }
    }

    fn cargo(&self, args: &[&str], typst: Option<&str>) -> Output {
        let mut command = Command::new(env!("CARGO"));
        command
            .args(args)
            .current_dir(&self.dir)
            .env("CARGO_TARGET_DIR", self.dir.join("target"))
            .env("CARGO_TERM_COLOR", "never")
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTDOCFLAGS")
            .env_remove("RUSTFLAGS")
            .env_remove("RUSTDOCFLAGS");
        if let Some(typst) = typst {
            command.env("TYPST", typst);
        }
        command.output().expect("cannot run cargo")
    }

    fn doc(&self, typst: Option<&str>) -> Output {
        self.cargo(&["doc", "--no-deps"], typst)
    }

    /// Names of the stored files, sorted.
    fn stored(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.dir.join("typst-doc")) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn page(&self, path: &str) -> String {
        let path = self.dir.join("target/doc/doc_fixture").join(path);
        fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }

    fn append_to_lib(&self, text: &str) {
        let path = self.dir.join("src/lib.rs");
        let mut lib = fs::read_to_string(&path).unwrap();
        lib.push_str(text);
        fs::write(path, lib).unwrap();
    }

    fn remove(self) {
        // Best effort: Windows may still hold a lock on a file.
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[track_caller]
fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "cargo failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        stderr(output),
    );
}

#[track_caller]
fn assert_failure(output: &Output) {
    assert!(
        !output.status.success(),
        "cargo succeeded unexpectedly\nstderr:\n{}",
        stderr(output),
    );
}

fn html_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            html_files(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "html") {
            files.push(path);
        }
    }
}

/// Checks the pages of the fixture. The source view in `target/doc/src` is left out.
#[track_caller]
fn assert_formulas_rendered(fixture: &Fixture) {
    let mut files = Vec::new();
    html_files(&fixture.dir.join("target/doc/doc_fixture"), &mut files);
    for file in files {
        let html = fs::read_to_string(&file).unwrap();
        for source in SOURCES {
            assert!(
                !html.contains(source),
                "{} contains the Typst source `{source}`",
                file.display(),
            );
        }
    }

    // The crate documentation precedes the lists of items, which also contain formulas.
    let index = fixture.page("index.html");
    let crate_docs = index.split("section-header").next().unwrap();
    assert!(crate_docs.contains("Crate formula:"));
    assert!(crate_docs.contains("<math"), "no formula in the crate docs");

    for (page, formulas) in [
        ("struct.Circle.html", 3),
        ("enum.Shape.html", 1),
        ("series/fn.integral.html", 1),
        ("explicit/index.html", 1),
        ("fn.exponential.html", 1),
        ("fn.table.html", 1),
        ("fn.markdown_characters.html", 1),
        ("fn.cases_and_matrix.html", 2),
    ] {
        let found = fixture.page(page).matches("<math").count();
        assert!(
            found >= formulas,
            "{page}: expected {formulas} formulas, found {found}",
        );
    }

    let doctest = fixture.page("fn.doctest_example.html");
    assert!(doctest.contains("the value $x$ stays as written"));
    assert!(!doctest.contains("<math"));
}

#[test]
fn renders_formulas_without_warnings() {
    let fixture = Fixture::new("render");
    let output = fixture.doc(None);
    assert_success(&output);
    assert!(!stderr(&output).contains("warning"), "{}", stderr(&output));
    assert_formulas_rendered(&fixture);
    assert_eq!(fixture.stored().len(), FORMULAS);
    fixture.remove();
}

#[test]
fn uses_stored_files_without_typst() {
    let fixture = Fixture::new("stored");
    assert_success(&fixture.doc(None));
    let stored = fixture.stored();
    assert_eq!(stored.len(), FORMULAS);

    assert_success(&fixture.cargo(&["clean", "--doc"], None));
    assert!(!fixture.dir.join("target/doc").exists());
    // A new modification time makes Cargo run the macros again.
    fixture.append_to_lib("\n");

    let output = fixture.doc(Some(NO_TYPST));
    assert_success(&output);
    assert!(stderr(&output).contains("Documenting doc-fixture"));
    assert_formulas_rendered(&fixture);
    assert_eq!(fixture.stored(), stored);
    fixture.remove();
}

#[test]
fn fails_without_typst_and_stored_files() {
    let fixture = Fixture::new("missing");
    let output = fixture.doc(Some(NO_TYPST));
    assert_failure(&output);

    // The names of the crates and of the macros do not count as a mention.
    let mut message = stderr(&output);
    for name in [
        "rustdoc-typst",
        "rustdoc_typst",
        "typst_doc",
        "typst_render",
        "typst-doc",
        "typst!",
    ] {
        message = message.replace(name, "");
    }
    assert!(
        message.to_lowercase().contains("typst"),
        "the error does not mention typst:\n{}",
        stderr(&output),
    );
    fixture.remove();
}

#[test]
fn reports_invalid_formula_at_its_line() {
    let fixture = Fixture::new("invalid");
    fixture.append_to_lib(concat!(
        "\n",
        "/// Broken.\n",
        "///\n",
        "/// Before `$nichtda + 1$` after.\n",
        "#[rustdoc_typst::typst_doc]\n",
        "pub fn broken() {}\n",
    ));
    let lib = fs::read_to_string(fixture.dir.join("src/lib.rs")).unwrap();
    let line = 1 + lib
        .lines()
        .position(|line| line.contains("nichtda"))
        .unwrap();

    let output = fixture.doc(None);
    assert_failure(&output);
    let message = stderr(&output).replace('\\', "/");
    assert!(message.contains("unknown variable"), "{message}");
    assert!(
        message.contains(&format!("src/lib.rs:{line}:")),
        "{message}"
    );
    fixture.remove();
}

#[test]
fn doctests_do_not_need_typst() {
    let fixture = Fixture::new("doctest");
    let output = fixture.cargo(&["test", "--doc"], Some(NO_TYPST));
    assert_success(&output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    assert!(fixture.stored().is_empty());
    fixture.remove();
}

#[test]
fn builds_do_not_need_typst() {
    let fixture = Fixture::new("build");
    assert_success(&fixture.cargo(&["build"], Some(NO_TYPST)));
    assert!(fixture.stored().is_empty());
    fixture.remove();
}

#[test]
fn package_contains_ignored_stored_files() {
    let fixture = Fixture::new("package");
    let path = fixture.dir.join("Cargo.toml");
    let manifest = fs::read_to_string(&path).unwrap();
    let manifest = manifest.replace("publish = false", "include = [\"/src\", \"/typst-doc\"]");
    fs::write(path, manifest).unwrap();

    assert_success(&fixture.doc(None));
    let stored = fixture.stored();
    assert_eq!(stored.len(), FORMULAS);

    fs::write(fixture.dir.join(".gitignore"), "/target\n/typst-doc\n").unwrap();
    for args in [&["init", "--quiet"][..], &["add", "."]] {
        let status = Command::new("git")
            .args(args)
            .current_dir(&fixture.dir)
            .status()
            .expect("cannot run git");
        assert!(status.success(), "git {args:?} failed");
    }

    let output = fixture.cargo(&["package", "--list", "--allow-dirty"], None);
    assert_success(&output);
    let list = String::from_utf8_lossy(&output.stdout).replace('\\', "/");
    for name in stored {
        let file = format!("typst-doc/{name}");
        assert!(
            list.lines().any(|line| line == file),
            "{file} not in:\n{list}"
        );
    }
    fixture.remove();
}
