//! Table captions (achado 031, decision 0009): every caption of the generated corpus'
//! `source.md` is linked to its table, for every producer (`caption` in `--json`, one
//! paragraph right before the table in the Markdown, never twice); tables without a
//! caption get none; the captions of the third-party papers (`TABLE I` of Word, ICASSP
//! `Table 1:`) are found and the paragraphs that only mention a table are not taken.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Runs `pdfsift <pdf> --no-images -q <args>`; `None` when PDFium is not available.
fn run(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .args(["--no-images", "-q"])
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return None;
        }
        panic!(
            "pdfsift failed on {} ({}): {stderr}",
            pdf.display(),
            out.status
        );
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn pdfs(doc: &str) -> Vec<PathBuf> {
    let dir = root().join("generated").join(doc).join("out");
    let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "pdf"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// The `caption` of every table item, in order (None: no caption).
fn captions(pdf: &Path) -> Option<Vec<Option<String>>> {
    let json = run(pdf, &["--json"])?;
    let doc: Value = serde_json::from_str(&json).expect("valid JSON");
    // A table cut by a page break is one item per page, each row on its own page (NOAA
    // KLM guide p. 12-13), the header repeated on the next page: a captionless table with
    // the header of the table before it, one page later, is its continuation.
    let mut prev: Option<(u64, Value)> = None;
    let mut out = Vec::new();
    for i in doc["items"].as_array().expect("items") {
        if i["type"] != "table" && i["type"] != "table_layout" {
            continue;
        }
        let page = i["page"].as_u64().unwrap_or(0);
        let caption = i["caption"].as_str().map(str::to_string);
        let continuation = i["continued"] == true
            || caption.is_none()
                && i["type"] == "table"
                && prev
                    .as_ref()
                    .is_some_and(|(p, h)| page == p + 1 && *h == i["header"]);
        prev = Some((page, i["header"].clone()));
        if !continuation {
            out.push(caption);
        }
    }
    Some(out)
}

/// Captions of `source.md`, one per pipe/grid table, in order: pandoc's `Table: x` and
/// `: x` lines (None for a table without one).
fn source_captions(doc: &str) -> Vec<Option<String>> {
    let src = std::fs::read_to_string(root().join("generated").join(doc).join("source.md"))
        .expect("source.md");
    let mut out: Vec<Option<String>> = Vec::new();
    let mut in_table = false;
    for line in src.lines() {
        let t = line.trim();
        let table_line = t.starts_with('|') || t.starts_with('+');
        if table_line && !in_table {
            out.push(None);
        }
        in_table = table_line;
        if let Some(c) = t.strip_prefix("Table: ").or_else(|| t.strip_prefix(": "))
            && let Some(last) = out.last_mut()
        {
            *last = Some(c.to_string());
        }
    }
    // The typst-only table of hard-tables (`#table(…)`, no caption) has no pipe rows.
    if src.contains("#table(") {
        out.push(None);
    }
    out
}

/// LaTeX and Typst number the caption (`Tabela 1: `); the others print it as written.
fn strip_number(c: &str) -> &str {
    match c.strip_prefix("Tabela ") {
        Some(r) => r.split_once(": ").map_or(c, |(_, rest)| rest),
        None => c,
    }
}

#[test]
fn generated_captions_are_linked_for_every_producer() {
    for doc in ["hard-tables", "kitchen-sink"] {
        let want = source_captions(doc);
        assert!(
            want.iter().flatten().count() > 0,
            "{doc}: no caption in source.md"
        );
        for pdf in pdfs(doc) {
            let Some(got) = captions(&pdf) else { return };
            let got: Vec<Option<&str>> =
                got.iter().map(|c| c.as_deref().map(strip_number)).collect();
            let want: Vec<Option<&str>> = want.iter().map(|c| c.as_deref()).collect();
            assert_eq!(got, want, "{}", pdf.display());

            // Markdown: each caption once, followed by its table.
            let md = run(&pdf, &[]).expect("PDFium found above");
            let lines: Vec<&str> = md.lines().collect();
            for c in want.iter().flatten() {
                let at: Vec<usize> = (0..lines.len())
                    .filter(|&i| lines[i].trim_matches('*').ends_with(c))
                    .collect();
                assert_eq!(at.len(), 1, "{}: caption {c:?} not once", pdf.display());
                let next = lines[at[0] + 1..].iter().find(|l| !l.trim().is_empty());
                assert!(
                    next.is_some_and(|l| l.starts_with('|') || l.starts_with("```")),
                    "{}: {c:?} is not right before its table",
                    pdf.display()
                );
            }
        }
    }
}

#[test]
fn tables_without_captions_get_none() {
    for doc in ["rich-text", "images", "two-columns"] {
        for pdf in pdfs(doc) {
            let Some(got) = captions(&pdf) else { return };
            assert!(
                got.iter().all(Option::is_none),
                "{}: {got:?}",
                pdf.display()
            );
        }
    }
}

#[test]
fn third_party_captions() {
    let arxiv = root().join("third-party/arxiv");
    // Word, IEEE style: `TABLE I` with no punctuation, 8 pt, centred, above.
    let Some(got) = captions(&arxiv.join("2509.09931v1.pdf")) else {
        return;
    };
    assert_eq!(
        got,
        vec![
            Some("Table I Class-Wise Accuracies of Baseline in Percentage".to_string()),
            Some("Table II Device-Wise Accuracies of Baseline in Percentage".to_string()),
        ]
    );
    // ICASSP: `Table 1:` above a full-width table at the top of p. 4; before, it was
    // glued to the p. 3 paragraph cut at `ad-`. `Table 1 reports…` and `Table 2 further
    // compares…` are paragraphs, not captions.
    let pdf = arxiv.join("2509.23299v2.pdf");
    let got = captions(&pdf).expect("PDFium found above");
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(
        got[0]
            .as_deref()
            .is_some_and(|c| c.starts_with("Table 1: DNSMOS scores"))
    );
    assert!(
        got[1]
            .as_deref()
            .is_some_and(|c| c.starts_with("Table 2: Comparison"))
    );
    let md = run(&pdf, &[]).expect("PDFium found above");
    assert!(md.contains("highlighting their advantage in enhancing speech"));
    assert_eq!(md.matches("DNSMOS scores on the Interspeech").count(), 1);
    assert!(md.contains("\nTable 1 reports the DNSMOS scores"));
    assert!(md.contains("\nTable 2 further compares WER"));
}
