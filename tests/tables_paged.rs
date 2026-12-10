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

/// A table cut by a page break comes out one table per page, each row after its own page
/// marker (NOAA KLM guide p. 12-13). The continuation opens with the table's header when
/// the source repeated it, else its first row is the piece's header row (a GFM table
/// needs one): this takes the repeated header and the extra delimiter line out, so the
/// rows can be compared with the source.
fn without_repeated_headers(md: &str) -> String {
    let lines: Vec<&str> = md.lines().collect();
    let mut seen: Vec<&str> = Vec::new();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        // A piece opens a table right after another table (a marker or a blank line,
        // which the page markers are, between them).
        let last = out
            .iter()
            .rev()
            .find(|p| !p.is_empty() && !p.starts_with("<!--"));
        let after_table = last.is_some_and(|p| p.starts_with('|'));
        let after_break = i > 0 && (lines[i - 1].is_empty() || lines[i - 1].starts_with("<!--"));
        let delimiter = lines.get(i + 1).is_some_and(|d| d.starts_with("|---"));
        let empty = l.chars().all(|c| c == '|' || c == ' ');
        if l.starts_with('|') && delimiter && after_table && after_break {
            if !(empty || seen.contains(&l)) {
                out.push(l);
            }
            i += 2;
            continue;
        }
        if l.starts_with('|') && delimiter {
            seen.push(l);
        }
        out.push(l);
        i += 1;
    }
    out.join(
        "
",
    )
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
    assert_eq!(
        content(&without_repeated_headers(&md)),
        content(body),
        "output:
{md}"
    );

    let lines = content(&md);
    // The header comes again on the table's second page, after its page marker.
    let headers = lines.iter().filter(|l| l.starts_with("| Nível |")).count();
    assert_eq!(
        headers, 2,
        "header per page:
{md}"
    );
    // Row N7 is on page 2, under the header again (the page marker, when on, sits
    // between the two tables).
    let second = md
        .rsplit_once("| Nível | Cor | Utilização |")
        .expect("header")
        .1;
    assert!(
        second.trim_start().starts_with(
            "|---|---|---|
| N7."
        ),
        "{md}"
    );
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

/// A layout block cut by a page break (LaTeX hard-tables: the `Margem` table, whose
/// second line of numbers is the first line of page 2) follows the rule of grids: each
/// piece sits after the marker of its own page, and the pieces keep the columns of the
/// whole block (achado 056).
#[test]
fn a_layout_block_cut_by_a_page_break_follows_its_pages() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/generated/hard-tables/out/pandoc-lualatex.pdf");
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["-q", "--no-images"])
        .arg(&pdf)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && stderr.contains("PDFium library not found") {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    }
    assert!(out.status.success(), "{stderr}");
    let md = String::from_utf8(out.stdout).expect("UTF-8");
    let (page1, rest) = md.split_once("<!-- page: 2 -->").expect("page 2 marker");
    let (_, page1) = page1.split_once("<!-- page: 1 -->").expect("page 1 marker");
    let margem = |s: &str| s.lines().position(|l| l.starts_with("Margem "));
    assert!(margem(page1).is_some(), "{md}");
    let orphan = "18,4";
    assert!(!page1.contains(orphan), "row of page 2 on page 1:\n{md}");
    // The piece opens page 2, in the column of the numbers above it.
    let piece = rest.trim_start().strip_prefix("```\n").expect("fence");
    let first = piece.lines().next().expect("line");
    assert!(first.trim_start().starts_with(orphan), "{md}");
    let above = page1
        .lines()
        .find(|l| l.starts_with("Margem "))
        .expect("Margem");
    assert_eq!(
        first.find(orphan),
        above.find("21,0"),
        "columns of the whole block:\n{md}"
    );
}
