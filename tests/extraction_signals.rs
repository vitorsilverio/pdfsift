//! Integration test: the per-char extraction signals of `pdfsift blocks --chars`
//! (achado 009) on the generated corpus, against the counts of achados 003 and 007.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the test is
//! skipped with a message instead of failing.

use std::path::Path;
use std::process::Command;

/// Runs `pdfsift blocks --chars`; `None` when PDFium is not available.
fn run_chars(pdf: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("blocks")
        .arg(pdf)
        .arg("--chars")
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            return None;
        }
        panic!(
            "pdfsift blocks --chars failed on {}: {stderr}",
            pdf.display()
        );
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

#[derive(Debug, Default, PartialEq)]
struct Counts {
    /// Line-end hyphens (PDFium's U+0002), all kinds.
    hyphens: usize,
    /// ... with ActualText `-` on their own object (Typst real hyphens).
    hyphens_at_dash: usize,
    /// ... with a structure ActualText U+00AD (LibreOffice tagged).
    hyphens_struct_soft: usize,
    /// ... right after an empty object with ActualText U+00AD (Chrome).
    hyphens_hidden_soft: usize,
    /// Chars right after an empty object with ActualText `-` (Typst repeated hyphen).
    hidden_dash: usize,
    /// U+00AD left in the text (Typst).
    soft: usize,
    /// U+0002 that survived extraction (must be 0).
    raw_u2: usize,
}

fn counts(out: &str) -> Counts {
    let mut c = Counts::default();
    for l in out.lines() {
        let hyphen = l.contains("kind=line-end-hyphen");
        c.hyphens += usize::from(hyphen);
        c.hyphens_at_dash += usize::from(hyphen && l.contains(r#"at="-""#));
        c.hyphens_struct_soft += usize::from(hyphen && l.contains(r#"struct_at="\u{ad}""#));
        c.hyphens_hidden_soft += usize::from(hyphen && l.contains(r#"hidden_before="\u{ad}""#));
        c.hidden_dash += usize::from(l.contains(r#"hidden_before="-""#));
        c.soft += usize::from(l.contains("kind=soft-hyphen"));
        c.raw_u2 += usize::from(l.starts_with(r"'\u{2}'"));
    }
    c
}

#[test]
fn two_columns_hyphen_signals() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/two-columns/out");
    // Hyphen totals: achado 003 (summary table); signals: achado 007 (findings 3 to 5).
    let cases = [
        ("pandoc-lualatex", (64, 0, 0, 0, 0, 0)),
        ("pandoc-typst", (47, 3, 0, 0, 3, 3)),
        ("libreoffice", (106, 0, 0, 0, 0, 0)),
        ("libreoffice-tagged", (106, 0, 99, 0, 0, 0)),
        ("chrome", (5, 0, 0, 1, 0, 0)),
    ];
    for (producer, (hyphens, at_dash, struct_soft, hidden_soft, hidden_dash, soft)) in cases {
        let Some(out) = run_chars(&dir.join(format!("{producer}.pdf"))) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        let want = Counts {
            hyphens,
            hyphens_at_dash: at_dash,
            hyphens_struct_soft: struct_soft,
            hyphens_hidden_soft: hidden_soft,
            hidden_dash,
            soft,
            raw_u2: 0,
        };
        assert_eq!(counts(&out), want, "{producer}");
    }
}

#[test]
fn artifacts_and_object_links() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated");
    for (doc, producer, has_artifacts) in [
        ("kitchen-sink", "chrome", true),
        ("kitchen-sink", "pandoc-typst", true),
        ("kitchen-sink", "pandoc-lualatex", false),
        ("kitchen-sink", "libreoffice", false),
        ("two-columns", "libreoffice-tagged", true),
    ] {
        let pdf = root.join(format!("{doc}/out/{producer}.pdf"));
        let Some(out) = run_chars(&pdf) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        let chars: Vec<&str> = out.lines().filter(|l| l.starts_with('\'')).collect();
        // Every char from the content stream has an object. Generated line breaks never
        // do; generated spaces do when PDFium inserts them inside one text object
        // (LaTeX: 918 of 1182 on two-columns), not between objects (achado 009).
        for l in &chars {
            let generated = l.contains(" (gen)");
            if generated && l.starts_with("' '") {
                continue;
            }
            assert!(l.contains(" obj=") != generated, "{doc}/{producer}: {l}");
        }
        let artifacts = chars.iter().filter(|l| l.contains("artifact=")).count();
        assert_eq!(
            artifacts > 0,
            has_artifacts,
            "{doc}/{producer}: {artifacts}"
        );
        // PDFium cannot read name-valued params (achado 007): no subtype yet.
        assert!(
            chars
                .iter()
                .filter(|l| l.contains("artifact="))
                .all(|l| l.contains("artifact=?")),
            "{doc}/{producer}"
        );
    }
}
