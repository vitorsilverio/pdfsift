//! `--line-breaks sentence` (achado 053) over the whole corpus: the Markdown must render to
//! the same document as the default output, and removing the inserted newlines must give
//! the default output back byte for byte. Skipped with a message when PDFium is missing.

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn sorted(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn pdfs() -> Vec<PathBuf> {
    let corpus = root().join("tests/corpus");
    let mut v = Vec::new();
    for doc in sorted(&corpus.join("generated")) {
        v.extend(sorted(&doc.join("out")));
    }
    for source in sorted(&corpus.join("third-party")) {
        v.extend(sorted(&source));
    }
    v.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")));
    v
}

/// Markdown of `pdf` (no images written), None when PDFium is missing.
fn run(pdf: &Path, extra: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .arg("--no-images")
        .arg("-q")
        .args(extra)
        .output()
        .expect("failed to run pdfsift");
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && out.status.code() != Some(4) {
        if err.contains("PDFium library not found") {
            return None;
        }
        panic!("pdfsift failed on {}: {err}", pdf.display());
    }
    Some(
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .replace("\r\n", "\n"),
    )
}

/// The document as CommonMark (plus tables and footnotes) sees it, with soft breaks read
/// as spaces: what a renderer shows.
fn rendered(md: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, html};
    let opts = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH;
    let events = Parser::new_ext(md, opts).map(|e| match e {
        Event::SoftBreak => Event::Text(" ".into()),
        e => e,
    });
    let mut html_out = String::new();
    html::push_html(&mut html_out, events);
    html_out
}

/// Joins the sentence output back, line by line against the joined output. A continuation
/// line is the previous line plus a space plus the text without its indent or `>` prefix
/// (a piece never starts with either: a break before `>` is refused).
fn rejoin(joined: &str, sentence: &str) -> Result<(), String> {
    let mut s = sentence.split('\n');
    for (n, j) in joined.split('\n').enumerate() {
        let mut acc = s
            .next()
            .ok_or(format!("sentence output ends at line {n}"))?
            .to_string();
        while acc != j {
            if !j.starts_with(&acc) || !j[acc.len()..].starts_with(' ') {
                return Err(format!("line {n}: {acc:?} is not a prefix of {j:?}"));
            }
            let Some(next) = s.next() else {
                return Err(format!("line {n}: sentence output ends early"));
            };
            acc.push(' ');
            acc.push_str(next.trim_start_matches([' ', '>']));
        }
    }
    match s.next() {
        None => Ok(()),
        Some(extra) => Err(format!("extra line {extra:?}")),
    }
}

#[test]
fn sentence_mode_renders_the_same_and_rejoins_exactly() {
    let mut checked = 0;
    let mut broken = 0;
    for pdf in pdfs() {
        let Some(joined) = run(&pdf, &[]) else {
            eprintln!("skipped: PDFium library not found");
            return;
        };
        let sentence = run(&pdf, &["--line-breaks", "sentence"]).expect("same library");
        let name = pdf
            .strip_prefix(root())
            .unwrap_or(&pdf)
            .display()
            .to_string();
        assert_eq!(
            rendered(&joined),
            rendered(&sentence),
            "{name}: rendered text differs"
        );
        if let Err(e) = rejoin(&joined, &sentence) {
            panic!("{name}: removing the inserted newlines does not give the joined output: {e}");
        }
        broken += sentence.lines().count() - joined.lines().count();
        checked += 1;
    }
    eprintln!("{checked} documents, {broken} extra lines");
    assert!(
        checked > 0 && broken > 0,
        "no document was checked or nothing was split"
    );
}

#[test]
fn default_and_joined_are_identical_and_json_is_unaffected() {
    let Some(pdf) = pdfs().into_iter().next() else {
        return;
    };
    let Some(default) = run(&pdf, &[]) else {
        eprintln!("skipped: PDFium library not found");
        return;
    };
    assert_eq!(default, run(&pdf, &["--line-breaks", "joined"]).unwrap());
    let json = run(&pdf, &["--json"]).unwrap();
    assert_eq!(
        json,
        run(&pdf, &["--json", "--line-breaks", "sentence"]).unwrap()
    );
}
