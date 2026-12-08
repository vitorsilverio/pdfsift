//! `pdfsift info` over corpus PDFs: the scan classification, the outline, the tags and
//! the JSON form.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::Path;
use std::process::Command;

/// Runs `pdfsift info <pdf> [args]`; `None` when PDFium is not available.
fn info(pdf: &str, args: &[&str]) -> Option<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(pdf);
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("info")
        .arg(&path)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return None;
        }
        panic!("pdfsift info failed on {pdf}: {stderr}");
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

fn line<'a>(out: &'a str, key: &str) -> &'a str {
    out.lines()
        .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(": ")))
        .unwrap_or_else(|| panic!("no `{key}:` line in:\n{out}"))
}

#[test]
fn images_document_reports_scanned_and_ocr_pages() {
    let Some(out) = info("tests/corpus/generated/images/out/pandoc-lualatex.pdf", &[]) else {
        return;
    };
    assert_eq!(line(&out, "pages"), "5");
    assert_eq!(line(&out, "text"), "4/5 pages; scanned: 4-5 (OCR layer: 5)");
    assert_eq!(line(&out, "tagged"), "no");
    assert_eq!(line(&out, "encrypted"), "no");
    assert_eq!(line(&out, "page size"), "595 x 842 pt (A4)");
    // The conversion writes 4 distinct images and one figure (besides the scan).
    assert_eq!(line(&out, "images"), "4; figures: 1");
    assert!(line(&out, "markdown").starts_with('~'), "{out}");
}

#[test]
fn two_columns_has_outline() {
    let Some(out) = info(
        "tests/corpus/generated/two-columns/out/pandoc-lualatex.pdf",
        &[],
    ) else {
        return;
    };
    assert!(line(&out, "outline").ends_with(" entries"), "{out}");
    let n = line(&out, "pages");
    assert_eq!(line(&out, "text"), format!("{n}/{n} pages"));
    assert!(out.contains("next: pdfsift toc "), "{out}");
}

#[test]
fn usgs_is_tagged() {
    let Some(out) = info("tests/corpus/third-party/usgs/fs20243057.pdf", &[]) else {
        return;
    };
    assert_eq!(line(&out, "tagged"), "yes");
    assert_eq!(line(&out, "page size"), "612 x 792 pt (Letter)");
    assert_eq!(line(&out, "producer"), "Adobe PDF Library 17.0");
}

#[test]
fn json_mirrors_text() {
    let pdf = "tests/corpus/generated/images/out/pandoc-lualatex.pdf";
    let Some(out) = info(pdf, &["--json"]) else {
        return;
    };
    assert_eq!(out.lines().count(), 1, "one line of JSON");
    let v: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(v["pages"], 5);
    assert_eq!(v["scanned_pages"], serde_json::json!([4, 5]));
    assert_eq!(v["ocr_pages"], serde_json::json!([5]));
    assert_eq!(v["tagged"], false);
    assert_eq!(v["page_tokens"].as_array().map(Vec::len), Some(5));
    let total: u64 = v["page_tokens"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t.as_u64())
        .sum();
    assert!(total > 0 && total <= v["markdown_tokens"].as_u64().unwrap() + 5);
}

#[test]
fn every_corpus_pdf_is_summarised_deterministically() {
    let mut pdfs: Vec<String> = Vec::new();
    for dir in ["tests/corpus/generated", "tests/corpus/third-party"] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(dir);
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "pdf") {
                    pdfs.push(p.to_string_lossy().into_owned());
                }
            }
        }
    }
    pdfs.sort();
    assert!(!pdfs.is_empty());
    for pdf in &pdfs {
        let Some(a) = info(pdf, &[]) else { return };
        let b = info(pdf, &[]).unwrap();
        assert_eq!(a, b, "{pdf}");
        assert!(line(&a, "pages").parse::<usize>().unwrap() > 0, "{pdf}");
        assert!(out_has_no_scan_on_text_corpus(pdf, &a), "{pdf}:\n{a}");
    }
}

/// Only the `images` documents hold scanned pages.
fn out_has_no_scan_on_text_corpus(pdf: &str, out: &str) -> bool {
    // Plus the two OCR scans added in finding 051.
    let p = pdf.replace('\\', "/");
    p.contains("/images/")
        || p.ends_with("nasa/tn-d-4349.pdf")
        || p.ends_with("usgs/fs107-01-spanish-ocr.pdf")
        || !line(out, "text").contains("scanned")
}

#[test]
fn missing_file_and_non_pdf_are_clear_errors() {
    for (file, msg) in [
        ("does-not-exist.pdf", "no such file"),
        ("Cargo.toml", ": not a PDF (it starts with \"[package]\")"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
            .args(["info", file])
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .expect("failed to run pdfsift");
        let stderr = String::from_utf8_lossy(&out.stderr);
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found");
            return;
        }
        // Same codes and messages as the conversion (decision 0007).
        assert_eq!(out.status.code(), Some(1), "{file}: {stderr}");
        assert!(stderr.contains(msg), "{file}: {stderr}");
    }
}
