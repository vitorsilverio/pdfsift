//! Integration tests for turned pages and offset page boxes (achado 037), over the
//! handmade `rotation` document (compared with its `source.md`) and the arXiv side stamps
//! of the third-party corpus.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
            return None;
        }
        panic!("pdfsift {args:?} failed: {stderr}");
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel)
}

fn handmade() -> PathBuf {
    corpus("generated/rotation/out/handmade.pdf")
}

fn source() -> String {
    std::fs::read_to_string(corpus("generated/rotation/source.md"))
        .expect("source.md")
        .replace("\r\n", "\n")
}

/// The Markdown of one page: from its `<!-- page: N -->` marker to the next.
fn page(md: &str, n: usize) -> String {
    let start = md
        .find(&format!("<!-- page: {n} -->"))
        .unwrap_or_else(|| panic!("no page {n}"));
    let rest = &md[start..];
    let end = rest[1..].find("<!-- page: ").map_or(rest.len(), |e| e + 1);
    rest[..end].to_string()
}

/// Pipe tables of `md`, as rows of trimmed cells (delimiter rows left out).
fn tables(md: &str) -> Vec<Vec<Vec<String>>> {
    let mut out: Vec<Vec<Vec<String>>> = Vec::new();
    let mut open = false;
    for l in md.lines() {
        let l = l.trim();
        if !l.starts_with('|') {
            open = false;
            continue;
        }
        if l.trim_matches(['|', '-', ':', ' ']).is_empty() {
            continue;
        }
        let row: Vec<String> = l
            .trim_matches('|')
            .split('|')
            .map(|c| c.trim().to_string())
            .collect();
        if !open {
            out.push(Vec::new());
            open = true;
        }
        out.last_mut().expect("pushed above").push(row);
    }
    out
}

/// Every paragraph of `source.md` comes out whole, as one line: the text of turned pages
/// reads in order, with no stray letters from the margins or from outside the CropBox.
#[test]
fn every_paragraph_reads_whole() {
    let Some(md) = run(&[handmade().to_str().expect("path")]) else {
        return;
    };
    let src = source();
    let body = src.splitn(3, "---\n").nth(2).expect("front matter");
    let lines: Vec<&str> = md.lines().collect();
    for p in body.split("\n\n").map(str::trim) {
        if p.is_empty() || p.starts_with('#') || p.starts_with('|') {
            continue;
        }
        assert!(lines.contains(&p), "missing paragraph: {p}\n---\n{md}");
    }
}

#[test]
fn headings_one_per_page_in_order() {
    let Some(md) = run(&[handmade().to_str().expect("path")]) else {
        return;
    };
    let src = source();
    let body = src
        .splitn(
            3, "---
",
        )
        .nth(2)
        .expect("front matter");
    let want: Vec<&str> = body
        .lines()
        .filter_map(|l| l.strip_prefix("# "))
        .map(str::trim)
        .collect();
    assert_eq!(want.len(), 10);
    for (i, h) in want.iter().enumerate() {
        assert!(
            page(&md, i + 1).contains(&format!("\n# {h}\n")),
            "page {}: {h}",
            i + 1
        );
    }
}

/// The landscape tables (/Rotate 90, and turned by the CTM) are the source's tables cell
/// by cell; the table with turned headers keeps its header row, in order.
#[test]
fn tables_on_turned_pages() {
    let Some(md) = run(&[handmade().to_str().expect("path")]) else {
        return;
    };
    let want = tables(&source());
    assert_eq!(want.len(), 3);
    for (n, t) in [(2, &want[0]), (10, &want[2])] {
        let got = tables(&page(&md, n));
        assert_eq!(got.first(), Some(t), "page {n}");
    }
    // Turned headers: laid flat on the header row. The grid is not certain (a turned
    // header is not aligned with its column's numbers), so it may be a layout block.
    let p8 = page(&md, 8);
    let header = p8
        .lines()
        .find(|l| l.contains("Método"))
        .expect("header row");
    let mut at = 0;
    for h in ["Método", "Precisão", "Revocação", "Medida F"] {
        let i = header[at..]
            .find(h)
            .unwrap_or_else(|| panic!("{h} in {header}"));
        at += i + h.len();
    }
    for v in ["0,71", "0,86", "0,88"] {
        assert!(p8.contains(v), "{v}");
    }
}

/// Text outside the visible page and turned margin text never reach the body.
#[test]
fn margins_and_off_page_text_stay_out() {
    let Some(md) = run(&[handmade().to_str().expect("path")]) else {
        return;
    };
    for s in [
        "arXiv:2612",
        "Preprint",
        "GRÁFICA",
        "lote 42",
        "fora da CropBox",
    ] {
        assert!(!md.contains(s), "{s}");
    }
    assert!(!md.lines().any(|l| l.trim() == "fora"));
    // The papers cite other arXiv preprints: look for the stamp itself.
    for (rel, stamp) in [
        ("third-party/arxiv/2502.12447v3.pdf", "[cs.CY] 29 Sep"),
        ("third-party/arxiv/2509.23299v2.pdf", "[cs.SD] 30 Sep"),
    ] {
        let pdf = corpus(rel);
        let Some(md) = run(&[pdf.to_str().expect("path")]) else {
            return;
        };
        assert!(!md.contains(stamp), "{rel}: side stamp in the body");
    }
}

/// The side stamps are kept as furniture (visible to `pdfsift blocks`), whole and in
/// reading order, so they could be reported later without re-reading the page.
#[test]
fn side_stamps_are_turned_furniture() {
    for (pdf, stamp) in [
        (handmade(), "arXiv:2612.00001v1 [cs.DL] 1 Dec 2026"),
        (
            corpus("third-party/arxiv/2502.12447v3.pdf"),
            "arXiv:2502.12447v3 [cs.CY] 29 Sep 2025",
        ),
        (
            corpus("third-party/arxiv/2509.23299v2.pdf"),
            "arXiv:2509.23299v2 [cs.SD] 30 Sep 2025",
        ),
    ] {
        let Some(out) = run(&["blocks", pdf.to_str().expect("path"), "--pages", "1"]) else {
            return;
        };
        let lines: Vec<&str> = out.lines().collect();
        let found = lines
            .windows(2)
            .any(|w| w[0].contains("[furniture: turned]") && w[1].trim() == stamp);
        assert!(
            found,
            "{}: {stamp}
{out}",
            pdf.display()
        );
    }
}

/// Positions are in the reading frame: the dump of the CropBox page starts at the box's
/// corner, so the heading lies near its drawn place (30, 50 from the box's top-left).
#[test]
fn dump_positions_follow_the_page_box() {
    let pdf = handmade();
    let Some(out) = run(&["dump", pdf.to_str().expect("path"), "--pages", "7"]) else {
        return;
    };
    assert!(out.contains("page box from 60,120"), "{out}");
    let heading = out
        .lines()
        .find(|l| l.contains("\"Área recortada\""))
        .expect("heading object");
    assert!(heading.contains("x= 30."), "{heading}");
}
