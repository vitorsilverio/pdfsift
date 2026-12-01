//! Integration test: column detection and reading order on the real third-party PDFs
//! (`tests/corpus/third-party/`, ground truth in the `expected` fields of
//! `tests/corpus/MANIFEST.toml`; achados 010 and 012).
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the test is
//! skipped with a message instead of failing. Pages that are still wrong are listed in
//! [`KNOWN_FAILURES`] and only reported.

use std::path::Path;
use std::process::Command;

struct Region {
    columns: usize,
    blocks: Vec<String>,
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

/// Pages → body regions (furniture left out) → block texts, lines unwrapped.
fn pages(out: &str) -> Vec<Vec<Region>> {
    let mut pages: Vec<Vec<Region>> = Vec::new();
    let mut furniture = false;
    let mut lines = out.lines();
    while let Some(l) = lines.next() {
        if l.starts_with("== page") {
            pages.push(Vec::new());
            furniture = false;
        } else if l.starts_with("-- furniture") {
            furniture = true;
        } else if let Some(rest) = l.strip_prefix("-- region") {
            let columns = rest
                .split("column ")
                .nth(1)
                .and_then(|c| c.split(|c: char| c == '/' || c.is_whitespace()).nth(1))
                .and_then(|n| n.parse().ok())
                .expect("column count");
            pages.last_mut().expect("page").push(Region {
                columns,
                blocks: Vec::new(),
            });
        } else if l.starts_with('[') && !furniture {
            let text = lines.next().unwrap_or_default().trim().replace(" ⏎ ", " ");
            let page = pages.last_mut().expect("page");
            page.last_mut().expect("region").blocks.push(text);
        }
    }
    pages
}

struct Expect {
    path: &'static str,
    /// Most columns side by side on each page.
    max_columns: &'static [usize],
    /// Block prefixes that must appear in this order on page 1.
    page1_order: &'static [&'static str],
}

const EXPECT: &[Expect] = &[
    Expect {
        path: "arxiv/2509.23299v2.pdf",
        max_columns: &[2, 2, 2, 2, 2],
        page1_order: &[
            "MEANFLOWSE",
            "Yike Zhu",
            "Longshuai Xiao",
            "ABSTRACT",
            "Index Terms",
            "1. INTRODUCTION",
            "† Equal contribution.",
            "or distortions",
            "Motivated by these insights",
        ],
    },
    Expect {
        path: "arxiv/2502.12447v3.pdf",
        max_columns: &[2, 2, 2, 2, 2, 2],
        page1_order: &[
            "Protecting Human Cognition",
            "Anjali Singh",
            "Abstract",
            "1 Introduction",
            "Tools For Thought",
            "However, we also draw",
            "2 Emerging Cognitive Challenges",
            "Knowledge Acquisition",
        ],
    },
    Expect {
        path: "arxiv/2509.09931v1.pdf",
        max_columns: &[2, 2, 1],
        page1_order: &[
            "SNTL-NTU DCASE25",
            "Technical Report",
            "Ee-Leng Tan",
            "1 Smart Nation",
            "ABSTRACT",
            "Index Terms",
            "1. INTRODUCTION",
            "• Maximum memory",
            "• Maximum number",
            "The proposed model",
            "2. PROPOSED SYSTEM",
            "2.1. Preprocessing",
            "2.2. Data Augmentation",
        ],
    },
    Expect {
        path: "usgs/fs20243057.pdf",
        max_columns: &[3, 3],
        page1_order: &[
            "Observing Systems Division",
            "U.S. Geological Survey National Groundwater",
            "The U.S. Geological Survey’s National Water",
            "What is the U.S. Geological Survey",
            "The Climate Response Network is Designed",
            "• What are the current",
            "The CRN provides",
            "Building on Decades",
            "The Climate Response Network in 2024",
            "• Federally-funded sites",
            "• Supplemental sites",
        ],
    },
];

/// (file, check, why): still wrong, reported but not failed.
const KNOWN_FAILURES: &[(&str, &str, &str)] = &[(
    "arxiv/2502.12447v3.pdf",
    "authors",
    "the 2 x 2 author grid sits under the gutter and is read by column \
     (Singh, Guan, Taneja, Ghosh), not by row (achado 010, finding 8)",
)];

/// Position of each prefix in `blocks`, each searched after the previous one.
fn in_order(blocks: &[String], prefixes: &[&str]) -> Result<(), String> {
    let mut from = 0;
    for p in prefixes {
        match blocks[from..].iter().position(|b| b.starts_with(p)) {
            Some(i) => from += i + 1,
            None => {
                let anywhere = blocks.iter().position(|b| b.starts_with(p));
                return Err(format!(
                    "{p:?} not found after block {from} (at {anywhere:?})"
                ));
            }
        }
    }
    Ok(())
}

fn known(path: &str, check: &str) -> bool {
    KNOWN_FAILURES
        .iter()
        .any(|(p, c, why)| *p == path && *c == check && !why.is_empty())
}

#[test]
fn third_party_columns_and_reading_order() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/third-party");
    for e in EXPECT {
        let Some(out) = run_blocks(&root.join(e.path)) else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        let pages = pages(&out);
        let got: Vec<usize> = pages
            .iter()
            .map(|p| p.iter().map(|r| r.columns).max().unwrap_or(1))
            .collect();
        assert_eq!(got, e.max_columns, "{}: columns per page", e.path);

        let page1: Vec<String> = pages[0].iter().flat_map(|r| r.blocks.clone()).collect();
        if let Err(msg) = in_order(&page1, e.page1_order) {
            panic!("{}: page 1 reading order: {msg}\n{page1:#?}", e.path);
        }
    }

    // The arXiv table* (achado 010, finding 1): Table 1 is read full width, before
    // the two columns, and none of its cells is inside a column.
    let out = run_blocks(&root.join("arxiv/2509.23299v2.pdf")).expect("PDFium");
    let p4 = &pages(&out)[3];
    for cell in ["OVRL", "Without Reverb", "SELM [7]"] {
        let r = p4
            .iter()
            .find(|r| r.blocks.iter().any(|b| b.contains(cell)))
            .unwrap_or_else(|| panic!("p. 4: no block with {cell:?}"));
        assert_eq!(
            r.columns, 1,
            "p. 4: {cell:?} must be in a full-width region"
        );
    }

    // The Word diagram (achado 010, finding 2): column 2 of p. 2 comes after all of
    // column 1, diagram labels and captions included.
    let out = run_blocks(&root.join("arxiv/2509.09931v1.pdf")).expect("PDFium");
    let p2: Vec<String> = pages(&out)[1]
        .iter()
        .flat_map(|r| r.blocks.clone())
        .collect();
    in_order(
        &p2,
        &[
            "Fig. 1.",
            "Class Output",
            "Fig. 2.",
            "2.3. Proposed GRU-CNN",
        ],
    )
    .unwrap_or_else(|m| panic!("2509.09931 p. 2: {m}"));

    // USGS p. 1 (achado 010, finding 4): column 3 is one region, read whole.
    let out = run_blocks(&root.join("usgs/fs20243057.pdf")).expect("PDFium");
    let p1 = &pages(&out)[0];
    let col3: Vec<usize> = p1
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            r.blocks.iter().any(|b| {
                b.starts_with("The Climate Response Network in 2024")
                    || b.starts_with("• Supplemental sites")
            })
        })
        .map(|(i, _)| i)
        .collect();
    assert_eq!(col3.len(), 1, "USGS p. 1: column 3 in one region");

    // Known failures: reported, and flagged when they start passing.
    let out = run_blocks(&root.join("arxiv/2502.12447v3.pdf")).expect("PDFium");
    let p1: Vec<String> = pages(&out)[0]
        .iter()
        .flat_map(|r| r.blocks.clone())
        .collect();
    let authors = in_order(
        &p1,
        &[
            "Anjali Singh",
            "Karan Taneja",
            "Zhitong Guan",
            "Avijit Ghosh",
        ],
    );
    assert!(known("arxiv/2502.12447v3.pdf", "authors"));
    match authors {
        Ok(()) => {
            eprintln!("NOTE: 2502.12447 author grid now passes: remove it from KNOWN_FAILURES")
        }
        Err(m) => eprintln!("KNOWN FAILURE: 2502.12447 authors: {m}"),
    }
}

/// A `table*` without rules whose right-hand cells start 0.76 em inside the gutter
/// (generated `right-intrusion`, LuaLaTeX only; achado 032): the table and its caption
/// are read in a full-width band before the two columns of p. 2, and the columns below
/// it are still found.
#[test]
fn right_intrusion_table_gets_a_full_width_band() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/generated/right-intrusion/out/pandoc-lualatex.pdf");
    let Some(out) = run_blocks(&pdf) else {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    };
    let p2 = &pages(&out)[1];
    for cell in [
        "Tabela 1:",
        "Método",
        "Precisão",
        "Medida F",
        "0,712",
        "0,915",
    ] {
        let r = p2
            .iter()
            .find(|r| r.blocks.iter().any(|b| b.contains(cell)))
            .unwrap_or_else(|| panic!("p. 2: no block with {cell:?}"));
        assert_eq!(r.columns, 1, "p. 2: {cell:?} must be full width");
    }
    assert_eq!(p2[0].columns, 1, "p. 2 starts with the table band");
    assert!(
        p2.iter().filter(|r| r.columns == 2).count() == 2,
        "p. 2: two columns below the table"
    );
}
