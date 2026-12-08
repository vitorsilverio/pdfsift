//! Integration tests: `pdfsift toc <file.pdf>` over the corpus. PDFs with an outline
//! list it; Chrome PDFs (no outline) and arXiv 2509.09931 fall back to the detected
//! headings.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Runs `pdfsift toc <pdf> [args]`; `None` when PDFium is not available.
fn toc(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("toc")
        .arg(pdf)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
            return None;
        }
        panic!("pdfsift toc failed on {}: {stderr}", pdf.display());
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

fn json(pdf: &Path) -> Option<Value> {
    toc(pdf, &["--json"]).map(|s| serde_json::from_str(&s).expect("valid JSON"))
}

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel)
}

fn all_pdfs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        // The encrypted copies of a two-columns PDF need a password (tests/encrypted.rs).
        if p.is_dir() && p.file_name().is_some_and(|n| n == "encrypted") {
            continue;
        }
        if p.is_dir() {
            all_pdfs(&p, out);
        } else if p.extension().is_some_and(|e| e == "pdf") {
            out.push(p);
        }
    }
}

/// `(level, title)` of every entry.
fn entries(v: &Value) -> Vec<(u64, String)> {
    v["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| {
            (
                e["level"].as_u64().expect("level"),
                e["title"].as_str().expect("title").to_string(),
            )
        })
        .collect()
}

#[test]
fn every_pdf_has_a_consistent_deterministic_toc() {
    let mut pdfs = Vec::new();
    all_pdfs(&corpus(""), &mut pdfs);
    pdfs.sort();
    assert!(!pdfs.is_empty());
    for pdf in pdfs {
        let Some(text) = toc(&pdf, &[]) else { return };
        assert_eq!(Some(&text), toc(&pdf, &[]).as_ref(), "{}", pdf.display());
        let Some(v) = json(&pdf) else { return };
        let pages = v["pages"].as_u64().expect("pages");
        let list = v["entries"].as_array().expect("entries");
        assert!(!list.is_empty(), "{}: empty toc", pdf.display());
        // The text form has the header line and one line per entry.
        assert_eq!(text.lines().count(), list.len() + 1, "{}", pdf.display());
        // `1 page`, `2 pages` (loose-layout is the first one-page corpus document).
        let unit = if pages == 1 { "page" } else { "pages" };
        // `; N destinations corrected against the page text` when the outline was fixed.
        let corrected = match v["corrected"].as_u64() {
            None => String::new(),
            Some(1) => "; 1 destination corrected against the page text".to_string(),
            Some(n) => format!("; {n} destinations corrected against the page text"),
        };
        assert!(
            text.starts_with(&format!(
                "<!-- toc from {}; {pages} {unit}{corrected} -->\n",
                v["source"].as_str().expect("source")
            )),
            "{}",
            pdf.display()
        );
        for e in list {
            let (p, end) = (e["page"].as_u64().unwrap(), e["end_page"].as_u64().unwrap());
            assert!(1 <= p && p <= end && end <= pages, "{}: {e}", pdf.display());
        }
    }
}

#[test]
fn outline_is_listed_with_its_depth() {
    for producer in ["libreoffice", "pandoc-lualatex", "pandoc-typst"] {
        let pdf = corpus(&format!("generated/kitchen-sink/out/{producer}.pdf"));
        let Some(v) = json(&pdf) else { return };
        assert_eq!(v["source"], "outline", "{producer}");
        let es = entries(&v);
        assert_eq!(es[0], (1, "Introdução".to_string()), "{producer}");
        assert_eq!(es[1], (2, "Motivação".to_string()), "{producer}");
        assert_eq!(es[2], (3, "Um subtítulo de terceiro nível".to_string()));
        assert_eq!(es.last().unwrap().1, "Conclusão", "{producer}");
    }
    let Some(v) = json(&corpus("generated/two-columns/out/pandoc-typst.pdf")) else {
        return;
    };
    assert_eq!(v["source"], "outline");
    assert_eq!(entries(&v).len(), 6);
}

#[test]
fn chrome_pdfs_fall_back_to_headings() {
    for doc in ["kitchen-sink", "two-columns", "images", "hard-tables"] {
        let pdf = corpus(&format!("generated/{doc}/out/chrome.pdf"));
        let Some(v) = json(&pdf) else { return };
        assert_eq!(v["source"], "headings", "{doc}");
        assert!(entries(&v).len() >= 5, "{doc}: {v}");
    }
    let Some(text) = toc(&corpus("generated/kitchen-sink/out/chrome.pdf"), &[]) else {
        return;
    };
    assert!(text.contains("\n- Introdução (p. 1)\n  - Motivação (p. 1)\n"));
    // `Listas` continues at the top of p. 2, above `Tabelas`: the page is shared.
    assert!(text.contains("\n- Listas (pp. 1-2)\n"), "{text}");
}

#[test]
fn arxiv_papers() {
    let Some(v) = json(&corpus("third-party/arxiv/2502.12447v3.pdf")) else {
        return;
    };
    assert_eq!(v["source"], "outline");
    let es = entries(&v);
    assert_eq!(es.first().unwrap().1, "Abstract");
    assert_eq!(es.last().unwrap().1, "References");

    // No outline: the numbered headings.
    let Some(v) = json(&corpus("third-party/arxiv/2509.09931v1.pdf")) else {
        return;
    };
    assert_eq!(v["source"], "headings");
    let es = entries(&v);
    assert!(es.contains(&(1, "1. INTRODUCTION".to_string())), "{es:?}");
    assert!(
        es.contains(&(2, "2.1. Preprocessing".to_string())),
        "{es:?}"
    );

    // Three outline levels.
    let Some(v) = json(&corpus("third-party/arxiv/2509.23299v2.pdf")) else {
        return;
    };
    assert_eq!(v["source"], "outline");
    let es = entries(&v);
    assert!(es.contains(&(3, "SSL Encoder".to_string())), "{es:?}");
    assert_eq!(v["pages"], 5);
}

/// `/Next` and `/First` links that loop (A → B → A, A's child → A) are visited once.
#[test]
fn cyclic_outline_terminates() {
    let pdf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("toc-cyclic-outline.pdf");
    // No xref table: PDFium rebuilds it, which keeps the fixture readable.
    std::fs::write(
        &pdf,
        "%PDF-1.4\n\
         1 0 obj << /Type /Catalog /Pages 2 0 R /Outlines 4 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n\
         3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >> endobj\n\
         4 0 obj << /Type /Outlines /First 5 0 R /Last 6 0 R >> endobj\n\
         5 0 obj << /Title (A) /Parent 4 0 R /Next 6 0 R /First 7 0 R /Dest [3 0 R /Fit] >> endobj\n\
         6 0 obj << /Title (B) /Parent 4 0 R /Next 5 0 R /Dest [3 0 R /Fit] >> endobj\n\
         7 0 obj << /Title (A child) /Parent 5 0 R /First 5 0 R /Dest [3 0 R /Fit] >> endobj\n\
         trailer << /Root 1 0 R /Size 8 >>\n%%EOF\n",
    )
    .expect("write fixture");
    let Some(text) = toc(&pdf, &[]) else { return };
    assert_eq!(
        text,
        "<!-- toc from outline; 1 page -->\n- A (p. 1)\n  - A child (p. 1)\n- B (p. 1)\n"
    );
}
