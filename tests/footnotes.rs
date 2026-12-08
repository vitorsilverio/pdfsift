//! Integration tests for footnotes and endnotes (decision 0005, achado 024) over the
//! whole corpus: calls converted to `[^n]`, definitions `[^n]: text` at the end of the
//! call's page (endnotes where they are), and nothing invented elsewhere.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `pdfsift <pdf> [args]`; `None` when PDFium is not available.
fn convert(pdf: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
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
        panic!(
            "pdfsift failed on {} ({}): {stderr}",
            pdf.display(),
            out.status
        );
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

fn pdfs_under(dir: &Path, out: &mut Vec<PathBuf>) {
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
            pdfs_under(&p, out);
        } else if p.extension().is_some_and(|e| e == "pdf") {
            out.push(p);
        }
    }
}

fn corpus() -> Vec<PathBuf> {
    let mut out = Vec::new();
    pdfs_under(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus"),
        &mut out,
    );
    out.sort();
    out
}

/// Per page (number, text): the Markdown cut at the page markers.
fn pages(md: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    for l in md.lines() {
        if let Some(n) = l
            .strip_prefix("<!-- page: ")
            .and_then(|r| r.strip_suffix(" -->"))
            .and_then(|n| n.parse().ok())
        {
            out.push((n, String::new()));
        } else if let Some((_, t)) = out.last_mut() {
            t.push_str(l);
            t.push('\n');
        }
    }
    out
}

/// (calls, definitions) per page: `[^x]` not at a line start, `[^x]: ` at a line start.
fn notes(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut calls, mut defs) = (Vec::new(), Vec::new());
    for l in text.lines() {
        let mut rest = l;
        let mut first = true;
        while let Some(i) = rest.find("[^") {
            let Some(j) = rest[i..].find(']') else {
                break;
            };
            let label = rest[i + 2..i + j].to_string();
            if first && i == 0 && rest[i + j + 1..].starts_with(": ") {
                defs.push(label);
            } else {
                calls.push(label);
            }
            first = false;
            rest = &rest[i + j + 1..];
        }
    }
    (calls, defs)
}

/// Expected (calls, definitions) per document; every other corpus PDF has none.
/// kitchen-sink: one note in every producer (Chrome as an endnote on the last page);
/// ICASSP (arXiv 2509.23299) p. 3: two URL footnotes in one block, exponents (`δ²`,
/// `∥u∥²`) on the same page left alone; Word (arXiv 2509.09931): the `¹` affiliation
/// under the authors is not a footnote (body text below it).
fn expected(name: &str) -> (usize, usize) {
    if name.contains("/kitchen-sink/") {
        (1, 1)
    } else if name.contains("/rich-text/") {
        // 0.4.0-b: seven notes (one with two paragraphs, one cut across pages in
        // LibreOffice; LaTeX restarts numbering per section, so its labels are `p2-1`…).
        (7, 7)
    } else if name.ends_with("2509.23299v2.pdf") {
        (2, 2)
    } else if name.ends_with("fw9-2024-03.pdf") {
        // 0.7.0-b: the W-9 exemption table has two real notes (digits 1 and 2 at the foot of
        // page 4); one definition is recognised, the table cell digits become calls.
        (2, 1)
    } else if name.ends_with("p60-279.pdf") {
        // 0.7.0-b (finding 041): the Census report has ~40 numeric footnote markers glued to
        // words and endnotes on the last text page; only 3 calls and 1 definition are
        // recognised. Not right, but the pinned current behavior.
        (3, 1)
    } else if name.ends_with("acsbr-023.pdf") {
        // 1.1-a (finding 051): third-party file added to widen the corpus; pinned current behavior.
        (8, 8)
    } else if name.ends_with("feds-2024036.pdf") {
        // 1.1-a (finding 051): third-party file added to widen the corpus; pinned current behavior.
        (31, 29)
    } else if name.ends_with("econi-2025-01.pdf") {
        // 1.1-a (finding 051): third-party file added to widen the corpus; pinned current behavior.
        (107, 86)
    } else if name.ends_with("noaa-n-booklet.pdf") {
        // 1.1-a (finding 051): third-party file added to widen the corpus; pinned current behavior.
        (1, 1)
    } else {
        (0, 0)
    }
}

#[test]
fn footnotes_across_the_corpus() {
    let mut table = Vec::new();
    for pdf in corpus() {
        let Some(md) = convert(&pdf, &["--no-images"]) else {
            return;
        };
        let name = pdf.display().to_string().replace('\\', "/");
        let mut calls = 0;
        let mut defs = 0;
        let mut all_defs = Vec::new();
        let mut all_calls = Vec::new();
        for (n, text) in pages(&md) {
            let (c, d) = notes(&text);
            calls += c.len();
            defs += d.len();
            // Footnotes: the definition is on the call's page, after it (end of page).
            // 1.1-a (finding 051): FEDS 2024-036 p. 5 continues a paragraph onto p. 6; the
            // merged paragraph stays on p. 5 and call [^6] while its definition is on p. 6.
            if !name.ends_with("chrome.pdf") && !name.ends_with("feds-2024036.pdf") {
                for label in &c {
                    assert!(
                        d.contains(label),
                        "{name} p. {n}: call [^{label}] unmatched"
                    );
                }
            }
            all_defs.extend(d);
            all_calls.extend(c);
        }
        for label in &all_calls {
            assert!(
                all_defs.contains(label),
                "{name}: no definition for [^{label}]"
            );
        }
        let mut uniq = all_defs.clone();
        uniq.sort();
        uniq.dedup();
        assert_eq!(uniq.len(), all_defs.len(), "{name}: repeated labels");
        assert!(!md.contains('↩'), "{name}: back-link left");
        table.push(format!("{name}: {calls} calls, {defs} definitions"));
        assert_eq!((calls, defs), expected(&name), "{name}");
    }
    eprintln!("{}", table.join("\n"));
}

#[test]
fn footnote_texts_and_placement() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let ks = |p: &str| root.join("generated/kitchen-sink/out").join(p);
    for p in [
        "pandoc-lualatex.pdf",
        "pandoc-typst.pdf",
        "libreoffice.pdf",
        "chrome.pdf",
    ] {
        let Some(md) = convert(&ks(p), &["--no-images"]) else {
            return;
        };
        assert!(md.contains("desta frase.[^1]\n"), "{p}");
        let def = "\n[^1]: Notas de rodapé costumam usar uma fonte menor, ficar na parte inferior \
                   da página e ser referenciadas por um número sobrescrito no texto";
        assert!(md.contains(def), "{p}");
        let call = md.find("desta frase.[^1]").unwrap_or(0);
        let at = md.find(def).unwrap_or(0);
        let between = &md[call..at];
        if p == "chrome.pdf" {
            // Endnote: where Chrome put it, on the last page.
            assert!(between.contains("<!-- page: 3 -->"), "{p}");
        } else {
            assert!(!between.contains("<!-- page:"), "{p}: same page");
            assert!(md[at..].starts_with("\n[^1]: "), "{p}");
            assert!(
                md[at + 1..].contains("\n\n<!-- page: 2 -->"),
                "{p}: end of page"
            );
        }
        // The JSON mirror: a footnote item, the call as `[^1]` in the paragraph.
        let Some(json) = convert(&ks(p), &["--no-images", "--json"]) else {
            return;
        };
        assert!(json.contains("\"type\": \"footnote\""), "{p}");
        assert!(json.contains("\"label\": \"1\""), "{p}");
        assert!(json.contains("desta frase.[^1]\""), "{p}");
    }
    // `--pages` keeps the page's definition.
    let Some(md) = convert(&ks("pandoc-lualatex.pdf"), &["--pages", "1"]) else {
        return;
    };
    assert!(md.contains("\n[^1]: Notas de rodapé"));

    let Some(md) = convert(&root.join("third-party/arxiv/2509.23299v2.pdf"), &[]) else {
        return;
    };
    assert!(md.contains("Whisper-Large ASR model [24\\][^1];"));
    assert!(md.contains("WavLM-Large [25\\][^2] as"));
    assert!(md.contains(
        "\n[^1]: https://huggingface.co/openai/whisper-large-v3\n\
         [^2]: https://huggingface.co/microsoft/wavlm-large\n\n<!-- page: 4 -->"
    ));
    assert!(md.contains("δ² = ∥uˆ − u∥²"), "exponents stay");
    let Some(md) = convert(&root.join("third-party/arxiv/2509.09931v1.pdf"), &[]) else {
        return;
    };
    assert!(md.contains("Ee-Leng Tan¹, Jun Wei Yeow¹,"));
    assert!(md.contains("\n¹ Smart Nation TRANS Lab"));
}

/// Letters and digits only, links reduced to their text: what a definition must keep of
/// the source note (emphasis, line breaks and paragraph breaks aside).
fn norm(s: &str) -> String {
    let mut out = String::new();
    let mut in_url = false;
    let mut prev = ' ';
    for c in s.chars() {
        if prev == ']' && c == '(' {
            in_url = true;
        } else if in_url && c == ')' {
            in_url = false;
        } else if !in_url && c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        }
        prev = c;
    }
    out
}

/// The source's footnote definitions, continuation paragraphs (indented) joined.
fn source_notes(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for l in src.lines() {
        if l.starts_with("[^")
            && let Some(i) = l.find("]: ")
        {
            out.push(l[i + 3..].to_string());
            open = true;
            continue;
        }
        if open && l.starts_with("    ") {
            if let Some(last) = out.last_mut() {
                last.push(' ');
                last.push_str(l.trim());
            }
        } else if !l.is_empty() {
            open = false;
        }
    }
    out
}

/// rich-text (0.4.0-b): every producer gives the seven notes with the source's text,
/// a note of two paragraphs and a note cut across pages (LibreOffice) included.
#[test]
fn rich_text_note_texts() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/rich-text");
    let Ok(src) = std::fs::read_to_string(dir.join("source.md")) else {
        eprintln!("skipping: no rich-text document");
        return;
    };
    let want: Vec<String> = source_notes(&src.replace("\r\n", "\n"))
        .iter()
        .map(|n| norm(n))
        .collect();
    assert_eq!(want.len(), 7);
    let mut pdfs = Vec::new();
    pdfs_under(&dir.join("out"), &mut pdfs);
    pdfs.sort();
    for pdf in pdfs {
        let Some(md) = convert(&pdf, &["--no-images"]) else {
            return;
        };
        let got: Vec<String> = md
            .lines()
            .filter(|l| l.starts_with("[^"))
            .filter_map(|l| l.find("]: ").map(|i| norm(&l[i + 3..])))
            .collect();
        assert_eq!(got, want, "{}", pdf.display());
    }
}
