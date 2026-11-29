//! Integration test: `pdfsift blocks` over the generated kitchen-sink corpus.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the test is
//! skipped with a message instead of failing.

use std::path::Path;
use std::process::Command;

const PRODUCERS: &[&str] = &["pandoc-lualatex", "pandoc-typst", "libreoffice", "chrome"];

struct Block {
    lines: usize,
    style: String,
    text: String,
}

/// Runs `pdfsift blocks`; `None` when PDFium is not available.
fn run_blocks(pdf: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("blocks")
        .arg(pdf)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            return None;
        }
        panic!("pdfsift blocks failed on {}: {stderr}", pdf.display());
    }
    Some(String::from_utf8(out.stdout).expect("output is UTF-8"))
}

/// Parses the debug output: a header line `[  n] … N line(s)  12.0pt style`
/// followed by the text line.
fn parse(out: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut lines = out.lines();
    while let Some(l) = lines.next() {
        if !l.starts_with('[') {
            continue;
        }
        let fields: Vec<&str> = l.split_whitespace().collect();
        let n = fields
            .iter()
            .position(|f| f.starts_with("line"))
            .and_then(|i| fields[i - 1].parse().ok())
            .expect("line count");
        let style = fields.last().expect("style").to_string();
        let text = lines.next().unwrap_or_default().trim().to_string();
        blocks.push(Block {
            lines: n,
            style,
            text,
        });
    }
    blocks
}

#[test]
fn kitchen_sink_blocks() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/kitchen-sink/out");
    for producer in PRODUCERS {
        let pdf = dir.join(format!("{producer}.pdf"));
        let Some(out) = run_blocks(&pdf) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        // Deterministic output.
        assert_eq!(
            run_blocks(&pdf).as_deref(),
            Some(out.as_str()),
            "{producer}"
        );

        let blocks = parse(&out);
        let find = |prefix: &str| {
            blocks
                .iter()
                .find(|b| b.text.starts_with(prefix))
                .unwrap_or_else(|| panic!("{producer}: no block starting with {prefix:?}"))
        };

        // Headings are blocks of their own, and Chrome's "Intr" + "odução" is one word.
        assert_eq!(find("Introdução").text, "Introdução", "{producer}");
        assert_eq!(
            find("Um subtítulo").text,
            "Um subtítulo de terceiro nível",
            "{producer}"
        );
        assert!(
            !blocks.iter().any(|b| b.text.starts_with("Intr ")),
            "{producer}"
        );

        // Paragraphs are one block each.
        let p = find("Este documento existe");
        assert!(
            p.text.ends_with("erro mensurável."),
            "{producer}: {}",
            p.text
        );
        assert!(p.lines >= 3, "{producer}");

        // Ligatures are not split ("ef iciência" was the first bug seen in LaTeX).
        let p = find("Palavras com ligaduras");
        assert!(p.text.contains("eficiência"), "{producer}: {}", p.text);

        // One block per list item, marker included, continuation lines kept.
        assert_eq!(
            find("• Primeiro item").text,
            "• Primeiro item da lista",
            "{producer}"
        );
        let item = find("• Segundo item");
        assert!(
            item.text.ends_with("continuação de itens"),
            "{producer}: {}",
            item.text
        );
        assert_eq!(item.lines, 2, "{producer}");
        find("1. Preparar o ambiente");

        // The code block is one monospaced block with its 6 lines.
        let code = find("fn main() {");
        assert_eq!((code.lines, code.style.as_str()), (6, "mono"), "{producer}");

        // Inline code in Chrome (one glyph per text object) comes back as words.
        assert!(
            blocks.iter().any(|b| b.text.contains("código inline")),
            "{producer}"
        );
    }
}
