//! Integration tests for tables in the Markdown output (achado 013): every pipe table of
//! the generated corpus' `source.md` must come out as the same GFM table, cell by cell,
//! for every producer; the merged-cell grid table must come out as a layout block (the
//! grid is uncertain); prose must never become a table. Plus the tables of the
//! third-party papers.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Runs `pdfsift <pdf>`; `None` when PDFium is not available.
fn convert(pdf: &Path) -> Option<String> {
    convert_with(pdf, &[])
}

/// Runs `pdfsift <pdf> <args>`; `None` when PDFium is not available.
fn convert_with(pdf: &Path, args: &[&str]) -> Option<String> {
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

type Table = Vec<Vec<String>>;

/// Cells of a pipe-table row, unescaped (`\|` → `|`, other backslash escapes dropped).
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|');
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut esc = false;
    for c in inner.chars() {
        match c {
            _ if esc => {
                cur.push(c);
                esc = false;
            }
            '\\' => esc = true,
            '|' => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

fn is_delimiter(line: &str) -> bool {
    line.contains('-') && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// Pipe tables (header row first, delimiter row dropped), outside fenced blocks.
fn pipe_tables(md: &str) -> Vec<Table> {
    let mut out = Vec::new();
    let mut cur: Table = Vec::new();
    let mut fence = false;
    for l in md.lines() {
        if l.starts_with("```") {
            fence = !fence;
        }
        if !fence && l.starts_with('|') {
            if !is_delimiter(l) {
                cur.push(cells(l));
            }
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Contents of the fenced blocks.
fn fenced(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for l in md.lines() {
        if l.starts_with("```") {
            match cur.take() {
                Some(b) => out.push(b),
                None => cur = Some(String::new()),
            }
        } else if let Some(b) = cur.as_mut() {
            b.push_str(l);
            b.push('\n');
        }
    }
    out
}

fn source_tables(pdf: &Path) -> Vec<Table> {
    let doc = pdf.parent().and_then(Path::parent).expect("corpus layout");
    let src = std::fs::read_to_string(doc.join("source.md")).expect("source.md");
    // Grid tables (`+---+` borders, the merged-cell table) are not pipe tables: drop
    // their lines, up to the blank line that ends them.
    let mut grid = false;
    let pipe: Vec<&str> = src
        .lines()
        .filter(|l| {
            grid = l.starts_with('+') || grid && !l.trim().is_empty();
            !grid
        })
        .collect();
    pipe_tables(&pipe.join("\n"))
}

/// A table cut by a page break comes out as one pipe table per page, the header repeated
/// on the continuation (each row follows its own page marker: NOAA KLM guide p. 12-13):
/// a table with the same header as the one before is that table's next part.
fn joined_parts(tables: Vec<Table>) -> Vec<Table> {
    let mut out: Vec<Table> = Vec::new();
    for t in tables {
        match out.last_mut() {
            Some(prev) if prev[0] == t[0] => prev.extend(t.into_iter().skip(1)),
            _ => out.push(t),
        }
    }
    out
}

/// Every pipe table of the source, exactly, in every producer. Chrome splits
/// hard-tables' "Células com várias linhas" across pages 2 and 3 (header repeated); the
/// two parts are emitted one per page and joined back here.
#[test]
fn source_pipe_tables_come_out_cell_by_cell() {
    let mut failures = Vec::new();
    for doc in ["kitchen-sink", "hard-tables"] {
        for pdf in corpus(&format!("generated/{doc}/out")) {
            let Some(md) = convert(&pdf) else { return };
            let got = joined_parts(pipe_tables(&md));
            for want in source_tables(&pdf) {
                if !got.contains(&want) {
                    failures.push(format!("{}: table {:?} not found", pdf.display(), want[0]));
                }
            }
            // The merged-cell table is one more pipe table where tags give its grid.
            let expected =
                source_tables(&pdf).len() + usize::from(doc == "hard-tables" && tagged(&pdf));
            if got.len() != expected {
                failures.push(format!(
                    "{}: {} pipe tables, expected {expected}",
                    pdf.display(),
                    got.len()
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Producers that tag tables with `/ColSpan` and `/RowSpan` (achado 006, finding 8).
fn tagged(pdf: &Path) -> bool {
    let stem = pdf.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    matches!(stem, "chrome" | "libreoffice-tagged" | "pandoc-typst")
}

/// hard-tables' merged-cell table (`colspan`, `rowspan`), flattened per ADR 0006.
const MERGED: [[&str; 5]; 6] = [
    [
        "Indicador",
        "1º semestre / 2023",
        "1º semestre / 2024",
        "2º semestre / 2023",
        "2º semestre / 2024",
    ],
    [
        "Receita líquida",
        "1.240,5",
        "1.318,2",
        "1.402,9",
        "1.511,0",
    ],
    ["Despesa total", "980,1", "1.002,7", "1.115,3", "1.090,4"],
    [
        "Investimento",
        "sem investimento",
        "sem investimento",
        "87,6",
        "120,0",
    ],
    ["Margem", "21,0", "23,9", "20,5", "27,8"],
    ["Margem", "18,4", "19,2", "17,9", "22,1"],
];

/// hard-tables' merged-cell table: with tags (Chrome, Typst, LibreOffice tagged) it is a
/// flattened pipe table, the merged values repeated and the two header levels joined
/// (ADR 0006, achado 029); without tags the grid is uncertain and it must come out as a
/// layout block with its numbers, never as a wrong grid (decision 0009). LaTeX breaks it
/// across pages 1 and 2.
#[test]
fn merged_cells_become_a_layout_block() {
    for pdf in corpus("generated/hard-tables/out") {
        let Some(md) = convert(&pdf) else { return };
        if tagged(&pdf) {
            let want: Table = MERGED
                .iter()
                .map(|r| r.iter().map(|c| c.to_string()).collect())
                .collect();
            assert!(
                pipe_tables(&md).contains(&want),
                "{}: merged table not flattened:
{md}",
                pdf.display()
            );
            assert!(!fenced(&md).concat().contains("Indicador"));
            // The JSON mirror has the same cells.
            let Some(json) = convert_with(&pdf, &["--json"]) else {
                return;
            };
            let squash: String = json.split_whitespace().collect::<Vec<_>>().join(" ");
            for want in [
                r#""Indicador", "1º semestre / 2023", "1º semestre / 2024", "2º semestre / 2023""#,
                r#"[ "Investimento", "sem investimento", "sem investimento", "87,6", "120,0" ]"#,
                r#"[ "Margem", "18,4", "19,2", "17,9", "22,1" ]"#,
            ] {
                assert!(
                    squash.contains(want),
                    "{}: {want} not in JSON",
                    pdf.display()
                );
            }
            continue;
        }
        let blocks = fenced(&md);
        let all = blocks.concat();
        for v in ["1.240,5", "sem investimento", "22,1"] {
            assert!(
                all.contains(v),
                "{}: {v} not in a layout block",
                pdf.display()
            );
        }
        assert!(
            !pipe_tables(&md).iter().any(|t| t[0][0] == "Indicador"),
            "{}",
            pdf.display()
        );
        // The vertically merged label is on the first row it spans, with values (Chrome
        // centred it between the rows, LaTeX cut the table after it: achado 026).
        assert!(
            all.lines()
                .any(|l| l.starts_with("Margem") && l.contains("21,0")),
            "{}: `Margem` is not on the 21,0 row",
            pdf.display()
        );
    }
}

/// A table cut by a page break is analysed whole (achado 027): LaTeX's merged-cell table
/// (pages 1 → 2, header repeated) is one layout block whose `18,4` row follows
/// `Margem 21,0`, with the header once. A grid is emitted one table per page, each row
/// after its own page marker and the header repeated: Chrome's multi-line table (pages
/// 2 → 3) has row 1 on page 2 and rows 2-4 after the page-3 marker. With `--pages` on the
/// second page alone, its part comes out alone, with its own header.
#[test]
fn tables_cut_by_a_page_break_are_joined() {
    for pdf in corpus("generated/hard-tables/out") {
        let Some(md) = convert(&pdf) else { return };
        let etapa = md.matches("| Etapa |").count();
        assert!(
            etapa == 1 || etapa == 2,
            "{}: {etapa} headers",
            pdf.display()
        );
        if tagged(&pdf) {
            // The merged-cell table is a grid there (merged_cells_become_a_layout_block).
            continue;
        }
        // Since 1.3 a layout block cut by a page break is one piece per page: when the
        // break falls between `Margem 21,0` and `18,4`, the next piece opens with `18,4`.
        let blocks = fenced(&md);
        let at = blocks.iter().position(|b| b.contains("Indicador"));
        let block = at.map(|i| blocks[i].clone()).unwrap_or_default();
        let next = at
            .and_then(|i| blocks.get(i + 1))
            .cloned()
            .unwrap_or_default();
        let lines: Vec<&str> = block.lines().collect();
        let margem = lines.iter().position(|l| l.starts_with("Margem"));
        let follows = margem.is_some_and(|i| match lines.get(i + 1) {
            Some(l) => l.contains("18,4"),
            None => next.lines().next().is_some_and(|l| l.contains("18,4")),
        });
        assert!(
            follows,
            "{}: `18,4` does not follow `Margem 21,0`:
{block}",
            pdf.display()
        );
        assert_eq!(
            md.matches("Indicador").count(),
            1,
            "{}: header repeated",
            pdf.display()
        );
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/hard-tables/out");
    let chrome = dir.join("chrome.pdf");
    let Some(md) = convert(&chrome) else { return };
    let (p2, p3) = md.split_once("<!-- page: 3 -->").expect("page 3 marker");
    assert!(p2.contains("| 1 | Levantamento") && !p2.contains("| 4 | Publicação. |"));
    // The continuation opens page 3 with the repeated header, and its rows are there.
    assert!(
        p3.trim_start()
            .starts_with("| Etapa | Descrição | Responsável | Prazo |"),
        "{p3}"
    );
    assert!(p3.contains("| 2 | Digitalização") && p3.contains("| 4 | Publicação. |"));
    let Some(only3) = convert_with(&chrome, &["--pages", "3"]) else {
        return;
    };
    let t = pipe_tables(&only3);
    assert!(
        t.iter()
            .any(|t| t[0][0] == "Etapa" && t[1][0] == "2" && t.len() == 4),
        "{only3}"
    );
    let latex = dir.join("pandoc-lualatex.pdf");
    let Some(only2) = convert_with(&latex, &["--pages", "2"]) else {
        return;
    };
    // Only page 2's piece: the `18,4` row (the header and `Margem 21,0` are on page 1).
    assert!(
        only2.contains("18,4") && !only2.contains("Indicador"),
        "{only2}"
    );
    assert!(!only2.contains("21,0"));
    // JSON: one table item per page, each row on its own page.
    let Some(json) = convert_with(&chrome, &["--json"]) else {
        return;
    };
    assert_eq!(json.matches("\"Etapa\"").count(), 2, "{json}");
}

/// A monospace cell stays in its table as inline code (achado 022: `cargo test` used to
/// come out as a code block after the table, leaving the cell empty).
#[test]
fn monospace_cells_stay_in_the_table() {
    for pdf in corpus("generated/rich-text/out") {
        let Some(md) = convert(&pdf) else { return };
        let row = md.lines().find(|l| l.contains("Código")).unwrap_or("");
        assert!(row.contains("cargo test"), "{}: {row}", pdf.display());
        assert!(
            !md.contains(
                "```
cargo test
```"
            ),
            "{}: code block left",
            pdf.display()
        );
        // Grids render it as inline code (LaTeX's table is a layout block).
        if !pdf.ends_with("pandoc-lualatex.pdf") {
            assert!(row.contains("| `cargo test` |"), "{}: {row}", pdf.display());
        }
    }
}

/// No table and no layout block in prose: two-columns has none, and the justified
/// paragraphs around hard-tables' borderless table stay whole paragraphs.
#[test]
fn prose_never_becomes_a_table() {
    for pdf in corpus("generated/two-columns/out") {
        let Some(md) = convert(&pdf) else { return };
        assert!(pipe_tables(&md).is_empty(), "{}", pdf.display());
        assert!(fenced(&md).is_empty(), "{}", pdf.display());
    }
    for pdf in corpus("generated/hard-tables/out") {
        let Some(md) = convert(&pdf) else { return };
        let paragraphs: Vec<&str> = md.split("\n\n").collect();
        for start in [
            "Responsabilidades extraordinariamente",
            "O texto continua depois",
        ] {
            assert!(
                paragraphs
                    .iter()
                    .any(|p| p.lines().any(|l| l.starts_with(start) && l.len() > 200)),
                "{}: paragraph {start:?} not whole",
                pdf.display()
            );
        }
    }
}

/// Third-party papers: the Word tables of arXiv 2509.09931 and both tables of the
/// ICASSP paper are grids. Table 1 of the ICASSP paper (`table*`, group labels centred
/// over three columns each, `\cmidrule` under them) gets its header joined with ` / `
/// (decision 0009, achado 030); the reference list next to it is not a table (achado
/// 013).
#[test]
fn third_party_tables() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/third-party/arxiv");
    let Some(word) = convert(&dir.join("2509.09931v1.pdf")) else {
        return;
    };
    let t = pipe_tables(&word);
    assert_eq!(t.len(), 2, "{t:?}");
    assert_eq!(t[0][0][4], "Metro Station");
    assert_eq!(t[0][2][0], "Device");
    assert_eq!(t[1][0].len(), 11);

    let Some(icassp) = convert(&dir.join("2509.23299v2.pdf")) else {
        return;
    };
    let t = pipe_tables(&icassp);
    assert_eq!(t.len(), 2, "{t:?}");
    let t1 = &t[0];
    assert_eq!(t1.len(), 12);
    assert_eq!(
        t1[0],
        [
            "System",
            "Type",
            "With Reverb / SIG ↑",
            "With Reverb / BAK ↑",
            "With Reverb / OVRL ↑",
            "Without Reverb / SIG ↑",
            "Without Reverb / BAK ↑",
            "Without Reverb / OVRL ↑",
            "Real Recording / SIG ↑",
            "Real Recording / BAK ↑",
            "Real Recording / OVRL ↑",
        ]
    );
    assert_eq!(
        t1[1],
        [
            "Noisy", "—", "1.760", "1.497", "1.392", "3.392", "2.618", "2.483", "3.053", "2.509",
            "2.255"
        ]
    );
    assert_eq!(t1[11][0], "MeanFlowSE FM(100)");
    assert_eq!(t1[11][10], "**3.337**");
    let t2 = &t[1];
    assert_eq!(t2[0][0], "System");
    assert_eq!(t2.len(), 12);
    // The best value of each column is bold (`NimbusRomNo9L-Medi`, achado 022).
    assert_eq!(t2[8], ["MeanFlowSE", "G", "8.5", "**0.013**", "40.7"]);
    assert!(fenced(&icassp).is_empty(), "{:?}", fenced(&icassp));
}

/// Chrome breaks its table rules at every column boundary (achado 030): in `images`,
/// the `Resultado` column holds only icons, so variant C alone rejects its boundary
/// (one row with text on both sides) and the table used to be a layout block; the rules
/// confirm it. The other producers draw no partitioned rules and keep their output.
#[test]
fn partitioned_rules_confirm_a_column() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/images/out");
    let Some(md) = convert(&dir.join("chrome.pdf")) else {
        return;
    };
    let t = pipe_tables(&md);
    assert!(
        t.iter()
            .any(|t| t[0] == ["Produtor", "Gera tags", "Resultado"]
                && t[1] == ["LaTeX", "não", ""]
                && t.len() == 5),
        "{t:?}"
    );
}

/// The joined header of a two-level table is the same in `--json` (decision 0006).
#[test]
fn json_header_is_joined() {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus/third-party/arxiv/2509.23299v2.pdf");
    let Some(json) = convert_with(&pdf, &["--json", "--pages", "4"]) else {
        return;
    };
    assert!(json.contains("\"With Reverb / SIG ↑\""), "{json}");
    assert_eq!(json.matches("\"With Reverb\"").count(), 0, "{json}");
}

/// The `esperado` tables of tables-ii's `source.md` (achado 033), in order.
fn expected_tables_ii() -> Vec<Table> {
    let src = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/tables-ii/source.md"),
    )
    .expect("source.md");
    src.split("<!-- esperado:")
        .skip(1)
        .filter_map(|b| b.split("-->").next())
        .filter_map(|b| pipe_tables(b).into_iter().next())
        .collect()
}

/// With tags, tables-ii's merged cells (body rowspans and colspans, two-level headers)
/// come out as the flattened tables of the source (ADR 0006, achado 029), exactly. The
/// tables each producer still misses are listed in achado 029: Typst T9 (a wrapped
/// header, layout) and LibreOffice tagged T6 and T7 (the two-column band, achado 033).
#[test]
fn tagged_tables_ii_come_out_flattened() {
    let want = expected_tables_ii();
    assert_eq!(want.len(), 9);
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/tables-ii/out");
    for (producer, tables) in [
        ("chrome", &[1, 2, 3, 4, 5, 6, 7, 8, 9][..]),
        ("pandoc-typst", &[1, 2, 3, 4, 5, 6, 7, 8][..]),
        ("libreoffice-tagged", &[1, 2, 3, 4, 5, 8, 9][..]),
    ] {
        let Some(md) = convert(&dir.join(format!("{producer}.pdf"))) else {
            return;
        };
        let got = pipe_tables(&md);
        for &t in tables {
            assert!(
                got.contains(&want[t - 1]),
                "{producer}: T{t} not flattened as expected: {:?}\n{md}",
                want[t - 1][0]
            );
        }
    }
}
