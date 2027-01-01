//! Figures rendered as one picture (achado 020) on every corpus PDF: how many figures
//! each document has, that their labels leave the text, that nothing else becomes a
//! figure, and that the rendering is deterministic. Needs PDFium (skipped otherwise).

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(pdf: &Path, args: &[&str]) -> Option<(String, String)> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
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
    Some((String::from_utf8(out.stdout).expect("UTF-8"), stderr))
}

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("figures")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("create test dir");
    d
}

/// Converts with `-o` into a fresh dir: Markdown, dir, stderr.
fn to_file(pdf: &Path, name: &str) -> Option<(String, PathBuf, String)> {
    let dir = scratch(name);
    let md = dir.join("out.md");
    let (_, err) = run(pdf, &["-o", md.to_str().unwrap(), "--image-stats", "-q"])?;
    Some((std::fs::read_to_string(&md).expect("markdown"), dir, err))
}

fn stat(err: &str, key: &str) -> usize {
    err.split_whitespace()
        .find_map(|t| t.strip_prefix(&format!("{key}=")))
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("no {key}= in {err}"))
}

/// Figures expected per corpus PDF (path relative to `tests/corpus`). Every PDF of the
/// generated corpus is listed: a new one must be added here on purpose.
const EXPECTED: &[(&str, usize)] = &[
    // The bar chart of the `images` document, in all five producers (achado 014).
    ("generated/images/out/chrome.pdf", 1),
    ("generated/images/out/libreoffice.pdf", 1),
    ("generated/images/out/libreoffice-tagged.pdf", 1),
    ("generated/images/out/pandoc-lualatex.pdf", 1),
    ("generated/images/out/pandoc-typst.pdf", 1),
    ("generated/kitchen-sink/out/chrome.pdf", 0),
    ("generated/kitchen-sink/out/libreoffice.pdf", 0),
    ("generated/kitchen-sink/out/pandoc-lualatex.pdf", 0),
    ("generated/kitchen-sink/out/pandoc-typst.pdf", 0),
    ("generated/two-columns/out/chrome.pdf", 0),
    ("generated/two-columns/out/libreoffice.pdf", 0),
    ("generated/two-columns/out/libreoffice-tagged.pdf", 0),
    ("generated/two-columns/out/pandoc-lualatex.pdf", 0),
    ("generated/two-columns/out/pandoc-typst.pdf", 0),
    ("generated/hard-tables/out/chrome.pdf", 0),
    ("generated/hard-tables/out/libreoffice.pdf", 0),
    ("generated/hard-tables/out/libreoffice-tagged.pdf", 0),
    ("generated/hard-tables/out/pandoc-lualatex.pdf", 0),
    ("generated/hard-tables/out/pandoc-typst.pdf", 0),
    ("generated/rich-text/out/chrome.pdf", 0),
    ("generated/rich-text/out/libreoffice.pdf", 0),
    ("generated/rich-text/out/libreoffice-tagged.pdf", 0),
    ("generated/rich-text/out/pandoc-lualatex.pdf", 0),
    ("generated/rich-text/out/pandoc-typst.pdf", 0),
    ("generated/tables-ii/out/chrome.pdf", 0),
    ("generated/tables-ii/out/libreoffice.pdf", 0),
    ("generated/tables-ii/out/libreoffice-tagged.pdf", 0),
    ("generated/tables-ii/out/pandoc-lualatex.pdf", 0),
    ("generated/tables-ii/out/pandoc-typst.pdf", 0),
    ("generated/edge-rows/out/wide.pdf", 0),
    ("generated/edge-rows/out/narrow.pdf", 0),
    ("generated/edge-rows/out/heads.pdf", 0),
    ("generated/edge-rows/out/close.pdf", 0),
    ("generated/right-intrusion/out/pandoc-lualatex.pdf", 0),
    ("generated/rotation/out/handmade.pdf", 0),
    // A display fraction and a ruled table, no figure (achado 039).
    ("generated/loose-layout/out/chrome.pdf", 0),
    ("generated/tables-paged/out/chrome.pdf", 0),
    // Filled cells, empty ones among them (achado 059).
    ("generated/blank-columns/out/handmade.pdf", 0),
    // ACM: one raster figure, stays an image object.
    ("third-party/arxiv/2502.12447v3.pdf", 0),
    // Word Fig. 2 (vector form); Fig. 1 is a JPEG.
    ("third-party/arxiv/2509.09931v1.pdf", 1),
    // ICASSP Fig. 1 (vector form, figure*).
    ("third-party/arxiv/2509.23299v2.pdf", 1),
    // USGS map (form with 4 images and a legend); the logo (paths, no text) and the
    // two photos (one image each) are not rendered.
    ("third-party/usgs/fs20243057.pdf", 1),
];

#[test]
fn every_corpus_pdf_has_the_expected_figures() {
    let listed: Vec<&str> = EXPECTED.iter().map(|e| e.0).collect();
    for entry in std::fs::read_dir(corpus_dir().join("generated")).expect("corpus") {
        let out = entry.expect("dir entry").path().join("out");
        let Ok(files) = std::fs::read_dir(&out) else {
            continue;
        };
        for f in files {
            let p = f.expect("file").path();
            if p.extension().is_some_and(|e| e == "pdf") {
                let rel = p
                    .strip_prefix(corpus_dir())
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                assert!(listed.contains(&rel.as_str()), "{rel} not in EXPECTED");
            }
        }
    }
    for &(rel, n) in EXPECTED {
        let pdf = corpus_dir().join(rel);
        let name = rel.replace(['/', '.'], "_");
        let Some((md, dir, err)) = to_file(&pdf, &name) else {
            return;
        };
        assert_eq!(stat(&err, "figures"), n, "{rel}: {err}");
        // A rendered figure takes its labels out of the text.
        assert!(!md.contains("<!-- figure text:"), "{rel}");
        for line in err.lines().filter(|l| l.starts_with("figure: ")) {
            assert!(line.contains(" labels="), "{rel}: {line}");
        }
        if n > 0 {
            assert!(dir.join("out_assets").is_dir(), "{rel}");
        }
    }
}

#[test]
fn chart_labels_leave_the_text_in_every_producer() {
    for producer in [
        "chrome",
        "libreoffice",
        "libreoffice-tagged",
        "pandoc-lualatex",
        "pandoc-typst",
    ] {
        let pdf = corpus_dir().join(format!("generated/images/out/{producer}.pdf"));
        let Some((md, dir, err)) = to_file(&pdf, &format!("chart-{producer}")) else {
            return;
        };
        assert_eq!(stat(&err, "figures"), 1, "{producer}");
        assert_eq!(stat(&err, "labels"), 13, "{producer}: {err}");
        for label in ["Páginas por segundo", "Valores fictícios", "LibreOffice\n"] {
            assert!(!md.contains(label), "{producer}: {label}\n{md}");
        }
        // The picture comes right after the paragraph that introduces it, before the next.
        let lines: Vec<&str> = md.lines().filter(|l| !l.is_empty()).collect();
        let intro = lines
            .iter()
            .position(|l| l.starts_with("Gráficos de barras feitos"))
            .expect("intro paragraph");
        let pic = intro + 1;
        assert!(lines[pic].starts_with("!["), "{producer}: {}", lines[pic]);
        assert!(
            lines[pic + 1].starts_with("Os números do gráfico"),
            "{producer}: {}",
            lines[pic + 1]
        );
        // `![caption](path "description")`: the path is up to the first space.
        let png = lines[pic]
            .rsplit_once("](")
            .and_then(|(_, d)| d.strip_suffix(')'))
            .and_then(|d| d.split(' ').next())
            .expect("link");
        assert!(dir.join(png).is_file(), "{producer}: {png}");

        // --no-images: no picture, the labels kept in one comment.
        let Some((plain, _)) = run(&pdf, &["--no-images", "-q"]) else {
            return;
        };
        let comments: Vec<&str> = plain
            .lines()
            .filter(|l| l.starts_with("<!-- figure text:"))
            .collect();
        assert_eq!(comments.len(), 1, "{producer}\n{plain}");
        assert!(comments[0].contains("Valores fictícios"), "{producer}");
    }
}

#[test]
fn figure_rendering_is_deterministic() {
    let pdf = corpus_dir().join("third-party/usgs/fs20243057.pdf");
    let Some((a, dir_a, _)) = to_file(&pdf, "det-a") else {
        return;
    };
    let Some((b, dir_b, _)) = to_file(&pdf, "det-b") else {
        return;
    };
    assert_eq!(a, b);
    let read = |d: &Path| std::fs::read(d.join("out_assets/p001-01.png")).expect("map png");
    assert_eq!(read(&dir_a), read(&dir_b));
    // The map's four image objects are merged into it.
    assert!(!a.contains("p001-02"), "{a}");
}
