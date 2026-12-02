//! Integration tests for inline Markdown (achado 022): emphasis, inline code and links
//! over the whole corpus. The generated documents are compared with their `source.md`;
//! the ones without inline styling must not gain any.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `pdfsift <pdf>`; `None` when PDFium is not available.
fn convert(pdf: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .arg("--no-images")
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

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn generated(doc: &str) -> Vec<PathBuf> {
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

/// Emphasis markers and link openers outside code spans and HTML comments: `*` not
/// escaped, and `](`.
fn inline_marks(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in md.lines().filter(|l| !l.starts_with("<!--")) {
        let mut code = false;
        let mut prev = ' ';
        for (i, c) in line.char_indices() {
            match c {
                '`' => code = !code,
                '*' if !code && prev != '\\' => out.push(line.to_string()),
                ']' if !code && prev != '\\' && line[i..].starts_with("](") => {
                    out.push(line.to_string())
                }
                _ => {}
            }
            prev = c;
        }
    }
    out.dedup();
    out
}

#[test]
fn kitchen_sink_emphasis_code_and_link_match_the_source() {
    let pdfs = generated("kitchen-sink");
    assert!(pdfs.len() >= 4, "kitchen-sink PDFs not found");
    for pdf in pdfs {
        let Some(md) = convert(&pdf) else { return };
        let want = concat!(
            "conter **texto em negrito**, *texto em itálico*, ",
            "***os dois ao mesmo tempo***, `código inline` e um ",
            "[link para o repositório](https://github.com/vitorsilverio/pdfsift). Há ainda",
        );
        assert!(
            md.contains(want),
            "{}: missing {want} in {md}",
            pdf.display()
        );
        // Headings are bold through: never wrapped.
        assert!(
            !md.lines().any(|l| l.starts_with('#') && l.contains("**")),
            "{}: bold heading wrapped",
            pdf.display()
        );
        // Exactly one emphasised line in the whole document.
        let marked = inline_marks(&md);
        assert_eq!(marked.len(), 1, "{}: {marked:#?}", pdf.display());
    }
}

#[test]
fn documents_without_inline_styling_gain_none() {
    for doc in ["hard-tables", "two-columns", "images"] {
        for pdf in generated(doc) {
            let Some(md) = convert(&pdf) else { return };
            // Typst sets the abstract label `Resumo` in bold, run-in before the
            // abstract (not in `source.md`): the PDF's own emphasis (achado 028).
            let md = md.replace("**Resumo** Este documento", "Resumo Este documento");
            let marked = inline_marks(&md);
            assert!(marked.is_empty(), "{}: {marked:#?}", pdf.display());
        }
    }
}

#[test]
fn images_inline_code_matches_the_source() {
    for pdf in generated("images") {
        let Some(md) = convert(&pdf) else { return };
        assert!(
            md.contains("num arquivo `.jpg`, sem decodificar"),
            "{}",
            pdf.display()
        );
    }
}

#[test]
fn third_party_links_and_run_in_headings() {
    let tp = root().join("third-party");
    let Some(usgs) = convert(&tp.join("usgs/fs20243057.pdf")) else {
        return;
    };
    // URLs broken at line ends come back whole from their annotations, bare.
    for url in [
        "accessible at https://rconnect.usgs.gov/crnmap/CRNmap.html and \
         https://dashboard.waterdata.usgs.gov/.",
        "at https://www.usgs.gov/programs/groundwater-and-streamflow-information-program.",
        "Visit https://www.usgs.gov/mission-areas/water-resources/observing-systems-division ",
    ] {
        assert!(usgs.contains(url), "USGS: missing {url}");
    }
    assert!(!usgs.contains("](http"), "USGS: duplicated link");

    let Some(acm) = convert(&tp.join("arxiv/2502.12447v3.pdf")) else {
        return;
    };
    // `LinBiolinumTBO` run-in heading: bold, and still in its paragraph.
    assert!(acm.contains("\n**Reasoning** Recent studies highlight"));
    assert!(acm.contains("Dewey’s seminal work, *How We Think* [17]"));
    // Internal links (citations) stay plain.
    assert!(!acm.contains("](#") && !acm.contains("[35]("));

    let Some(word) = convert(&tp.join("arxiv/2509.09931v1.pdf")) else {
        return;
    };
    // `mailto:` links over the addresses themselves: bare.
    assert!(word.contains("etanel@ntu.edu.sg, junwei004@e.ntu.edu.sg,"));
    assert!(!word.contains("](mailto:"));

    let Some(icassp) = convert(&tp.join("arxiv/2509.23299v2.pdf")) else {
        return;
    };
    // `NimbusRomNo9L-Medi` is bold; `CMMI10` math letters are not emphasis.
    assert!(icassp.contains("**Training data.** All models"));
    assert!(icassp.contains("we propose **MeanFlowSE**"));
    assert!(icassp.contains("https://github.com/Hello3orld/MeanFlowSE."));
}

/// `rich-text` (achado 023): emphasis across line breaks, code spans, emphasis in list
/// items and cells, short and long links, bare URLs broken across lines.
#[test]
fn rich_text_matches_the_source() {
    let pdfs = generated("rich-text");
    assert!(pdfs.len() >= 5, "rich-text PDFs not found");
    for pdf in pdfs {
        let Some(md) = convert(&pdf) else { return };
        let latex = pdf.ends_with("pandoc-lualatex.pdf");
        let mut want = vec![
            "em **negrito**, outra em *itálico* e uma terceira em \
             ***negrito e itálico ao mesmo tempo***,",
            "a configuração **obrigatória** do servidor",
            "no *x* de uma fórmula",
            "*atravessa o fim da linha e continua na linha seguinte sem que o autor tenha \
             marcado nada de especial no ponto da quebra*, e depois",
            "o comando `pdfsift dump` mostra",
            "a função `PdfPageText::chars()` devolve",
            "- um item com *itálico* e com `código` na mesma linha;",
            "como o [site do Pandoc](https://pandoc.org",
            "ou pode ser o próprio endereço, como https://www.example.com.",
            "extraído: https://www.example.com/documentacao/manual-do-usuario/capitulo-12/\
             secao-quatro/exemplos-de-configuracao-avancada.html?versao=2026&idioma=pt-BR.",
            "[este link aponta para a especificação do formato PDF publicada como norma \
             internacional](https://www.iso.org/standard/75839.html)",
            "como a seção sobre citações mais adiante",
            "[repositório do Typst](https://github.com/typst/typst)",
        ];
        if !latex {
            // LaTeX's table is a layout block (fenced, no inline markup).
            want.extend(["| **importante** |", "| texto **forte** e *leve* |"]);
        }
        for w in want {
            assert!(md.contains(w), "{}: missing {w}", pdf.display());
        }
        // A fully bold paragraph is not wrapped.
        assert!(
            !md.contains("**Este parágrafo inteiro"),
            "{}",
            pdf.display()
        );
    }
}
