//! Integration test: fonts that a PDF names but does not embed are drawn with the Foxit
//! fonts built into PDFium on every platform (finding 058), so char boxes do not depend
//! on the fonts the machine has. NASA TN D-4349 p. 27 uses `TimesNewRomanPSMT` without
//! embedding it: the loose box of its `f` is 0.424 em wide with the Foxit serif font
//! and 0.482 em with Windows' Times New Roman (measured, finding 058).
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::path::Path;
use std::process::Command;

#[test]
fn non_embedded_fonts_use_the_builtin_metrics() {
    let pdf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/third-party/nasa/tn-d-4349.pdf");
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["dump", "--pages", "27", "--chars"])
        .arg(&pdf)
        // An inherited opt-out would turn this into a test of the machine's fonts.
        .env_remove("PDFSIFT_SYSTEM_FONTS")
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        }
        panic!("pdfsift dump failed: {stderr}");
    }
    let text = String::from_utf8(out.stdout).expect("output is UTF-8");
    let mut ratios = Vec::new();
    for line in text.lines() {
        if !line.contains("'f'") || !line.contains("TimesNewRomanPSMT") {
            continue;
        }
        // `idx 'f' g | loose: x y w h | tight | orig base | size font | ...`
        let Some(before_tight) = line.split('|').next() else {
            continue;
        };
        let nums: Vec<f64> = before_tight
            .split_whitespace()
            .filter_map(|t| t.parse().ok())
            .collect();
        let size: f64 = line
            .split('|')
            .nth(3)
            .and_then(|f| f.split_whitespace().next())
            .and_then(|t| t.parse().ok())
            .unwrap_or(0.0);
        // [idx, x, y, w, h]
        if let (Some(&w), true) = (nums.get(3), size > 0.0) {
            ratios.push(w / size);
        }
    }
    assert!(ratios.len() > 20, "too few `f` chars: {}", ratios.len());
    // Some `f` are narrower (0.39-0.41: the PDF's own widths apply to them), but none
    // reaches the 0.482 of Windows' Times New Roman, and most are exactly 0.424.
    ratios.sort_by(f64::total_cmp);
    let max = ratios[ratios.len() - 1];
    let median = ratios[ratios.len() / 2];
    assert!(
        max < 0.45,
        "an `f` is {max:.3} em wide: system font? {ratios:?}"
    );
    assert!(
        (median - 0.424).abs() < 0.005,
        "median loose width of `f` is {median:.3} em, expected 0.424 (built-in font)"
    );
}
