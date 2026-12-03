//! Encrypted PDFs (finding 036): `tests/corpus/encrypted/` holds copies of
//! `two-columns/out/pandoc-typst.pdf` under every standard security handler revision
//! (RC4 40/128, AES-128, AES-256 R5/R6), with an empty or a set user password
//! (`usuario`), owner password `dono`, and with copying forbidden (`noextract`).
//!
//! Checks: a file with an empty user password converts without `--password`; the user
//! or the owner password opens the others; the Markdown is the plain file's, byte for
//! byte after the source line; the errors and warnings say what to do.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs `pdfsift [args]`; `None` when PDFium is not available.
fn pdfsift(args: &[&str]) -> Option<Run> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if stderr.contains("PDFium library not found") {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return None;
    }
    assert!(!stderr.contains("panicked"), "{args:?} panicked: {stderr}");
    Some(Run {
        code: out.status.code().expect("exit code"),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr,
    })
}

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

/// One encrypted file of the corpus.
struct File {
    name: String,
    path: String,
    /// It has a user password (`usuario`): nothing opens it without one.
    user: bool,
    /// Every permission off (`make.sh`): copying text is forbidden.
    noextract: bool,
}

/// Every encrypted file, sorted by name.
fn files() -> Vec<File> {
    let mut v: Vec<File> = std::fs::read_dir(corpus().join("encrypted"))
        .expect("tests/corpus/encrypted")
        .filter_map(|e| {
            let p = e.ok()?.path();
            if p.extension()? != "pdf" {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some(File {
                user: name.ends_with("-user"),
                noextract: name.ends_with("-noextract"),
                path: p.to_string_lossy().into_owned(),
                name,
            })
        })
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(v.len(), 11, "the encrypted corpus has 11 files (make.sh)");
    v
}

/// The Markdown without its first line (`<!-- pdfsift: source=<name> … -->`).
fn body(md: &str) -> &str {
    md.split_once('\n').map_or("", |(_, rest)| rest)
}

#[test]
fn every_variant_converts_like_the_plain_file() {
    let plain = corpus().join("generated/two-columns/out/pandoc-typst.pdf");
    let Some(reference) = pdfsift(&[plain.to_str().unwrap(), "--no-images"]) else {
        return;
    };
    assert_eq!(reference.code, 0, "{}", reference.stderr);
    let reference = body(&reference.stdout);
    assert!(
        reference.contains("Hifenização"),
        "unexpected reference output"
    );
    for f in files() {
        let p = f.path.as_str();
        let mut ways: Vec<Vec<&str>> = vec![
            vec![p, "--no-images", "--password", "usuario"],
            vec![p, "--no-images", "--password", "dono"],
        ];
        if !f.user {
            ways.push(vec![p, "--no-images"]);
        }
        for args in ways {
            let r = pdfsift(&args).expect("PDFium was found above");
            assert_eq!(r.code, 0, "{} {args:?}: {}", f.name, r.stderr);
            let source = format!("<!-- pdfsift: source={}.pdf ", f.name);
            assert!(r.stdout.starts_with(&source), "{}", f.name);
            assert_eq!(body(&r.stdout), reference, "{} {args:?}", f.name);
        }
    }
}

#[test]
fn a_needed_password_is_asked_for() {
    for f in files().into_iter().filter(|f| f.user) {
        let p = f.path.as_str();
        let Some(r) = pdfsift(&[p]) else { return };
        assert_eq!(r.code, 3, "{}", f.name);
        assert!(r.stdout.is_empty(), "{}", f.name);
        assert_eq!(
            r.stderr.trim_end(),
            format!("error: {p}: encrypted; rerun with --password <password>")
        );
        let r = pdfsift(&[p, "--password", "errada"]).unwrap();
        assert_eq!(r.code, 3, "{}", f.name);
        assert_eq!(
            r.stderr.trim_end(),
            format!("error: {p}: wrong password; rerun with the right --password")
        );
        for cmd in ["info", "toc", "dump", "blocks"] {
            let r = pdfsift(&[cmd, p]).unwrap();
            assert_eq!(r.code, 3, "{cmd} {}: {}", f.name, r.stderr);
            let r = pdfsift(&[cmd, p, "--password", "usuario"]).unwrap();
            assert_eq!(r.code, 0, "{cmd} {}: {}", f.name, r.stderr);
        }
    }
}

#[test]
fn a_wrong_password_on_a_file_that_needs_none_is_dropped() {
    for f in files().into_iter().filter(|f| !f.user) {
        let p = f.path.as_str();
        let Some(r) = pdfsift(&[p, "--no-images", "-q", "--password", "errada"]) else {
            return;
        };
        assert_eq!(r.code, 0, "{}: {}", f.name, r.stderr);
        assert!(r.stdout.contains("Hifenização"), "{}", f.name);
    }
    let p = corpus().join("encrypted/aes-256-owner.pdf");
    let p = p.to_str().unwrap();
    let r = pdfsift(&[p, "--no-images", "--password", "errada"]).unwrap();
    assert_eq!(
        r.stderr.trim_end(),
        format!(
            "warning: {p}: the --password given is wrong, but the file opens without one; \
             omit --password"
        )
    );
}

#[test]
fn copy_restriction_warns_but_converts() {
    for f in files() {
        let p = f.path.as_str();
        let pw = if f.user { "usuario" } else { "" };
        let Some(r) = pdfsift(&[p, "--no-images", "--password", pw]) else {
            return;
        };
        assert_eq!(r.code, 0, "{}: {}", f.name, r.stderr);
        assert!(r.stdout.contains("Hifenização"), "{}", f.name);
        if !f.noextract {
            assert!(r.stderr.is_empty(), "{}: {}", f.name, r.stderr);
            continue;
        }
        assert_eq!(
            r.stderr.trim_end(),
            format!(
                "warning: {p}: its owner forbids copying text; converted anyway, so check \
                 that you may use the content"
            )
        );
        // -q silences it; the owner password lifts the restriction; JSON keeps it.
        let r = pdfsift(&[p, "--no-images", "-q"]).unwrap();
        assert!(r.stderr.is_empty(), "{}: {}", f.name, r.stderr);
        let r = pdfsift(&[p, "--no-images", "--password", "dono"]).unwrap();
        assert!(r.stderr.is_empty(), "{}: {}", f.name, r.stderr);
        let r = pdfsift(&[p, "--json", "--no-images", "-q"]).unwrap();
        assert!(r.stdout.contains("forbids copying text"), "{}", f.name);
    }
}

#[test]
fn info_reports_encryption() {
    let field = |json: &str, key: &str| -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(json).expect("info --json")[key].clone()
    };
    for f in files() {
        let p = f.path.as_str();
        let mut args = vec!["info", p, "--json"];
        if f.user {
            args.extend(["--password", "usuario"]);
        }
        let Some(r) = pdfsift(&args) else { return };
        assert_eq!(r.code, 0, "{}: {}", f.name, r.stderr);
        assert_eq!(field(&r.stdout, "encrypted"), true, "{}", f.name);
        assert_eq!(field(&r.stdout, "password_required"), f.user, "{}", f.name);
        assert_eq!(
            field(&r.stdout, "copy_restricted"),
            f.noextract,
            "{}",
            f.name
        );
        if f.user {
            // The next commands carry a placeholder, never the password.
            let text = pdfsift(&["info", p, "--password", "usuario"])
                .unwrap()
                .stdout;
            assert!(
                text.contains("encrypted: yes; needs a password\n"),
                "{text}"
            );
            assert!(text.contains(" --password <password>\n"), "{text}");
            assert!(!text.contains("usuario"), "{text}");
        }
    }
    let plain = corpus().join("generated/two-columns/out/pandoc-typst.pdf");
    let r = pdfsift(&["info", plain.to_str().unwrap(), "--json"]).unwrap();
    assert_eq!(field(&r.stdout, "encrypted"), false);
    assert_eq!(field(&r.stdout, "password_required"), false);
}
