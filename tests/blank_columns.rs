//! Integration test: columns without a value on a page (achado 059), over the handmade
//! `blank-columns` document, a wide report drawn the way JasperReports does it. Every
//! table of its `source.md` comes out as a grid, cell by cell, and the row of totals, with
//! empty filled cells, comes out as text and not as a picture.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); without it the test is skipped with a message.

use std::path::Path;
use std::process::Command;

fn convert(pdf: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["-q", "--no-images"])
        .arg(pdf)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
            return None;
        }
        panic!("pdfsift failed ({}): {stderr}", out.status);
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

/// Pipe tables of `md`, as rows of trimmed cells (delimiter rows left out).
fn tables(md: &str) -> Vec<Vec<Vec<String>>> {
    let mut out: Vec<Vec<Vec<String>>> = Vec::new();
    let mut open = false;
    for l in md.lines().map(str::trim) {
        let Some(row) = l.strip_prefix('|').and_then(|l| l.strip_suffix('|')) else {
            open = false;
            continue;
        };
        if !open {
            out.push(Vec::new());
            open = true;
        }
        if row.contains("---") {
            continue;
        }
        let cells = row.split('|').map(|c| c.trim().to_string()).collect();
        out.last_mut().expect("pushed above").push(cells);
    }
    out
}

#[test]
fn tables_with_blank_columns_are_grids() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/blank-columns");
    let Some(md) = convert(&dir.join("out/handmade.pdf")) else {
        return;
    };
    let source = std::fs::read_to_string(dir.join("source.md"))
        .expect("source.md")
        .replace("\r\n", "\n");
    let want = tables(&source);
    assert_eq!(want.len(), 4);
    assert_eq!(tables(&md), want, "\n{md}");
    assert!(!md.contains("```"), "{md}");
    assert!(!md.contains("figure text"), "{md}");
    for value in ["TOTAL:", "44,00", "990,00", "4.840,00"] {
        assert!(md.contains(value), "{value} missing\n{md}");
    }
}
