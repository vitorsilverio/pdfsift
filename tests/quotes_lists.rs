//! Integration tests for block quotes and lists (achado 025): quotes with nesting and
//! attribution, lists that cross page breaks, list items with more than one paragraph,
//! the paragraph after a list, and no quotes where the sources have none.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `pdfsift <pdf> [args]`; `None` when PDFium is not available.
fn convert(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .args(["-q", "--no-images"])
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("skipping: PDFium not found (set PDFSIFT_PDFIUM)");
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

fn corpus(sub: &str) -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(sub);
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "pdf"))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// The quote paragraphs of the output: (depth, text), `>` separator lines left out.
fn quotes(md: &str) -> Vec<(usize, String)> {
    md.lines()
        .filter(|l| l.starts_with('>'))
        .filter_map(|l| {
            let mut depth = 0;
            let mut rest = l;
            while let Some(r) = rest.strip_prefix('>') {
                depth += 1;
                rest = r.trim_start();
            }
            (!rest.is_empty()).then(|| (depth, rest.to_string()))
        })
        .collect()
}

/// rich-text `source.md`: the quote paragraphs, by depth and opening words.
const RICH_QUOTES: &[(usize, &str)] = &[
    (1, "A forma de um documento"),
    (1, "O primeiro parágrafo da citação"),
    (1, "O segundo parágrafo continua"),
    (1, "— Autor Fictício"),
    (1, "O revisor respondeu"),
    (2, "Uma citação dentro de outra"),
    (1, "E acrescentou"),
];

#[test]
fn rich_text_quotes_nest_and_keep_their_attribution() {
    let pdfs = corpus("generated/rich-text/out");
    assert!(!pdfs.is_empty(), "rich-text corpus missing");
    for pdf in pdfs {
        let Some(md) = convert(&pdf, &[]) else { return };
        let got = quotes(&md);
        let ok = got.len() == RICH_QUOTES.len()
            && got
                .iter()
                .zip(RICH_QUOTES)
                .all(|((d, t), (ed, et))| d == ed && t.starts_with(et));
        assert!(ok, "{}: {got:?}", pdf.display());
        // The attribution is never a list item.
        assert!(!md.contains("- Autor Fictício"), "{}", pdf.display());
    }
}

/// The lines of `md` from the one starting with `from` to the one starting with `to`,
/// page markers left out.
fn section<'a>(md: &'a str, from: &str, to: &str) -> Vec<&'a str> {
    md.lines()
        .skip_while(|l| !l.starts_with(from))
        .take_while(|l| !l.starts_with(to))
        .filter(|l| !l.starts_with("<!--"))
        .collect()
}

#[test]
fn rich_text_lists_cross_pages_and_keep_item_paragraphs() {
    for pdf in corpus("generated/rich-text/out") {
        let Some(md) = convert(&pdf, &[]) else { return };
        let name = pdf.display();
        // Numbered list: 24 consecutive items, one per line, nothing in between.
        let numbered = section(&md, "1. Abrir o arquivo", "Este parágrafo vem logo");
        let items: Vec<&str> = numbered.iter().copied().filter(|l| !l.is_empty()).collect();
        assert_eq!(items.len(), 24, "{name}: {numbered:?}");
        for (i, l) in items.iter().enumerate() {
            assert!(l.starts_with(&format!("{}. ", i + 1)), "{name}: {l}");
        }
        assert!(
            items[8].contains("sobreposição das caixas"),
            "{name}: item 9 continues on the next page: {}",
            items[8]
        );
        // Nested bullets: 6 items at depth 0, 18 at depth 1, across the page break.
        let bullets = section(
            &md,
            "- Produtores que geram PDF com tags",
            "Nos PDFs com tags",
        );
        let top = bullets.iter().filter(|l| l.starts_with("- ")).count();
        let sub = bullets.iter().filter(|l| l.starts_with("  - ")).count();
        assert_eq!((top, sub), (6, 18), "{name}: {bullets:?}");
        // The paragraph after the list is not part of the last item.
        assert!(
            md.lines().any(|l| l.starts_with("Este parágrafo vem logo")),
            "{name}"
        );
        // Further paragraphs of an item are indented under it.
        for p in [
            "   E um segundo parágrafo",
            "   O segundo parágrafo deste item",
        ] {
            assert!(md.lines().any(|l| l.starts_with(p)), "{name}: {p}");
        }
    }
}

#[test]
fn kitchen_sink_quote_and_nested_list_across_a_page() {
    for pdf in corpus("generated/kitchen-sink/out") {
        let Some(md) = convert(&pdf, &[]) else { return };
        let got = quotes(&md);
        assert_eq!(got.len(), 1, "{}: {got:?}", pdf.display());
        assert!(got[0].1.starts_with("Uma citação em bloco"));
        for l in [
            "  - Outro subitem",
            "    - Terceiro nível de aninhamento",
            "3. Comparar a extração",
        ] {
            assert!(
                md.lines().any(|x| x == l || x.starts_with(l)),
                "{}: {l}",
                pdf.display()
            );
        }
    }
}

#[test]
fn no_quotes_where_the_source_has_none() {
    let mut pdfs = Vec::new();
    for sub in [
        "generated/two-columns/out",
        "generated/hard-tables/out",
        "generated/images/out",
        "third-party/arxiv",
        "third-party/usgs",
    ] {
        pdfs.extend(corpus(sub));
    }
    for pdf in pdfs {
        let Some(md) = convert(&pdf, &[]) else { return };
        assert!(
            quotes(&md).is_empty(),
            "{}: {:?}",
            pdf.display(),
            quotes(&md)
        );
    }
}

#[test]
fn list_item_does_not_swallow_the_next_paragraph() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/third-party/arxiv/2509.09931v1.pdf");
    let Some(md) = convert(&pdf, &[]) else { return };
    assert!(
        md.lines()
            .any(|l| l == "- Maximum number of MACs per inference: 30 MMAC"),
        "{md}"
    );
    assert!(md.lines().any(|l| l.starts_with("Numerous CNN models")));
}

#[test]
fn json_has_nested_quote_nodes() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/generated/rich-text/out/pandoc-typst.pdf");
    let Some(json) = convert(&pdf, &["--json"]) else {
        return;
    };
    let v: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
    let quotes: Vec<&serde_json::Value> = v["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|n| n["type"] == "quote")
        .collect();
    assert_eq!(quotes.len(), 3, "{quotes:?}");
    let depths: Vec<u64> = quotes[2]["paragraphs"]
        .as_array()
        .expect("paragraphs")
        .iter()
        .filter_map(|p| p["depth"].as_u64())
        .collect();
    assert_eq!(depths, [1, 2, 1]);
}

/// Decision 0010 (finding 046): a list or quote that goes on after a page break is
/// one item per page, the later one marked `continued`; the field is absent elsewhere,
/// and a list item's further paragraph is never a loose `paragraph`.
#[test]
fn json_marks_lists_and_quotes_continued_across_pages() {
    for pdf in corpus("generated/rich-text/out") {
        let Some(json) = convert(&pdf, &["--json"]) else {
            return;
        };
        let name = pdf.display();
        let v: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        let items = v["items"].as_array().expect("items");
        let mut continued = 0;
        for (i, n) in items.iter().enumerate() {
            let ty = n["type"].as_str().unwrap_or_default();
            if ty == "paragraph" {
                let t = n["text"].as_str().unwrap_or_default();
                assert!(
                    !t.starts_with("E um segundo parágrafo")
                        && !t.starts_with("O segundo parágrafo deste item"),
                    "{name}: item paragraph came out loose: {t}"
                );
            }
            if !matches!(ty, "list" | "quote") {
                continue;
            }
            let Some(c) = n.get("continued") else {
                continue;
            };
            assert_eq!(
                c,
                &serde_json::Value::Bool(true),
                "{name}: only true is written"
            );
            continued += 1;
            let prev = items[..i]
                .iter()
                .rev()
                .find(|p| p["type"] != "footnote")
                .unwrap_or_else(|| panic!("{name}: continued item {i} is the first"));
            assert_eq!(prev["type"], n["type"], "{name}: item {i}");
            assert!(
                prev["page"].as_u64() < n["page"].as_u64(),
                "{name}: item {i}"
            );
        }
        assert!(continued >= 1, "{name}: no continued list or quote");
        // Items of one page never carry the field.
        for w in items.windows(2) {
            if w[0]["type"] == w[1]["type"] && w[0]["page"] == w[1]["page"] {
                assert!(w[1].get("continued").is_none(), "{name}: {w:?}");
            }
        }
    }
}
