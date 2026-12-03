//! Integration test: a Google Docs-like export (achado 039), `loose-layout` in the
//! generated corpus. Lines 1.72 em apart must form paragraphs, the ruled table with
//! padded cells must be a grid, a size change mid-paragraph must not cut it, and the
//! display fraction comes out in linear form with its math italic folded.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); without it the test is skipped with a message.

use std::path::Path;
use std::process::Command;

fn convert(pdf: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["-q", "--no-images", "--no-page-markers"])
        .arg(pdf)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            return None;
        }
        panic!(
            "pdfsift failed on {} ({}): {stderr}",
            pdf.display(),
            out.status
        );
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

/// Non-empty lines that are not HTML comments.
fn content(md: &str) -> Vec<String> {
    md.lines()
        .map(str::trim_end)
        .filter(|l| !l.is_empty() && !l.starts_with("<!--"))
        .map(String::from)
        .collect()
}

#[test]
fn google_docs_like_export_matches_its_source() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/loose-layout");
    let Some(md) = convert(&dir.join("out/chrome.pdf")) else {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    };
    let source = std::fs::read_to_string(dir.join("source.md")).expect("source.md");
    // The body of source.md, after its front matter.
    let body = source
        .splitn(3, "---")
        .nth(2)
        .expect("source.md has front matter");
    assert_eq!(content(&md), content(body), "output:\n{md}");
}
