//! Captions as alt text (achado 018) on the corpus: every captioned image of the
//! `kitchen-sink` and `images` documents and of the third-party PDFs gets its caption
//! as alt, the `/Alt` as title only when it describes more, and the caption is not
//! repeated as a paragraph. Needs PDFium (skipped with a message otherwise).

use std::path::Path;
use std::process::Command;

fn run(rel: &str, args: &[&str]) -> Option<String> {
    let pdf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel);
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(&pdf)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if !out.status.success() {
        if stderr.contains("PDFium library not found") {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return None;
        }
        panic!("pdfsift failed on {rel} ({}): {stderr}", out.status);
    }
    Some(String::from_utf8(out.stdout).expect("UTF-8"))
}

const PHOTO: &str = "Pôr do sol sintético sobre colinas, gerado por script";
const SEAL: &str = "Selo circular com centro vazado e anel semitransparente";
const PHOTO_ALT: &str = "Paisagem com céu azul";
const SEAL_ALT: &str = "Disco avermelhado";
const CHART: &str = "Gráfico de barras de exemplo";
/// The vector chart of the `images` document, rendered as one picture (achado 020).
const BARS: &str = "Desempenho fictício de quatro produtores de PDF";
const BARS_ALT: &str = "Gráfico de barras: LaTeX 42";

/// Per PDF, the captioned images in reading order: the caption (start of the alt) and
/// the start of the title (the tag `/Alt` when it adds a description).
type Case = (
    &'static str,
    &'static [(&'static str, Option<&'static str>)],
);

const CASES: &[Case] = &[
    ("generated/kitchen-sink/out/chrome.pdf", &[(CHART, None)]),
    (
        "generated/kitchen-sink/out/libreoffice.pdf",
        &[(CHART, None)],
    ),
    (
        "generated/kitchen-sink/out/pandoc-lualatex.pdf",
        &[("Figura 1: Gráfico de barras de exemplo", None)],
    ),
    (
        "generated/kitchen-sink/out/pandoc-typst.pdf",
        &[("Figura 1: Gráfico de barras de exemplo", None)],
    ),
    (
        "generated/images/out/chrome.pdf",
        &[
            (PHOTO, Some(PHOTO_ALT)),
            (SEAL, Some(SEAL_ALT)),
            (BARS, Some(BARS_ALT)),
        ],
    ),
    (
        "generated/images/out/libreoffice.pdf",
        &[(PHOTO, None), (SEAL, None), (BARS, None)],
    ),
    (
        "generated/images/out/libreoffice-tagged.pdf",
        &[(PHOTO, None), (SEAL, None), (BARS, None)],
    ),
    (
        "generated/images/out/pandoc-lualatex.pdf",
        &[
            ("Figura 1: Pôr do sol", None),
            ("Figura 2: Selo", None),
            ("Figura 3: Desempenho", None),
        ],
    ),
    (
        "generated/images/out/pandoc-typst.pdf",
        &[
            ("Figura 1: Pôr do sol", Some(PHOTO_ALT)),
            ("Figura 2: Selo", Some(SEAL_ALT)),
            ("Figura 3: Desempenho", Some(BARS_ALT)),
        ],
    ),
    (
        "third-party/arxiv/2502.12447v3.pdf",
        &[("Figure 1: Comparing cognitive processes", None)],
    ),
    (
        "third-party/arxiv/2509.09931v1.pdf",
        &[
            ("Fig. 1. Averaged mel-spectrograms", None),
            ("Fig. 2. Proposed GRU-CNN model", None),
        ],
    ),
    (
        "third-party/arxiv/2509.23299v2.pdf",
        &[("Fig. 1: Overview of the proposed MeanFlowSE", None)],
    ),
    (
        "third-party/usgs/fs20243057.pdf",
        &[
            ("Figure 1. The 2024 federally funded", None),
            ("Figure 2. U.S. Geological Survey", None),
            ("Figure 3. Groundwater hydrograph", None),
        ],
    ),
];

/// `(alt, title)` of each image line with a non-empty alt.
fn captioned(md: &str) -> Vec<(String, Option<String>)> {
    md.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("![")?;
            let (alt, dest) = rest.rsplit_once("](")?;
            let title = dest
                .split_once(" \"")
                .map(|(_, t)| t.trim_end_matches(")").trim_end_matches('"').to_string());
            // Icons kept by the decorative filter (achado 019) carry one-word alts
            // (`sim`, `não`, `confirmado`) and no caption.
            let captioned = alt.split_whitespace().count() > 2;
            (captioned && !alt.starts_with("page ")).then(|| (alt.to_string(), title))
        })
        .collect()
}

#[test]
fn captions_become_alt_text_once() {
    for &(rel, want) in CASES {
        let Some(md) = run(rel, &["--no-page-markers"]) else {
            return;
        };
        let got = captioned(&md);
        assert_eq!(got.len(), want.len(), "{rel}: {got:#?}");
        for ((alt, title), (cap, desc)) in got.iter().zip(want) {
            assert!(alt.starts_with(cap), "{rel}: alt {alt:?}, want {cap:?}");
            match desc {
                Some(d) => assert!(
                    title.as_deref().is_some_and(|t| t.starts_with(d)),
                    "{rel}: title {title:?}, want {d:?}"
                ),
                None => assert_eq!(title, &None, "{rel}"),
            }
            // The caption is not repeated as a paragraph (nor its label alone, USGS).
            let label: String = cap.split(' ').take(2).collect::<Vec<_>>().join(" ");
            for l in md.lines().filter(|l| !l.starts_with("![")) {
                assert!(
                    !l.starts_with(cap) && l.trim() != label,
                    "{rel}: caption repeated: {l}"
                );
            }
        }
    }
}

#[test]
fn no_images_keeps_the_caption_once() {
    let Some(md) = run("generated/images/out/pandoc-typst.pdf", &["--no-images"]) else {
        return;
    };
    assert!(
        md.contains(&format!("\\[image: Figura 1: {PHOTO} — {PHOTO_ALT}")),
        "{md}"
    );
    assert_eq!(md.matches(PHOTO).count(), 1, "{md}");
}
