//! Image export (achado 016, ADR 0004) on the corpus and on a synthetic PDF: files,
//! links, formats, deduplication, `--no-images`, and that the text is unchanged.
//! Needs PDFium (skipped with a message otherwise).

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

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/corpus")
        .join(rel)
}

fn scratch(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("images")
        .join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("create test dir");
    d
}

/// Converts with `-o` into a fresh dir; returns the Markdown, its dir and the stderr.
fn to_file(pdf: &Path, name: &str, extra: &[&str]) -> Option<(String, PathBuf, String)> {
    let dir = scratch(name);
    let md = dir.join("out.md");
    let mut args = vec!["-o", md.to_str().unwrap(), "--image-stats"];
    args.extend_from_slice(extra);
    let (_, err) = run(pdf, &args)?;
    Some((std::fs::read_to_string(&md).expect("markdown"), dir, err))
}

/// `![alt](dest)` lines.
fn image_lines(md: &str) -> Vec<(String, String)> {
    md.lines()
        .filter_map(|l| {
            let rest = l.strip_prefix("![")?;
            let (alt, dest) = rest.split_once("](")?;
            let dest = dest.strip_suffix(')')?;
            // `![caption](dest "description")` (achado 018).
            let dest = dest.split_once(" \"").map_or(dest, |(d, _)| d);
            Some((alt.to_string(), dest.to_string()))
        })
        .collect()
}

/// The Markdown without the metadata line, image lines (also `--no-images` alt text),
/// the labels of a figure without a picture (achado 020) and blank lines.
fn text_only(md: &str) -> Vec<&str> {
    md.lines()
        .skip(1)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with("![")
                && !l.starts_with(r"\[image: ")
                && !l.starts_with("<!-- figure text: ")
        })
        .collect()
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
    (be(16), be(20))
}

/// Per corpus PDF: number of images, extension and native size of the first one.
const EXPECTED: &[(&str, usize, &str, (u32, u32))] = &[
    (
        "generated/kitchen-sink/out/chrome.pdf",
        1,
        "png",
        (480, 280),
    ),
    (
        "generated/kitchen-sink/out/libreoffice.pdf",
        1,
        "png",
        (480, 280),
    ),
    (
        "generated/kitchen-sink/out/pandoc-lualatex.pdf",
        1,
        "png",
        (480, 280),
    ),
    (
        "generated/kitchen-sink/out/pandoc-typst.pdf",
        1,
        "png",
        (480, 280),
    ),
    ("third-party/arxiv/2502.12447v3.pdf", 1, "png", (817, 606)),
    // Fig. 1 (JPEG) and Fig. 2, a vector form rendered as one picture (achado 020).
    ("third-party/arxiv/2509.09931v1.pdf", 2, "jpg", (652, 219)),
    // The map (a form with 4 images and a legend) is one rendered picture, then the two
    // photos (achado 020).
    ("third-party/usgs/fs20243057.pdf", 3, "png", (907, 525)),
    ("third-party/arxiv/2509.23299v2.pdf", 1, "png", (740, 383)),
    ("generated/two-columns/out/chrome.pdf", 0, "", (0, 0)),
];

#[test]
fn corpus_images_are_written_and_the_text_is_unchanged() {
    for &(rel, count, ext, size) in EXPECTED {
        let pdf = corpus(rel);
        let name = rel.replace(['/', '.'], "_");
        let Some((md, dir, err)) = to_file(&pdf, &name, &[]) else {
            return;
        };
        let imgs = image_lines(&md);
        assert_eq!(imgs.len(), count, "{rel}: {err}\n{md}");
        let header = md.lines().next().unwrap_or_default();
        if count == 0 {
            assert!(!header.contains("images="), "{rel}: {header}");
            assert!(!dir.join("out_assets").exists(), "{rel}: no empty dir");
            continue;
        }
        assert!(
            header.ends_with(" images=out_assets/ -->"),
            "{rel}: {header}"
        );
        let (_, first) = &imgs[0];
        assert!(first.starts_with("out_assets/p0"), "{rel}: {first}");
        assert!(first.ends_with(&format!("-01.{ext}")), "{rel}: {first}");
        let bytes = std::fs::read(dir.join(first)).expect("image file");
        match ext {
            "png" => assert_eq!(png_size(&bytes), size, "{rel}"),
            _ => assert_eq!(&bytes[..3], &[0xFF, 0xD8, 0xFF], "{rel}: JPEG copied"),
        }
        // Same text as without images: images are only inserted.
        let Some((plain, _)) = run(&pdf, &["--no-images"]) else {
            return;
        };
        assert_eq!(text_only(&plain), text_only(&md), "{rel}");
        assert!(!plain.contains("images="), "{rel}");
    }
}

/// The `images` corpus document (achados 014 and 019): the ornament drawn 5 times on 3
/// pages is dropped everywhere; the photo, the PNG with alpha, the inline icon and the
/// 4 table icons (✓/✗ are content) are kept. Same with `--pages`: repetition is judged
/// over the whole document.
#[test]
fn decorative_images_are_dropped_and_content_icons_kept() {
    for producer in [
        "pandoc-lualatex",
        "pandoc-typst",
        "libreoffice",
        "libreoffice-tagged",
        "chrome",
    ] {
        let rel = format!("generated/images/out/{producer}.pdf");
        let pdf = corpus(&rel);
        let Some((md, dir, err)) = to_file(&pdf, &format!("decorative-{producer}"), &[]) else {
            return;
        };
        // 7 images and the vector chart rendered as one picture (achado 020).
        assert!(err.contains("found=12 placed=8 "), "{rel}: {err}");
        assert!(
            err.contains("decorative=5 (artifact=0 tiny=0 rule=0 repeated=5)"),
            "{rel}: {err}"
        );
        // Without the scanned page image (achado 017; a copied JPEG since 0.2.0-i).
        let imgs: Vec<_> = image_lines(&md)
            .into_iter()
            .filter(|(_, d)| !d.contains("-page."))
            .collect();
        assert_eq!(imgs.len(), 8, "{rel}\n{md}");
        // No written file is the 360 × 24 ornament.
        for (_, dest) in &imgs {
            let bytes = std::fs::read(dir.join(dest)).expect("image file");
            if dest.ends_with(".png") {
                assert_ne!(png_size(&bytes), (360, 24), "{rel}: {dest}");
            }
        }
        let icons = imgs
            .iter()
            .filter(|(_, d)| d.ends_with(".png"))
            .filter(|(_, d)| png_size(&std::fs::read(dir.join(d)).unwrap()) == (32, 32))
            .count();
        assert_eq!(
            icons, 5,
            "{rel}: inline icon + 4 table icons
{md}"
        );
        if producer == "chrome" || producer == "pandoc-typst" {
            let alts: Vec<&str> = imgs.iter().map(|(a, _)| a.as_str()).collect();
            assert!(
                alts.contains(&"não") && alts.contains(&"sim"),
                "{rel}: {alts:?}"
            );
        }
        // Page 2 alone still drops the ornament drawn there.
        let Some((md2, _, err2)) = to_file(
            &pdf,
            &format!("decorative-{producer}-p2"),
            &["--pages", "2"],
        ) else {
            return;
        };
        assert!(err2.contains("repeated="), "{err2}");
        assert!(
            !err2.contains("repeated=0"),
            "{rel} --pages 2: {err2}
{md2}"
        );
    }
}

#[test]
fn alt_text_comes_from_the_caption_and_is_said_once_per_figure() {
    let Some((md, ..)) = to_file(&corpus("generated/kitchen-sink/out/chrome.pdf"), "alt", &[])
    else {
        return;
    };
    assert_eq!(image_lines(&md)[0].0, "Gráfico de barras de exemplo");
    // USGS: the map is one form with 4 images and a text legend, rendered as one
    // picture (achado 020); its caption (beside it, achado 018) is the alt, given once,
    // and the legend is not repeated.
    let Some((md, ..)) = to_file(&corpus("third-party/usgs/fs20243057.pdf"), "usgs", &[]) else {
        return;
    };
    let map: Vec<&str> = md
        .lines()
        .filter(|l| l.starts_with("![") && l.contains("out_assets/p001-"))
        .collect();
    assert_eq!(map.len(), 1, "{md}");
    assert!(map[0].starts_with("![Figure 1. The 2024"), "{}", map[0]);
    assert!(!md.contains("EXPLANATION"), "{md}");
    // --no-images keeps the alt text only (the caption, not repeated as a paragraph).
    let Some((plain, _)) = run(&corpus("third-party/usgs/fs20243057.pdf"), &["--no-images"]) else {
        return;
    };
    assert!(plain.contains("\\[image: Figure 1. The 2024"), "{plain}");
    assert!(!plain.contains("\nFigure 1.\n"), "{plain}");
    assert!(!plain.contains("]("));
}

#[test]
fn stdout_uses_absolute_links_and_is_deterministic() {
    let pdf = corpus("third-party/arxiv/2509.09931v1.pdf");
    let Some((a, _)) = run(&pdf, &[]) else {
        return;
    };
    let Some((b, _)) = run(&pdf, &[]) else {
        return;
    };
    assert_eq!(a, b);
    let (_, dest) = image_lines(&a).into_iter().next().expect("one image");
    let dest = dest.trim_start_matches('<').trim_end_matches('>');
    assert!(Path::new(dest).is_absolute(), "{dest}");
    assert!(!dest.contains('\\'), "{dest}");
    assert!(dest.contains("/pdfsift/2509.09931v1-"), "{dest}");
    assert!(dest.ends_with("/p002-01.jpg"), "{dest}");
    // The JPEG is the stream as stored (achado 015: 27 073 bytes).
    assert_eq!(std::fs::metadata(dest).unwrap().len(), 27_073);
}

#[test]
fn assets_option_with_spaces_and_parentheses() {
    let dir = scratch("opt");
    let assets = dir.join("my figs (v2)");
    let md = dir.join("doc").join("out.md");
    std::fs::create_dir_all(md.parent().unwrap()).unwrap();
    let pdf = corpus("generated/kitchen-sink/out/pandoc-typst.pdf");
    if run(
        &pdf,
        &[
            "-o",
            md.to_str().unwrap(),
            "--assets",
            assets.to_str().unwrap(),
        ],
    )
    .is_none()
    {
        return;
    }
    let out = std::fs::read_to_string(&md).unwrap();
    let (_, dest) = image_lines(&out).pop().expect("one image");
    // Outside the Markdown's dir: absolute, wrapped in <…>.
    assert!(
        dest.starts_with('<') && dest.ends_with("/my figs (v2)/p002-01.png>"),
        "{dest}"
    );
    assert!(assets.join("p002-01.png").exists());
}

// ---------------------------------------------------------------- synthetic PDF

/// Two pages. Page 1 draws image A twice and an 8×8 image; page 2 draws A again and B.
/// A is written once (p001-01.png) and referenced three times; names count the files
/// written on a page, so B is p002-01.png.
fn build_pdf() -> Vec<u8> {
    let gradient = |w: usize, h: usize, k: usize| -> Vec<u8> {
        (0..w * h * 3).map(|i| ((i * k) % 251) as u8).collect()
    };
    let image = |w: usize, h: usize, data: Vec<u8>| {
        let mut o = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 /Length {} >>\nstream\n",
            data.len()
        )
        .into_bytes();
        o.extend(data);
        o.extend(b"\nendstream");
        o
    };
    let mut objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [7 0 R 9 0 R] /Count 2 >>".to_vec(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        image(40, 30, gradient(40, 30, 7)),
        image(50, 20, gradient(50, 20, 13)),
        image(8, 8, gradient(8, 8, 3)),
    ];
    let res = "/Resources << /Font << /F1 3 0 R >> /XObject << /A 4 0 R /B 5 0 R /T 6 0 R >> >>";
    let pages = [
        "BT /F1 12 Tf 72 760 Td (Before the images.) Tj ET\n\
         q 200 0 0 150 72 550 cm /A Do Q\n\
         q 200 0 0 150 300 550 cm /A Do Q\n\
         q 8 0 0 8 72 520 cm /T Do Q\n\
         BT /F1 12 Tf 72 400 Td (After the images.) Tj ET\n",
        "BT /F1 12 Tf 72 760 Td (Second page.) Tj ET\n\
         q 200 0 0 150 72 550 cm /A Do Q\n\
         q 250 0 0 100 72 400 cm /B Do Q\n",
    ];
    for (i, content) in pages.iter().enumerate() {
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] {res} /Contents {} 0 R >>",
                8 + 2 * i
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend(content.as_bytes());
        s.extend(b"\nendstream");
        objs.push(s);
    }
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

#[test]
fn repeated_images_are_written_once_and_tiny_ones_skipped() {
    let dir = scratch("dedupe");
    let pdf = dir.join("repeat.pdf");
    std::fs::write(&pdf, build_pdf()).unwrap();
    let Some((md, dir, err)) = to_file(&pdf, "dedupe-out", &[]) else {
        return;
    };
    let dests: Vec<String> = image_lines(&md).into_iter().map(|(_, d)| d).collect();
    assert_eq!(
        dests,
        [
            "out_assets/p001-01.png",
            "out_assets/p001-01.png",
            "out_assets/p001-01.png",
            "out_assets/p002-01.png",
        ],
        "{md}"
    );
    assert!(
        err.contains("found=5 placed=4 written=2 reused=2 decorative=1 (artifact=0 tiny=1"),
        "{err}"
    );
    let mut files: Vec<String> = std::fs::read_dir(dir.join("out_assets"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(files, ["p001-01.png", "p002-01.png"]);
    assert_eq!(
        png_size(&std::fs::read(dir.join("out_assets/p002-01.png")).unwrap()),
        (50, 20)
    );
    // Reading order: between the two lines of page 1.
    let body: Vec<&str> = md.lines().filter(|l| !l.is_empty()).collect();
    let before = body
        .iter()
        .position(|l| *l == "Before the images.")
        .unwrap();
    let after = body.iter().position(|l| *l == "After the images.").unwrap();
    assert_eq!(after - before, 3, "{md}");
}

/// Colour type and alpha histogram (alpha 0, 1–254, 255) of a PNG.
fn png_alpha(png_bytes: &[u8]) -> (png::ColorType, [usize; 3]) {
    let mut r = png::Decoder::new(std::io::Cursor::new(png_bytes))
        .read_info()
        .expect("PNG");
    let mut buf = vec![0; r.output_buffer_size().expect("size")];
    let info = r.next_frame(&mut buf).expect("frame");
    buf.truncate(info.buffer_size());
    let step = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::GrayscaleAlpha => 2,
        c => return (c, [0, 0, 0]),
    };
    let mut h = [0; 3];
    for p in buf.chunks_exact(step) {
        h[match p[step - 1] {
            0 => 0,
            255 => 2,
            _ => 1,
        }] += 1;
    }
    (info.color_type, h)
}

/// `/SMask` is applied (achado 016, "Máscara e alfa"): `selo.png` (red disk, transparent
/// hole, translucent ring) comes back with the source's exact alpha in all 5 producers,
/// including LibreOffice's DCT + SMask (written as PNG, not copied); the ACM figure gets
/// its mask; images without a mask stay opaque (the USGS photos' rounded clip paths are
/// not a mask).
#[test]
fn soft_masks_become_png_alpha() {
    // selo.png: 160 × 160, 8960 transparent, 3424 translucent, 13216 opaque pixels.
    let selo = [8960, 3424, 13216];
    for name in [
        "chrome",
        "libreoffice",
        "libreoffice-tagged",
        "pandoc-lualatex",
        "pandoc-typst",
    ] {
        let rel = format!("generated/images/out/{name}.pdf");
        let Some((md, dir, err)) = to_file(&corpus(&rel), &format!("alpha-{name}"), &[]) else {
            return;
        };
        let imgs = image_lines(&md);
        let selo_link = imgs
            .iter()
            .find(|(_, d)| d.contains("p002-01"))
            .unwrap_or_else(|| panic!("{rel}: no p002-01\n{md}\n{err}"));
        assert!(selo_link.1.ends_with(".png"), "{rel}: {selo_link:?}");
        let bytes = std::fs::read(dir.join(&selo_link.1)).expect("selo");
        assert_eq!(png_size(&bytes), (160, 160), "{rel}");
        assert_eq!(png_alpha(&bytes), (png::ColorType::Rgba, selo), "{rel}");
        // The photo (DCT, no mask) is still copied.
        assert!(
            imgs.iter()
                .any(|(_, d)| d.contains("p001-") && d.ends_with(".jpg")),
            "{rel}: {imgs:?}"
        );
    }
    let Some((md, dir, _)) = to_file(
        &corpus("third-party/arxiv/2502.12447v3.pdf"),
        "alpha-acm",
        &[],
    ) else {
        return;
    };
    let (_, dest) = &image_lines(&md)[0];
    let (color, h) = png_alpha(&std::fs::read(dir.join(dest)).expect("ACM figure"));
    assert_eq!(color, png::ColorType::Rgba);
    assert_eq!(h, [326_504, 29_099, 139_499], "ACM SMask: 66 % transparent");
    let Some((md, dir, _)) = to_file(
        &corpus("third-party/usgs/fs20243057.pdf"),
        "alpha-usgs",
        &[],
    ) else {
        return;
    };
    for (_, dest) in image_lines(&md) {
        let (color, _) = png_alpha(&std::fs::read(dir.join(&dest)).expect("USGS image"));
        assert!(
            matches!(color, png::ColorType::Rgb | png::ColorType::Grayscale),
            "{dest}: {color:?}"
        );
    }
}
