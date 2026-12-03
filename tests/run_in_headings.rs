//! Integration test: a run-in heading (bold lead-in, then the paragraph on the same
//! line) stays at the start of its paragraph even when a quad separates it from the
//! text (achado 028).
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); without it the test is skipped with a message.

use std::path::Path;
use std::process::Command;

/// Converts a corpus PDF (path relative to `tests/corpus`); `None` without PDFium.
fn convert(rel: &str) -> Option<String> {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel);
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["-q", "--no-images"])
        .arg(&pdf)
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

fn check(rel: &str, present: &[&str], absent: &[&str]) {
    let Some(md) = convert(rel) else {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    };
    for p in present {
        assert!(md.contains(p), "{rel}: missing {p:?}");
    }
    for a in absent {
        assert!(!md.contains(a), "{rel}: unexpected {a:?}");
    }
}

#[test]
fn latex_paragraph_heading_after_a_quad_stays_in_its_paragraph() {
    // 2509.23299: `Baseline Systems.` 1.34 em before `We compare`, line indented.
    check(
        "third-party/arxiv/2509.23299v2.pdf",
        &[
            "**Baseline Systems.** We compare MeanFlowSE with SOTA SE models,",
            "**Training configuration.** All models are trained",
            // A standalone centred heading line is not a run-in heading.
            "\n\nABSTRACT\n\n",
        ],
        &["We compare MeanFlowSE with\n"],
    );
}

#[test]
fn typst_abstract_label_stays_in_the_abstract() {
    check(
        "generated/two-columns/out/pandoc-typst.pdf",
        &["**Resumo** Este documento é composto em duas colunas"],
        &["Resumo\n\n"],
    );
}

#[test]
fn acm_run_in_heading_is_unchanged() {
    check(
        "third-party/arxiv/2502.12447v3.pdf",
        &["**Reasoning** Recent studies highlight"],
        &[],
    );
}

#[test]
fn google_docs_furniture_list_items_and_indented_paragraph() {
    // Finding 049: Skia/PDF article. Two-line header and a copyright line above the
    // page number are removed; numbered list items tagged H1 and bookmarked stay a
    // list; a 36 pt first-line indent does not cut the paragraph after its first line.
    check(
        "third-party/zenodo/19543243-electricity-policy-nigeria.pdf",
        &[
            "\n1. 1\\. Policy and regulatory barriers\n2. 2\\. Financing",
            "# 2.2 Barriers to the Policy\n",
            "never quite an accomplished objective. Neither could it",
        ],
        &[
            "JCARM",
            "Copyright © 2026",
            "Volume 1 | Issue 2 | March 2026\n\nessential",
        ],
    );
}
