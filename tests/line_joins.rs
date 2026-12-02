//! Integration test: line joins that the answerability eval found broken (achado 026):
//! URLs cut at a line end, Word's line-final hyphens, compounds split by a line break.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); without it the test is skipped with a message.

use std::path::Path;
use std::process::Command;

/// Converts a third-party corpus PDF; `None` when PDFium is not available.
fn convert(rel: &str) -> Option<String> {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/third-party")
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
    // Markdown escapes (`\_`) do not matter here.
    Some(
        String::from_utf8(out.stdout)
            .expect("UTF-8")
            .replace('\\', ""),
    )
}

fn check(rel: &str, present: &[&str], absent: &[&str]) -> bool {
    let Some(md) = convert(rel) else {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return false;
    };
    for p in present {
        assert!(md.contains(p), "{rel}: missing {p:?}");
    }
    for a in absent {
        assert!(!md.contains(a), "{rel}: unexpected {a:?}");
    }
    true
}

#[test]
fn urls_cut_at_a_line_end_are_glued() {
    check(
        "usgs/fs20243057.pdf",
        &[
            "https://rconnect.usgs.gov/crnmap/CRNmap.html",
            "https://dashboard.waterdata.usgs.gov/",
            "https://doi.org/10.1175/BAMS-D-23-0236.1",
            "https://www.congress.gov/bill/111th-congress/senate-bill/3598/text",
            // A line-final hyphen inside a URL is the URL's own.
            "groundwater-and-streamflow-information-program",
            "observing-systems-division",
        ],
        &["usgs. gov", "https:// "],
    );
    check(
        "arxiv/2502.12447v3.pdf",
        &[
            "generative-ai-embraced-faster-than-internet-pcs",
            "chatgpt-sets-record-fastest-growing-user-base",
            "computer-based",
        ],
        &[],
    );
}

#[test]
fn word_line_final_hyphens_follow_the_documents_own_hyphens() {
    // Word: typesetter hyphens inside the text run, real ones objects of their own.
    check(
        "arxiv/2509.09931v1.pdf",
        &[
            "classification",
            "submissions",
            "CNN-GRU",
            "squeeze-and-excite",
        ],
        &["classifi-cation", "submis-sions", "CNNGRU", "Sce-ne"],
    );
}

#[test]
fn latex_compounds_split_by_a_line_break_keep_their_hyphen() {
    check(
        "arxiv/2509.23299v2.pdf",
        &[
            "state-of-the-art",
            "fine-grained",
            "self-critic",
            "https://github.com/",
        ],
        &["state-ofthe-art", "finegrained", "selfcritic"],
    );
}
