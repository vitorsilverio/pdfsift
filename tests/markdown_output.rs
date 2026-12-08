//! Integration tests: `pdfsift <file.pdf>` (Markdown output, achado 011) over the
//! generated corpus, compared structurally with each `source.md`, plus sanity checks on
//! the third-party corpus.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

fn corpus(sub: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    pdfs_under(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/corpus")
            .join(sub),
        &mut out,
    );
    out.sort();
    out
}

fn source_md(pdf: &Path) -> String {
    let doc = pdf.parent().and_then(Path::parent).expect("corpus layout");
    std::fs::read_to_string(doc.join("source.md"))
        .expect("source.md")
        .replace("\r\n", "\n")
}

/// The title (front matter, level 1) and the ATX headings of `source.md`.
fn source_headings(md: &str) -> Vec<(usize, String)> {
    let mut parts = md.splitn(3, "---\n");
    let (front, body) = (parts.nth(1).unwrap_or(""), parts.next().unwrap_or(""));
    let mut out = Vec::new();
    if let Some(t) = front.lines().find_map(|l| l.strip_prefix("title: ")) {
        out.push((1, t.trim().to_string()));
    }
    let mut fence = false;
    for l in body.lines() {
        if l.starts_with("```") {
            fence = !fence;
        }
        if fence {
            continue;
        }
        let n = l.chars().take_while(|&c| c == '#').count();
        if n > 0 && l[n..].starts_with(' ') {
            out.push((n, l[n + 1..].trim().to_string()));
        }
    }
    out
}

fn output_headings(md: &str) -> Vec<(usize, String)> {
    md.lines()
        .filter_map(|l| {
            let n = l.chars().take_while(|&c| c == '#').count();
            (n > 0 && l[n..].starts_with(' ')).then(|| (n, l[n + 1..].replace('\\', "")))
        })
        .collect()
}

#[test]
fn headings_match_the_source_for_every_producer() {
    let pdfs = corpus("generated");
    let mut failures = Vec::new();
    for pdf in &pdfs {
        let Some(md) = convert(pdf, &[]) else { return };
        let want = source_headings(&source_md(pdf));
        let got = output_headings(&md);
        if got != want {
            failures.push(format!(
                "{}:\n  want {want:?}\n  got  {got:?}",
                pdf.display()
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn output_format_invariants() {
    for pdf in corpus("generated")
        .iter()
        .chain(corpus("third-party").iter())
    {
        let Some(md) = convert(pdf, &[]) else { return };
        let name = pdf.display();
        assert!(md.starts_with("<!-- pdfsift: source="), "{name}");
        assert!(md.ends_with('\n') && !md.ends_with("\n\n"), "{name}");
        assert!(!md.contains("\n\n\n"), "{name}");
        assert!(md.contains("<!-- page: 1 -->"), "{name}");
        // Deterministic.
        assert_eq!(Some(&md), convert(pdf, &[]).as_ref(), "{name}");
        // No PDFium hyphen marker or soft hyphen left in the text.
        // Finding 051: the OCR layer of nasa/tn-d-4349.pdf holds two literal U+00AD chars
        // (a figure label); they come from the file, not from de-hyphenation.
        if !name
            .to_string()
            .replace('\\', "/")
            .ends_with("nasa/tn-d-4349.pdf")
        {
            assert!(!md.contains(['\u{2}', '\u{AD}']), "{name}");
        }
        // At least one heading on every document of both corpora.
        assert!(!output_headings(&md).is_empty(), "{name}");
    }
}

/// Every paragraph of two-columns' `source.md` comes out as one paragraph, whole: reading
/// order, paragraph continuation across columns and pages, and de-hyphenation. LaTeX
/// leaves no hyphen signal, so its 5 lexical errors (achado 009) break 2 paragraphs.
#[test]
fn two_columns_paragraphs_are_whole() {
    for pdf in corpus("generated/two-columns") {
        let Some(md) = convert(&pdf, &[]) else { return };
        let out: Vec<String> = md
            .split("\n\n")
            .map(|b| {
                b.lines()
                    .filter(|l| !l.starts_with("<!--"))
                    .collect::<Vec<_>>()
                    .join(" ")
                    .replace('\\', "")
            })
            .collect();
        let src = source_md(&pdf);
        let body = src.splitn(3, "---\n").nth(2).unwrap_or("");
        let paragraphs: Vec<String> = body
            .split("\n\n")
            .map(|p| p.trim().replace('\u{AD}', ""))
            .filter(|p| !p.is_empty() && !p.starts_with('#'))
            .collect();
        let missing: Vec<&String> = paragraphs.iter().filter(|p| !out.contains(p)).collect();
        let allowed = if pdf.ends_with("pandoc-lualatex.pdf") {
            2
        } else {
            0
        };
        assert!(
            missing.len() <= allowed,
            "{}: {} of {} paragraphs not found whole: {missing:#?}",
            pdf.display(),
            missing.len(),
            paragraphs.len()
        );
    }
}

/// `pdfsift x.pdf | head -c 10` must not panic: a closed pipe ends the output quietly.
#[test]
fn broken_pipe_does_not_panic() {
    // The largest output of the corpus (≈ 40 kB, far more than a pipe buffer).
    let Some(pdf) = corpus("third-party")
        .into_iter()
        .find(|p| p.ends_with("2502.12447v3.pdf"))
    else {
        return;
    };
    if convert(&pdf, &[]).is_none() {
        return;
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(&pdf)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut buf = [0u8; 10];
    child
        .stdout
        .take()
        .expect("stdout")
        .read_exact(&mut buf)
        .expect("read");
    // The read end is dropped here: the rest of the write hits a closed pipe.
    let out = child.wait_with_output().expect("wait");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
}

#[test]
fn page_selection_and_markers_off() {
    let Some(pdf) = corpus("generated/two-columns")
        .into_iter()
        .find(|p| p.ends_with("chrome.pdf"))
    else {
        return;
    };
    let Some(md) = convert(&pdf, &["--pages", "2", "--no-page-markers"]) else {
        return;
    };
    assert!(md.starts_with("<!-- pdfsift: source=chrome.pdf pages=2/3 -->\n"));
    assert!(!md.contains("<!-- page:"));
    assert!(md.contains("# Palavras compostas"));
    assert!(!md.contains("# Introdução"));
}

/// Footnote marks are Unicode superscripts, never glued digits (achado 011, 0.1.1-a);
/// since 0.4.0-c (achado 024) the kitchen-sink note is a GFM footnote for every
/// producer: `frase.[^1]` and `[^1]: Notas…` (tests/footnotes.rs checks the details).
/// Elsewhere the output has no superscript the source lacks.
#[test]
fn footnote_marks_are_superscripts() {
    const SUPS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    for pdf in corpus("generated") {
        let Some(md) = convert(&pdf, &[]) else {
            return;
        };
        let name = pdf.display().to_string().replace('\\', "/");
        if name.contains("/kitchen-sink/") {
            assert!(md.contains("desta frase.[^1]\n"), "{name}: call mark");
            for glued in ["frase.1", "frase. 1", "1Notas", "¹Notas", "↩"] {
                assert!(!md.contains(glued), "{name}: {glued}");
            }
            assert!(
                md.contains("\n[^1]: Notas de rodapé"),
                "{name}: footnote definition"
            );
        } else if name.contains("/rich-text/") {
            // Footnote document (achado 023): checked by tests/footnotes.rs.
            continue;
        } else {
            // Only the source's own superscript chars (`m³` in hard-tables).
            let count = |s: &str| s.chars().filter(|c| SUPS.contains(c)).count();
            assert!(
                count(&md) <= count(&source_md(&pdf)),
                "{name}: unexpected superscript"
            );
        }
    }
    let third = |f: &str| {
        let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/corpus/third-party/arxiv")
            .join(f);
        convert(&pdf, &[])
    };
    let Some(md) = third("2509.09931v1.pdf") else {
        return;
    };
    assert!(md.contains("Ee-Leng Tan¹, Jun Wei Yeow¹,"));
    let Some(md) = third("2509.23299v2.pdf") else {
        return;
    };
    assert!(md.contains("Boyi Kang²,¹ †"));
    assert!(md.contains("learning rate of 1 × 10⁻³ exponentially"));
    // A raised run with a letter is left alone, not half-converted.
    assert!(md.contains("−(1−γ)"));
    assert!(md.contains("\n[^1]: https://huggingface.co/openai/whisper-large-v3\n"));
}
