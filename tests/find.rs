//! Integration tests: `pdfsift find` (achado 055) over the corpus: Census Gini on its
//! page with the header, a list item of the Nigeria electricity policy, a table row of the
//! Florestal tree inventory, accent-insensitive matching, and every generated PDF against
//! its `source.md` (each heading of the source is found as a heading hit).
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel)
}

/// Runs `pdfsift find <pdf> <args>`; `None` when PDFium is not available.
fn find(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("find")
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
        panic!("pdfsift find failed on {}: {stderr}", pdf.display());
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

fn hits(pdf: &Path, args: &[&str]) -> Option<Vec<Value>> {
    let mut a = vec!["--json"];
    a.extend_from_slice(args);
    let out = find(pdf, &a)?;
    let v: Value = serde_json::from_str(&out).expect("valid JSON");
    Some(v["hits"].as_array().expect("hits").clone())
}

#[test]
fn census_gini_row_comes_with_its_header_and_page() {
    let pdf = corpus("third-party/census/p60-279.pdf");
    let Some(out) = find(&pdf, &["1996", "Gini", "--pages", "40"]) else {
        return;
    };
    assert!(
        out.starts_with("p.40 (printed 34) · Table A-4b. Selected Measures"),
        "{out}"
    );
    // Wide table: header cell of the Gini column next to the row label and the value.
    assert!(
        out.contains("| Year |") && out.contains("Gini index of income inequality"),
        "{out}"
    );
    assert!(out.contains("| 1996 |") && out.contains("0.455"), "{out}");
    // The text is a few lines, not the table.
    assert!(out.lines().count() <= 8, "{out}");

    // Only the Gini column next to the label when the value is what matched.
    let out = find(&pdf, &["0.455", "--pages", "40"]).expect("ran before");
    assert!(out.contains("| 1996 | 0.455 |"), "{out}");
    assert!(out.contains("(columns shown: 2 of 19)"), "{out}");

    let h = hits(&pdf, &["0.455", "--pages", "40"]).expect("ran before");
    assert_eq!(h[0]["page"], 40);
    // The folio printed on the page (front matter is numbered i-iv).
    assert_eq!(h[0]["printed_page"], "34");
    assert_eq!(h[0]["kind"], "table");
    assert_eq!(h[0]["row"][0], "1996");
    assert_eq!(h[0]["header"][0], "Year");
}

#[test]
fn list_item_hit_names_page_and_section() {
    let pdf = corpus("third-party/zenodo/19543243-electricity-policy-nigeria.pdf");
    let Some(out) = find(&pdf, &["offtake"]) else {
        return;
    };
    assert!(
        out.starts_with(
            "p.11 (printed 1000) · 2.2 Barriers to the Policy\n> 6. Offtake problems\n"
        ),
        "{out}"
    );
    assert!(
        out.contains("1 hit (showing 1); if a hit is not enough, read its page: pdfsift "),
        "{out}"
    );
}

#[test]
fn table_row_of_a_continued_table_takes_the_first_pages_header() {
    let pdf = corpus("third-party/zenodo/18880565-arborizacao-florestal.pdf");
    let Some(out) = find(&pdf, &["dracaena"]) else {
        return;
    };
    // The row is on p. 7 (pdftotext -f 7): the join used to put it on p. 6.
    assert!(out.starts_with("p.7 · Tabela 1"), "{out}");
    assert!(out.contains("| NOME CIENTÍFICO | NOME POPULAR |"), "{out}");
    assert!(
        out.contains("| Dracaena spp. | Drassena | 6 | 0,26% | E |"),
        "{out}"
    );
}

#[test]
fn matching_ignores_case_accents_and_spacing() {
    let pdf = corpus("third-party/zenodo/18880565-arborizacao-florestal.pdf");
    let Some(a) = hits(&pdf, &["INVENTARIO   E diagnostico"]) else {
        return;
    };
    let b = hits(&pdf, &["inventário e diagnóstico"]).expect("ran before");
    assert!(!a.is_empty());
    assert_eq!(a, b);
}

#[test]
fn several_terms_rank_hits_with_more_terms_first_and_max_cuts() {
    let pdf = corpus("third-party/zenodo/18880565-arborizacao-florestal.pdf");
    let Some(all) = hits(&pdf, &["inventario", "florestal", "--max", "1000"]) else {
        return;
    };
    let one = hits(&pdf, &["inventario", "florestal", "--max", "1"]).expect("ran before");
    assert_eq!(one.len(), 1);
    assert_eq!(one[0], all[0]);
    let text = find(&pdf, &["inventario", "florestal", "--max", "2"]).expect("ran before");
    assert!(text.contains("(showing 2, raise --max for more)"), "{text}");
}

#[test]
fn no_hits_exit_zero_with_suggestions_and_pages_out_of_range_exit_two() {
    let pdf = corpus("third-party/zenodo/18880565-arborizacao-florestal.pdf");
    let Some(out) = find(&pdf, &["zzzqqq"]) else {
        return;
    };
    assert!(
        out.starts_with("no hits for \"zzzqqq\" in 31 pages"),
        "{out}"
    );
    assert!(out.contains("pdfsift info") && out.contains("pdfsift toc"));

    let o = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["find"])
        .arg(&pdf)
        .args(["x", "--pages", "99"])
        .output()
        .expect("run");
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn output_is_deterministic_and_a_unit_is_never_a_long_paragraph() {
    let pdf = corpus("third-party/arxiv/2502.12447v3.pdf");
    let Some(a) = hits(&pdf, &["the", "--max", "1000"]) else {
        return;
    };
    let b = hits(&pdf, &["the", "--max", "1000"]).expect("ran before");
    assert_eq!(a, b);
    assert!(a.len() > 20);
    for h in &a {
        if h["kind"] != "table" {
            let n = h["text"].as_str().expect("text").chars().count();
            assert!(n <= 310, "{n} chars: {h}");
        }
    }
}

/// Every heading of `source.md` of every generated PDF is found as a heading hit with
/// its page and the right enclosing path; reports a per-producer table with --nocapture.
#[test]
fn generated_corpus_headings_of_source_md_are_found() {
    let mut rows = Vec::new();
    let mut misses = Vec::new();
    let base = corpus("generated");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&base)
        .expect("corpus")
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    for dir in dirs {
        let Ok(source) = std::fs::read_to_string(dir.join("source.md")) else {
            continue;
        };
        // ATX headings outside the YAML front matter, HTML comments and code fences.
        let body = match source
            .strip_prefix(
                "---
",
            )
            .and_then(|r| {
                r.split_once(
                    "
---
",
                )
            }) {
            Some((_, rest)) => rest,
            None => &source,
        };
        let (mut comment, mut fence) = (false, false);
        let mut headings: Vec<String> = Vec::new();
        for l in body.lines() {
            if l.contains("<!--") {
                comment = true;
            }
            if l.starts_with("```") {
                fence = !fence;
            }
            if !comment && !fence && l.starts_with('#') {
                let h = l.trim_start_matches('#').trim();
                if !h.is_empty() && !h.contains(['`', '*', '$']) {
                    headings.push(h.to_string());
                }
            }
            if l.contains("-->") {
                comment = false;
            }
        }
        let mut pdfs: Vec<PathBuf> = std::fs::read_dir(dir.join("out"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "pdf"))
            .collect();
        pdfs.sort();
        for pdf in pdfs {
            // One search for all headings: terms are OR-ed.
            let mut args: Vec<&str> = headings.iter().map(String::as_str).collect();
            args.extend(["--max", "1000"]);
            let Some(v) = hits(&pdf, &args) else {
                return;
            };
            let heading_hits: Vec<String> = v
                .iter()
                .filter(|x| x["kind"] == "heading")
                .map(|x| x["text"].as_str().unwrap_or("").to_lowercase())
                .collect();
            let mut found = 0;
            for h in &headings {
                if heading_hits.iter().any(|t| t.contains(&h.to_lowercase())) {
                    found += 1;
                } else {
                    misses.push(format!("{}: {h}", pdf.display()));
                }
            }
            rows.push(format!(
                "{:<14} {:<18} {found}/{}",
                dir.file_name().unwrap().to_string_lossy(),
                pdf.file_stem().unwrap().to_string_lossy(),
                headings.len()
            ));
        }
    }
    eprintln!("{}", rows.join("\n"));
    assert!(!rows.is_empty());
    assert!(
        misses.is_empty(),
        "headings not found:\n{}",
        misses.join("\n")
    );
}
