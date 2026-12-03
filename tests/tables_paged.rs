//! Integration test: tables cut by page breaks in a Google Docs-like export (achado 043),
//! `tables-paged` in the generated corpus. The tag tables are joined by their `TR`s: one
//! header, wrapped cells inside their cell, a column of empty cells kept, and a table that
//! continues without a repeated header stays one table.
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
fn tables_cut_by_page_breaks_match_their_source() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/tables-paged");
    let Some(md) = convert(&dir.join("out/chrome.pdf")) else {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    };
    let source = std::fs::read_to_string(dir.join("source.md")).expect("source.md");
    let (_, body) = source
        .split_once(
            "
---
",
        )
        .expect("source.md has front matter");
    assert_eq!(content(&md), content(body), "output:\n{md}");

    let lines = content(&md);
    // One header per table: the one repeated on page 2 is dropped.
    let headers = lines.iter().filter(|l| l.starts_with("| Nível |")).count();
    assert_eq!(headers, 1, "repeated header kept:\n{md}");
    // The colour column is a column of its own, empty, and no row lost its first cell.
    assert!(lines.contains(&"| Nível | Cor | Utilização |".to_string()));
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("| N13. Treinamento | | "))
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("| | ")),
        "a wrapped line became a row:\n{md}"
    );
    // An empty column leans left, not right (nothing in it is a number).
    assert!(lines.contains(&"|---|---|---|".to_string()), "{md}");
}
