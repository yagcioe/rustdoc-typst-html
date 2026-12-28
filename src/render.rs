//! Renders Typst markup to HTML with the installed `typst`, or takes it from the cache.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::{self, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use sha2::{Digest, Sha256};

/// Changing this invalidates all stored results.
const FORMAT_VERSION: &str = "1";

const HTML_NOTICE: &str = "warning: html export is under active development and incomplete";

/// Returns the complete HTML document that Typst produces for `source`.
///
/// Results are stored in `cache_dir`; Typst only runs if there is no stored result.
pub fn render(source: &str, cache_dir: &Path) -> Result<String, String> {
    let program = std::env::var_os("TYPST").unwrap_or_else(|| "typst".into());
    render_with(&program, source, cache_dir)
}

fn render_with(program: &OsStr, source: &str, cache_dir: &Path) -> Result<String, String> {
    let source = source.replace("\r\n", "\n");
    let path = cache_dir.join(format!("{}.html", hash(&source)));
    if let Ok(html) = fs::read_to_string(&path) {
        return Ok(html);
    }
    let html = compile(program, &source)?;
    if let Err(error) = store(&path, &html) {
        eprintln!(
            "rustdoc-typst-html: could not store {}: {error}",
            path.display()
        );
    }
    Ok(html)
}

fn hash(source: &str) -> String {
    Sha256::new()
        .chain_update(FORMAT_VERSION)
        .chain_update([0])
        .chain_update(source)
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn compile(program: &OsStr, source: &str) -> Result<String, String> {
    let name = program.to_string_lossy();
    let fail = |error: io::Error| format!("could not run `{name}`: {error}");
    let mut child = Command::new(program)
        .args([
            "compile",
            "--features",
            "html",
            "--format",
            "html",
            "-",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => format!(
                "this Typst code is not in `typst-doc` and `typst` was not found (tried `{name}`); \
                 install Typst or set `TYPST` to its path, or include the `typst-doc` directory"
            ),
            _ => fail(error),
        })?;
    // The handle is dropped right away, which closes the pipe. A write error is only
    // reported if the program claims success, as its own message says more.
    let written = child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(source.as_bytes());
    let output = child.wait_with_output().map_err(fail)?;
    let messages = without_html_notice(&String::from_utf8_lossy(&output.stderr));
    if !output.status.success() {
        return Err(if messages.is_empty() {
            format!("`{name}` failed with {}", output.status)
        } else {
            messages
        });
    }
    written.map_err(fail)?;
    if !messages.is_empty() {
        eprintln!("{messages}");
    }
    String::from_utf8(output.stdout).map_err(|_| format!("`{name}` did not produce UTF-8"))
}

fn without_html_notice(stderr: &str) -> String {
    let mut in_notice = false;
    let kept: Vec<&str> = stderr
        .lines()
        .filter(|line| {
            in_notice = *line == HTML_NOTICE
                || in_notice && (line.is_empty() || line.trim_start().starts_with("= hint:"));
            !in_notice
        })
        .collect();
    kept.join("\n").trim().to_owned()
}

/// Writes through a temporary file, so that other processes never see a partial result.
fn store(path: &Path, html: &str) -> io::Result<()> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    let dir = path.parent().expect("the path has a file name");
    fs::create_dir_all(dir)?;
    let temporary = dir.join(format!(
        ".{}-{}.tmp",
        process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = fs::write(&temporary, html).and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
        // Windows refuses to replace a file that is in use; then someone else has stored it.
        if path.is_file() {
            return Ok(());
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::thread;

    use super::*;

    const MISSING: &str = "rustdoc-typst-html-no-such-program";

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "rustdoc-typst-html-render-{}-{name}",
                process::id()
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn files(&self) -> Vec<String> {
            fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect()
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn run(program: &str, source: &str, cache_dir: &Path) -> Result<String, String> {
        render_with(OsStr::new(program), source, cache_dir)
    }

    #[test]
    fn hash_is_hex_sha256() {
        let hash = hash("$x$");
        assert_eq!(hash.len(), 64);
        assert!(hash.bytes().all(|b| b"0123456789abcdef".contains(&b)));
    }

    #[test]
    fn cache_hit_does_not_start_typst() {
        let dir = TempDir::new("hit");
        fs::write(dir.0.join(format!("{}.html", hash("$x$"))), "stored").unwrap();
        assert_eq!(run(MISSING, "$x$", &dir.0).unwrap(), "stored");
    }

    #[test]
    fn miss_without_typst_explains_what_to_do() {
        let dir = TempDir::new("missing");
        let error = run(MISSING, "$x$", &dir.0).unwrap_err();
        for part in ["typst-doc", "was not found", "install", "`TYPST`"] {
            assert!(error.contains(part), "{error}");
        }
        assert!(dir.files().is_empty());
    }

    #[test]
    fn renders_and_stores() {
        let dir = TempDir::new("render");
        let cache = dir.0.join("typst-doc");
        let html = run("typst", "$x$", &cache).unwrap();
        assert!(html.contains("<math"), "{html}");
        let stored = cache.join(format!("{}.html", hash("$x$")));
        assert_eq!(fs::read_to_string(stored).unwrap(), html);
        assert_eq!(fs::read_dir(&cache).unwrap().count(), 1);
        assert_eq!(run(MISSING, "$x$", &cache).unwrap(), html);
    }

    #[test]
    fn typst_errors_are_returned_and_not_cached() {
        let dir = TempDir::new("invalid");
        let error = run("typst", "$x$ #foo", &dir.0).unwrap_err();
        assert!(error.contains("unknown variable"), "{error}");
        assert!(!error.contains("html export"), "{error}");
        assert!(!error.contains("= hint: its behaviour"), "{error}");
        assert!(dir.files().is_empty());
    }

    #[test]
    fn early_exit_reports_the_program_error() {
        let dir = TempDir::new("early-exit");
        // rustc rejects the arguments without reading stdin, which breaks the pipe.
        let error = run("rustc", &"x".repeat(4 << 20), &dir.0).unwrap_err();
        assert!(error.contains("features"), "{error}");
        assert!(dir.files().is_empty());
    }

    #[test]
    fn only_the_html_notice_is_removed() {
        let stderr = "warning: unknown font family: a\r\n = hint: kept\r\n\r\n\
                      warning: html export is under active development and incomplete\r\n \
                      = hint: its behaviour may change at any time\r\n\r\n\
                      error: unknown variable: foo\r\n = hint: also kept\r\n";
        assert_eq!(
            without_html_notice(stderr),
            "warning: unknown font family: a\n = hint: kept\n\n\
             error: unknown variable: foo\n = hint: also kept"
        );
    }

    #[test]
    fn concurrent_renders_agree() {
        let dir = TempDir::new("threads");
        let results: Vec<String> = thread::scope(|scope| {
            let threads: Vec<_> = (0..16)
                .map(|_| scope.spawn(|| run("typst", "$a + b$", &dir.0).unwrap()))
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(results.iter().all(|html| *html == results[0]));
        assert_eq!(dir.files(), [format!("{}.html", hash("$a + b$"))]);
    }

    #[test]
    fn unwritable_cache_still_renders() {
        let dir = TempDir::new("unwritable");
        let file = dir.0.join("file");
        fs::write(&file, "").unwrap();
        assert!(run("typst", "$x$", &file).unwrap().contains("<math"));
        assert_eq!(dir.files(), ["file"]);
    }

    #[test]
    fn failed_rename_leaves_no_temporary_file() {
        let dir = TempDir::new("rename");
        let target = dir.0.join("target.html");
        fs::create_dir(&target).unwrap();
        assert!(store(&target, "html").is_err());
        assert_eq!(dir.files(), ["target.html"]);
    }

    #[test]
    fn line_endings_share_the_cache() {
        let dir = TempDir::new("crlf");
        fs::write(dir.0.join(format!("{}.html", hash("$\nx\n$"))), "stored").unwrap();
        assert_eq!(run(MISSING, "$\r\nx\r\n$", &dir.0).unwrap(), "stored");
    }
}
