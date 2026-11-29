//! Integration tests: `pdfsift blocks` over the generated corpus (kitchen-sink,
//! two-columns, and invariants on every other document found).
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
    /// `Some(reason)` for page furniture (`[furniture: reason]`, finding 008).
    furniture: Option<String>,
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
/// (plus `  [furniture: reason]` for page furniture) followed by the text line.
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
        let style = fields
            .iter()
            .position(|f| f.ends_with("pt"))
            .and_then(|i| fields.get(i + 1))
            .expect("style")
            .to_string();
        let furniture = l
            .split("[furniture: ")
            .nth(1)
            .map(|r| r.trim_end_matches(']').to_string());
        let text = lines.next().unwrap_or_default().trim().to_string();
        blocks.push(Block {
            lines: n,
            style,
            text,
            furniture,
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

        // Tables and lists must not be mistaken for page columns (finding 005).
        assert!(
            pages(&out)
                .iter()
                .all(|p| p.regions.iter().all(|r| r.columns == 1)),
            "{producer}: kitchen-sink has no multi-column page"
        );

        let all = parse(&out);
        // Every page has a page number (finding 008), kept out of the body blocks.
        assert!(
            all.iter().filter(|b| b.furniture.is_some()).count() >= 3,
            "{producer}: page furniture"
        );
        let blocks: Vec<&Block> = all.iter().filter(|b| b.furniture.is_none()).collect();
        let find = |prefix: &str| {
            blocks
                .iter()
                .copied()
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

// ---------------------------------------------------------------- columns

struct Region {
    columns: usize,
    width: f32,
}

struct PageBlock {
    width: f32,
    region: usize,
    text: String,
}

struct Page {
    regions: Vec<Region>,
    /// Blocks in reading order (furniture excluded).
    blocks: Vec<PageBlock>,
    /// Texts of the furniture blocks (after `-- furniture`).
    furniture: Vec<String>,
}

/// The number after `key` (`w= 42.5` -> 42.5).
fn num_after(line: &str, key: &str) -> f32 {
    let rest = &line[line.find(key).expect(key) + key.len()..];
    rest.split_whitespace()
        .next()
        .and_then(|v| v.parse().ok())
        .expect("number")
}

/// Pages with their regions (`-- region i: band b, column c/n ...`) and blocks; each
/// block belongs to the last region announced before it, except the blocks after
/// `-- furniture`, which are the page's furniture.
fn pages(out: &str) -> Vec<Page> {
    let mut pages: Vec<Page> = Vec::new();
    let mut lines = out.lines();
    let mut in_furniture = false;
    while let Some(l) = lines.next() {
        if l.starts_with("== page") {
            in_furniture = false;
            pages.push(Page {
                regions: Vec::new(),
                blocks: Vec::new(),
                furniture: Vec::new(),
            });
        } else if l.starts_with("-- furniture") {
            in_furniture = true;
        } else if in_furniture && l.starts_with('[') {
            let page = pages.last_mut().expect("furniture before page");
            page.furniture
                .push(lines.next().unwrap_or_default().trim().to_string());
        } else if let Some(rest) = l.strip_prefix("-- region") {
            let page = pages.last_mut().expect("region before page");
            let cols = rest.split("column ").nth(1).expect("column");
            let columns = cols
                .split(|c: char| c == '/' || c.is_whitespace())
                .nth(1)
                .and_then(|n| n.parse().ok())
                .expect("column count");
            page.regions.push(Region {
                columns,
                width: num_after(l, "w="),
            });
        } else if l.starts_with('[') {
            let page = pages.last_mut().expect("block before page");
            let region = page
                .regions
                .len()
                .checked_sub(1)
                .expect("block before region");
            let text = lines.next().unwrap_or_default().trim().to_string();
            page.blocks.push(PageBlock {
                width: num_after(l, "w="),
                region,
                text,
            });
        }
    }
    pages
}

/// Every PDF of the generated corpus, sorted (tolerates documents added later).
fn corpus_pdfs() -> Vec<std::path::PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated");
    let mut out = Vec::new();
    for doc in std::fs::read_dir(&root).expect("corpus dir").flatten() {
        let Ok(files) = std::fs::read_dir(doc.path().join("out")) else {
            continue;
        };
        for f in files.flatten() {
            if f.path().extension().is_some_and(|e| e == "pdf") {
                out.push(f.path());
            }
        }
    }
    out.sort();
    out
}

/// Opening words of each paragraph and the headings of `source.md`, in order (the
/// abstract comes from the YAML front matter).
fn source_keys(md: &str) -> Vec<String> {
    let md = md.replace("\r\n", "\n");
    let mut parts = md.splitn(3, "---");
    let (front, body) = (parts.nth(1).unwrap_or(""), parts.next().unwrap_or(""));
    let mut keys = Vec::new();
    if let Some(a) = front.split("abstract: |").nth(1) {
        keys.push(first_words(a));
    }
    for p in body.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        match p.strip_prefix("# ") {
            Some(h) => keys.push(format!("# {h}")),
            None => keys.push(first_words(p)),
        }
    }
    keys
}

fn first_words(t: &str) -> String {
    t.split_whitespace().take(3).collect::<Vec<_>>().join(" ")
}

fn unwrap_lines(t: &str) -> String {
    t.replace(" ⏎ ", " ")
}

#[test]
fn two_columns_reading_order() {
    // (producer, pages laid out in two columns). The 5th LibreOffice page has a
    // single line, which is not enough to see a gutter.
    const PRODUCERS: &[(&str, usize)] = &[
        ("pandoc-lualatex", 3),
        ("pandoc-typst", 3),
        ("libreoffice", 4),
        ("libreoffice-tagged", 4),
        ("chrome", 3),
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/two-columns");
    let md = std::fs::read_to_string(dir.join("source.md")).expect("source.md");
    let keys = source_keys(&md);
    assert!(keys.len() > 15, "{keys:?}");
    for (producer, two_col_pages) in PRODUCERS {
        let Some(out) = run_blocks(&dir.join(format!("out/{producer}.pdf"))) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        let ps = pages(&out);
        for (i, p) in ps.iter().enumerate().take(*two_col_pages) {
            assert!(
                p.regions.iter().any(|r| r.columns == 2),
                "{producer}: page {} has two columns",
                i + 1
            );
            // A5 page of 420 pt: a column is about 160-165 pt wide, and no block of a
            // column region is wider (finding 004: blocks of 333 pt crossed the gutter).
            for b in &p.blocks {
                let r = &p.regions[b.region];
                if r.columns >= 2 {
                    assert!(r.width < 175.0, "{producer}: column of {} pt", r.width);
                    assert!(
                        b.width <= r.width + 0.5,
                        "{producer}: block wider than its column: {}",
                        b.text
                    );
                }
            }
        }

        // Reading order: paragraphs and headings appear in source order.
        let blocks: Vec<String> = ps
            .iter()
            .flat_map(|p| &p.blocks)
            .map(|b| unwrap_lines(&b.text))
            .collect();
        let text = blocks.join(" ");
        let mut last = 0;
        for k in &keys {
            let pos = match k.strip_prefix("# ") {
                // Headings: a whole block, compared without spaces and without the
                // line-end hyphen (LibreOffice hyphenates `Hifenização tipo- ⏎ gráfica`;
                // extraction keeps the hyphen, de-hyphenation is a later stage).
                Some(h) => {
                    let want: String = h.split_whitespace().collect();
                    let mut offset = 0;
                    let mut found = None;
                    for b in &blocks {
                        let got: String = b.replace("- ", "").split_whitespace().collect();
                        if got == want && offset >= last {
                            found = Some(offset);
                            break;
                        }
                        offset += b.len() + 1;
                    }
                    found
                }
                None => text[last..].find(k.as_str()).map(|p| p + last),
            };
            last = pos.unwrap_or_else(|| panic!("{producer}: {k:?} missing or out of order"));
        }
    }
}

#[test]
fn every_corpus_pdf_keeps_blocks_inside_their_columns() {
    let pdfs = corpus_pdfs();
    assert!(!pdfs.is_empty());
    for pdf in pdfs {
        let Some(out) = run_blocks(&pdf) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        for p in pages(&out) {
            for b in &p.blocks {
                let r = &p.regions[b.region];
                assert!(
                    r.columns == 1 || b.width <= r.width + 0.5,
                    "{}: block wider than its column: {}",
                    pdf.display(),
                    b.text
                );
            }
        }
    }
}

// ---------------------------------------------------------------- furniture

/// `title:` of the YAML front matter.
fn source_title(md: &str) -> String {
    md.lines()
        .find_map(|l| l.strip_prefix("title:"))
        .map(|t| t.trim().to_string())
        .unwrap_or_default()
}

/// Whether `t` is something a producer prints as page furniture in this corpus
/// (finding 008): a page number (`3`, `2/3`), Chrome's date, URL and document title,
/// or a LaTeX running head (a `# ` heading of the source in capitals).
fn is_expected_furniture(t: &str, title: &str, headings: &[String]) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let number = digits(t)
        || t.split_once('/')
            .is_some_and(|(a, b)| digits(a) && digits(b));
    let date = t.len() == 17 && t.chars().filter(char::is_ascii_digit).count() == 12;
    number
        || date
        || t.starts_with("file:///")
        || t == title
        || headings.iter().any(|h| h.to_uppercase() == t)
}

#[test]
fn corpus_furniture() {
    // (document, producer, furniture blocks counted by hand on the PDFs). Chrome: date
    // + title header and URL + `n/N` footer on every page; LibreOffice and Typst: a
    // centred page number; LaTeX: the number in the footer of page 1, then running
    // title + number in the header.
    const EXPECTED: &[(&str, &str, usize)] = &[
        ("hard-tables", "chrome", 12),
        ("hard-tables", "libreoffice", 3),
        ("hard-tables", "libreoffice-tagged", 3),
        ("hard-tables", "pandoc-lualatex", 5),
        ("hard-tables", "pandoc-typst", 3),
        ("kitchen-sink", "chrome", 12),
        ("kitchen-sink", "libreoffice", 3),
        ("kitchen-sink", "pandoc-lualatex", 3),
        ("kitchen-sink", "pandoc-typst", 3),
        ("two-columns", "chrome", 12),
        ("two-columns", "libreoffice", 5),
        ("two-columns", "libreoffice-tagged", 5),
        ("two-columns", "pandoc-lualatex", 5),
        ("two-columns", "pandoc-typst", 3),
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated");
    for (doc, producer, expected) in EXPECTED {
        let Some(out) = run_blocks(&root.join(format!("{doc}/out/{producer}.pdf"))) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        let md = std::fs::read_to_string(root.join(format!("{doc}/source.md"))).expect("md");
        let title = source_title(&md);
        let headings: Vec<String> = md
            .lines()
            .filter_map(|l| l.strip_prefix("# "))
            .map(str::to_string)
            .collect();
        let ps = pages(&out);
        let furniture: Vec<&String> = ps.iter().flat_map(|p| &p.furniture).collect();
        assert_eq!(
            furniture.len(),
            *expected,
            "{doc}/{producer}: {furniture:?}"
        );
        for f in &furniture {
            assert!(
                is_expected_furniture(f, &title, &headings),
                "{doc}/{producer}: body text removed as furniture: {f:?}"
            );
        }
        // The document title on page 1 is body text, even where Chrome repeats it in
        // its header.
        let first = ps.first().expect("page 1");
        assert!(
            first.blocks.iter().any(|b| unwrap_lines(&b.text)
                .split_whitespace()
                .collect::<String>()
                == title.split_whitespace().collect::<String>()),
            "{doc}/{producer}: title missing from page 1"
        );
        // No page number or running head is left in the reading order (finding 005,
        // finding 7: LaTeX's running head and number at the top of the two columns).
        if *doc == "two-columns" {
            for p in &ps {
                for b in &p.blocks {
                    let t = unwrap_lines(&b.text);
                    assert!(
                        !t.bytes().all(|c| c.is_ascii_digit() || c == b'/'),
                        "{doc}/{producer}: page number left in the text: {t:?}"
                    );
                    assert!(
                        t.chars().any(char::is_lowercase),
                        "{doc}/{producer}: running head left in the text: {t:?}"
                    );
                }
            }
        }
    }
}
