//! Integration test: rows of a table at the top or the bottom of the page (achado 060),
//! over the handmade `edge-rows` documents. Every row of `source.md` comes out on its page,
//! in order, although the edge ones repeat on other pages with other digits; the real
//! running heads and feet, with a page number that changes, still do not.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); without it the test is skipped with a message.

use std::path::{Path, PathBuf};
use std::process::Command;

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/edge-rows")
}

fn convert(name: &str) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("-q")
        .arg(dir().join("out").join(name).with_extension("pdf"))
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
            return None;
        }
        panic!("pdfsift failed on {name} ({}): {stderr}", out.status);
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

/// Pipe tables of `md`, one string per row (delimiter rows left out).
fn tables(md: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut open = false;
    for l in md.lines().map(str::trim) {
        if !l.starts_with('|') {
            open = false;
            continue;
        }
        if !open {
            out.push(Vec::new());
            open = true;
        }
        if !l.contains("---") {
            out.last_mut().expect("pushed above").push(l.to_string());
        }
    }
    out
}

/// The tables of one document of `source.md`, one per page.
fn expected(name: &str) -> Vec<Vec<String>> {
    let source = std::fs::read_to_string(dir().join("source.md"))
        .expect("source.md")
        .replace("\r\n", "\n");
    let part = source
        .split("\n<!-- ")
        .find(|p| p.starts_with(&format!("{name}.pdf -->\n")))
        .expect("section")
        .to_string();
    tables(&part)
}

fn check(name: &str) -> Option<String> {
    let md = convert(name)?;
    let want = expected(name);
    assert_eq!(want.len(), 3);
    assert_eq!(tables(&md), want, "{name}");
    Some(md)
}

/// Nothing at the page edges is a running head or foot: no row may be lost.
#[test]
fn table_rows_at_the_page_edges_stay() {
    for name in ["wide", "narrow"] {
        if check(name).is_none() {
            return;
        }
    }
}

/// Real heads and feet, far from the table (`heads`) and one row away from it, on its
/// columns (`close`): left out as always, and no row of the table with them.
#[test]
fn real_heads_and_feet_are_left_out() {
    for name in ["heads", "close"] {
        let Some(md) = check(name) else {
            return;
        };
        for text in ["Oficina", "Ordens de", "Página", "Emitido"] {
            assert!(!md.contains(text), "{name}: {text} came out\n{md}");
        }
        // Only the page markers, the tables and the last page's heading and line.
        let rest: Vec<&str> = md
            .lines()
            .filter(|l| !(l.is_empty() || l.starts_with("<!--") || l.starts_with('|')))
            .collect();
        let note = "As linhas das tabelas deste documento são inventadas.";
        assert_eq!(rest, ["# Observações", note], "{name}");
    }
}
