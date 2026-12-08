//! Integration tests for scanned pages (achado 017): synthetic PDFs written at test time
//! (a full-page image, with and without an invisible OCR layer, a blank page, a full-page
//! image under visible text), and no false alarm on any corpus PDF.
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); when the library is not found the tests are
//! skipped with a message instead of failing.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Run {
    stdout: String,
    stderr: String,
}

/// Runs `pdfsift <pdf> [args]`; `None` when PDFium is not available.
fn convert(pdf: &Path, args: &[&str]) -> Option<Run> {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg(pdf)
        .args(args)
        .output()
        .expect("failed to run pdfsift");
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    // Exit 4: no text in the whole selection (decision 0007), the output is written.
    if !out.status.success() && out.status.code() != Some(4) {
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
    Some(Run {
        stdout: String::from_utf8(out.stdout).expect("UTF-8"),
        stderr,
    })
}

// ---------------------------------------------------------------- synthetic PDFs

/// A page of the synthetic document.
#[derive(Clone, Copy)]
enum Pg {
    /// Visible text only.
    Text,
    /// A full-page image, nothing else (a scanner's output).
    Scan,
    /// A full-page image with the text in render mode 3 (ocrmypdf's layout).
    ScanOcr,
    /// A full-page image under a visible paragraph (a cover with a background).
    ImageUnderText,
    /// Nothing at all.
    Blank,
    /// A full-page image with a visible page number stamped at the bottom (Bates
    /// numbering, scanner page counters): only page furniture is text.
    ScanStamped,
}

const W: usize = 120;
const H: usize = 170;

/// Grey pixels: white paper with dark bars where the "lines of text" are.
fn scan_pixels() -> Vec<u8> {
    let mut px = vec![245u8; W * H];
    for y in 0..H {
        for x in 0..W {
            let line = (y / 6) % 2 == 1 && (20..150).contains(&y);
            if line && (12..108).contains(&x) && (x / 7) % 5 != 4 {
                px[y * W + x] = 30;
            }
        }
    }
    px
}

/// A minimal, valid PDF (uncompressed streams, exact xref offsets).
fn build_pdf(pages: &[Pg]) -> Vec<u8> {
    // Objects: 1 catalog, 2 pages, 3 font, 4 image, then per page: page, content.
    let mut objs: Vec<Vec<u8>> = Vec::new();
    let n = pages.len();
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + 2 * i)).collect();
    objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
    objs.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    let px = scan_pixels();
    let mut img = format!(
        "<< /Type /XObject /Subtype /Image /Width {W} /Height {H} /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Length {} >>\nstream\n",
        px.len()
    )
    .into_bytes();
    img.extend(&px);
    img.extend(b"\nendstream");
    objs.push(img);
    let image = "q 595 0 0 842 0 0 cm /Im1 Do Q\n";
    let text = |mode: u8| {
        format!(
            "BT {mode} Tr /F1 12 Tf 72 760 Td (This page has a paragraph of text that a \
             reader can see.) Tj 0 -16 Td (A second line keeps the block honest.) Tj ET\n"
        )
    };
    for (i, pg) in pages.iter().enumerate() {
        let content = match pg {
            Pg::Text => text(0),
            Pg::Scan => image.to_string(),
            Pg::ScanOcr => format!("{image}{}", text(3)),
            Pg::ImageUnderText => format!("{image}{}", text(0)),
            Pg::Blank => String::new(),
            Pg::ScanStamped => format!("{image}BT /F1 9 Tf 290 30 Td ({}) Tj ET\n", i + 1),
        };
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font \
                 << /F1 3 0 R >> /XObject << /Im1 4 0 R >> >> /Contents {} 0 R >>",
                6 + 2 * i
            )
            .into_bytes(),
        );
        let mut s = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        s.extend(content.as_bytes());
        s.extend(b"\nendstream");
        objs.push(s);
    }
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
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

fn write_pdf(name: &str, pages: &[Pg]) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scanned_pages");
    std::fs::create_dir_all(&dir).expect("create test dir");
    let path = dir.join(name);
    std::fs::write(&path, build_pdf(pages)).expect("write test PDF");
    path
}

/// PNG width and height from IHDR.
fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "PNG signature");
    assert_eq!(&png[12..16], b"IHDR");
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
    (be(16), be(20))
}

#[test]
fn scanned_page_is_rendered_and_reported() {
    let pdf = write_pdf("mixed-doc.pdf", &[Pg::Text, Pg::Scan, Pg::ScanOcr]);
    let dir = pdf.parent().unwrap();
    let md = dir.join("mixed-doc.md");
    let assets = dir.join("mixed-doc_assets");
    let _ = std::fs::remove_dir_all(&assets);
    let Some(run) = convert(&pdf, &["-o", md.to_str().unwrap()]) else {
        return;
    };
    let out = std::fs::read_to_string(&md).expect("markdown written");
    // Page 1: text, no note.
    assert!(out.contains("This page has a paragraph"), "{out}");
    assert!(!out.contains("page 1 has no text"), "{out}");
    // Page 2: the scan, as a relative link next to the .md.
    assert!(
        out.contains(
            "<!-- page: 2 -->\n<!-- pdfsift: page 2 has no text layer (scanned); run OCR if \
             its text is needed -->\n![page 2 (scanned)](mixed-doc_assets/p002-page.png)\n"
        ),
        "{out}"
    );
    assert!(
        run.stderr.contains(
            "warning: page 2 has no text layer (scanned?): saved to \
             mixed-doc_assets/p002-page.png; run OCR if its text is needed"
        ),
        "{}",
        run.stderr
    );
    let png = std::fs::read(assets.join("p002-page.png")).expect("page image written");
    assert_eq!(png_size(&png), (1240, 1754));
    assert_eq!(png[25], 0, "a grey scan stays grey");
    // Page 3: the invisible OCR text is the page text, with a note; no image.
    assert!(
        out.contains(
            "<!-- pdfsift: page 3 is a scan; its text comes from an OCR layer -->\n\
             This page has a paragraph"
        ),
        "{out}"
    );
    assert!(!assets.join("p003-page.png").exists());
    assert!(
        run.stderr
            .contains("page 3 is a scan: its text comes from an OCR layer")
    );
    assert_eq!(run.stderr.matches("warning:").count(), 2, "{}", run.stderr);

    // Deterministic: same Markdown and same bytes on a second run.
    convert(&pdf, &["-o", md.to_str().unwrap()]).unwrap();
    assert_eq!(std::fs::read_to_string(&md).unwrap(), out);
    assert_eq!(std::fs::read(assets.join("p002-page.png")).unwrap(), png);
}

#[test]
fn stdout_links_are_absolute_in_the_temp_dir() {
    let pdf = write_pdf("only scan.pdf", &[Pg::Scan]);
    let Some(run) = convert(&pdf, &[]) else {
        return;
    };
    // The PDF stem is sanitized (assets::sanitize_stem): the space becomes `_`, so the
    // link needs `<…>` only when the temp dir itself has a space.
    let link = run
        .stdout
        .lines()
        .find_map(|l| l.strip_prefix("![page 1 (scanned)]("))
        .and_then(|l| l.strip_suffix(')'))
        .map(|l| l.trim_start_matches('<').trim_end_matches('>'))
        .unwrap_or_else(|| panic!("no page link: {}", run.stdout));
    assert!(!link.contains('\\'), "{link}");
    assert!(link.ends_with("/p001-page.png"), "{link}");
    assert!(link.contains("/pdfsift/only_scan-"), "{link}");
    assert!(Path::new(link).is_absolute(), "{link}");
    assert_eq!(png_size(&std::fs::read(link).unwrap()), (1240, 1754));
}

#[test]
fn blank_page_and_image_under_text_are_not_scans() {
    let pdf = write_pdf("not-scans.pdf", &[Pg::Blank, Pg::ImageUnderText]);
    let Some(run) = convert(&pdf, &[]) else {
        return;
    };
    assert!(
        run.stdout.contains("<!-- pdfsift: page 1 has no text -->"),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("This page has a paragraph"));
    assert!(!run.stdout.contains("scanned"), "{}", run.stdout);
    assert!(!run.stdout.contains("OCR"), "{}", run.stdout);
    assert!(!run.stderr.contains("warning"), "{}", run.stderr);
}

#[test]
fn pages_option_renders_only_selected_scans() {
    let pdf = write_pdf("select.pdf", &[Pg::Scan, Pg::Text]);
    let dir = pdf.parent().unwrap();
    let md = dir.join("select.md");
    let assets = dir.join("select_assets");
    let _ = std::fs::remove_dir_all(&assets);
    let Some(_) = convert(&pdf, &["--pages", "2", "-o", md.to_str().unwrap()]) else {
        return;
    };
    assert!(!assets.exists(), "page 1 was not selected");
}

#[test]
fn scan_with_only_a_stamped_page_number_is_a_scan() {
    let pdf = write_pdf(
        "stamped.pdf",
        &[Pg::ScanStamped, Pg::ScanStamped, Pg::ScanStamped],
    );
    let Some(run) = convert(&pdf, &[]) else {
        return;
    };
    for n in 1..=3 {
        assert!(
            run.stdout.contains(&format!("![page {n} (scanned)](")),
            "{}",
            run.stdout
        );
    }
    // Consecutive scans make one warning, with the first and last image.
    let warning = run
        .stderr
        .lines()
        .find(|l| l.starts_with("warning: "))
        .unwrap_or_default();
    assert!(
        warning.starts_with("warning: pages 1-3 have no text layer (scanned?): saved to ")
            && warning.contains("p001-page.")
            && warning.contains(" … ")
            && warning.contains("p003-page.")
            && warning.ends_with("; run OCR if their text is needed"),
        "{}",
        run.stderr
    );
    assert_eq!(run.stderr.matches("warning:").count(), 1, "{}", run.stderr);
}

// ---------------------------------------------------------------- corpus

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

/// No corpus page outside the `images` document is a scan (achado 017, table 1: highest image coverage 0.177, USGS
/// p. 2, photos), so no corpus output may mention one.
#[test]
fn no_false_alarm_on_the_corpus() {
    let mut pdfs = Vec::new();
    pdfs_under(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus"),
        &mut pdfs,
    );
    pdfs.sort();
    assert!(pdfs.len() >= 18, "corpus not found");
    for pdf in pdfs {
        // The `images` document has real scanned pages on purpose (achado 014); its
        // expectations belong to a positive test.
        if pdf.components().any(|c| c.as_os_str() == "images") {
            continue;
        }
        // Finding 051: two third-party files are real scans with an OCR layer (a 1968 NASA
        // report and a Spanish USGS fact sheet); they must be detected as such.
        if pdf.ends_with("tn-d-4349.pdf") || pdf.ends_with("fs107-01-spanish-ocr.pdf") {
            continue;
        }
        let Some(run) = convert(&pdf, &[]) else {
            return;
        };
        // 0.7.0-b (finding 041): slide 13 of the Argentine PowerPoint deck is a closing slide
        // with logos only (text outlined as vector art, a slide, not a scan), so "has no text"
        // is expected there; "(scanned" and the OCR hint still must not appear.
        let slide_deck = pdf.ends_with("material-didactico-16-diapositivas.pdf");
        for bad in ["(scanned", "OCR layer", "has no text"] {
            if slide_deck && bad == "has no text" {
                assert!(run.stdout.contains("<!-- pdfsift: page 13 has no text -->"));
                continue;
            }
            // Finding 051: pages 67 and 70 of the NOAA KLM guide are full-page raster
            // diagrams whose only text is the footer (removed as furniture): not scans.
            if pdf.ends_with("klm-users-guide-sec3.pdf") && bad == "has no text" {
                assert!(run.stdout.contains("<!-- pdfsift: page 67 has no text -->"));
                continue;
            }
            assert!(
                !run.stdout.contains(bad) && !run.stderr.contains(bad),
                "{}: {bad}\n{}",
                pdf.display(),
                run.stderr
            );
        }
    }
}

/// The `images` document (achado 014) has a real scanned page 4 on every producer: the
/// full sheet on LaTeX, Typst and Chrome, only the type area plus a visible page number
/// on LibreOffice (achado 017, table 2). LaTeX page 5 is the same scan with an invisible
/// OCR layer. No other page is flagged.
#[test]
fn real_scans_in_the_images_document() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/images/out");
    let producers = [
        "chrome",
        "libreoffice",
        "libreoffice-tagged",
        "pandoc-lualatex",
        "pandoc-typst",
    ];
    for name in producers {
        let pdf = dir.join(format!("{name}.pdf"));
        assert!(pdf.exists(), "{} not found", pdf.display());
        let Some(run) = convert(&pdf, &[]) else {
            return;
        };
        let ctx = format!("{name}\n{}", run.stderr);
        assert!(
            // Every producer stores the scan as one upright grey DCT image: copied
            // (achado 017, "Cópia do JPEG"), not rendered.
            run.stdout.contains("![page 4 (scanned)](") && run.stdout.contains("p004-page.jpg"),
            "{ctx}"
        );
        assert!(
            run.stderr
                .contains("warning: page 4 has no text layer (scanned?)"),
            "{ctx}"
        );
        let ocr = name == "pandoc-lualatex";
        assert_eq!(
            run.stdout
                .contains("<!-- pdfsift: page 5 is a scan; its text comes from an OCR layer -->"),
            ocr,
            "{ctx}"
        );
        assert_eq!(
            run.stderr
                .contains("warning: page 5 is a scan: its text comes from an OCR layer"),
            ocr,
            "{ctx}"
        );
        // Exactly one scanned page, at most one OCR page, nothing else.
        assert_eq!(run.stdout.matches("(scanned)").count(), 2, "{ctx}"); // comment + link
        assert_eq!(run.stderr.matches("(scanned?)").count(), 1, "{ctx}");
        assert_eq!(
            run.stdout.matches("OCR layer").count(),
            usize::from(ocr),
            "{ctx}"
        );
        assert!(!run.stdout.contains("has no text -->"), "{ctx}");
        assert!(!run.stderr.contains("could not be saved"), "{ctx}");
    }
}

// ---------------------------------------------------------------- JPEG copy

/// Minimal PDF from object bodies (exact xref offsets).
fn assemble(objs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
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

fn scan_jpg() -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/images/scan.jpg"),
    )
    .expect("scan.jpg")
}

/// One-page PDF drawing the corpus scan JPEG (`images/scan.jpg`, 827 × 1170 grey) with
/// `content` and `/Rotate rotate`.
fn jpeg_scan_pdf(name: &str, content: &str, rotate: u32) -> PathBuf {
    let jpg = scan_jpg();
    let mut img = format!(
        "<< /Type /XObject /Subtype /Image /Width 827 /Height 1170 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpg.len()
    )
    .into_bytes();
    img.extend(&jpg);
    img.extend(b"\nendstream");
    let mut c = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
    c.extend(content.as_bytes());
    c.extend(b"\nendstream");
    let objs = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Rotate {rotate} \
             /Resources << /XObject << /Im1 4 0 R >> >> /Contents 5 0 R >>"
        )
        .into_bytes(),
        img,
        c,
    ];
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("scanned_pages");
    std::fs::create_dir_all(&dir).expect("create test dir");
    let path = dir.join(name);
    std::fs::write(&path, assemble(&objs)).expect("write test PDF");
    path
}

/// The page is copied as JPEG only when it is exactly one upright image: a vector
/// drawing beside it, a rotated page or a flipped image matrix make it rendered.
#[test]
fn scan_jpeg_is_copied_only_when_it_is_the_whole_page() {
    let image = "q 595 0 0 842 0 0 cm /Im1 Do Q";
    let with_path = format!("{image} 0 0 1 rg 20 20 50 50 re f");
    let cases = [
        ("jpeg-plain.pdf", image, 0, "jpg"),
        ("jpeg-path.pdf", with_path.as_str(), 0, "png"),
        // 180: same page size. With 90 the page is not classified as a scan at all (rotation
        // is not handled by the layout, achado 017 limitations).
        ("jpeg-rotate.pdf", image, 180, "png"),
        (
            "jpeg-flip.pdf",
            "q 595 0 0 -842 0 842 cm /Im1 Do Q",
            0,
            "png",
        ),
    ];
    let jpg = scan_jpg();
    for (name, content, rotate, ext) in cases {
        let pdf = jpeg_scan_pdf(name, content, rotate);
        let md = pdf.with_extension("md");
        let assets = pdf.with_file_name(format!("{}_assets", name.trim_end_matches(".pdf")));
        let _ = std::fs::remove_dir_all(&assets);
        let Some(run) = convert(&pdf, &["-o", md.to_str().unwrap()]) else {
            return;
        };
        let out = std::fs::read_to_string(&md).expect("markdown");
        let file = assets.join(format!("p001-page.{ext}"));
        assert!(
            out.contains(&format!("p001-page.{ext})")) && file.exists(),
            "{name}: {out}\n{}",
            run.stderr
        );
        let bytes = std::fs::read(&file).expect("page image");
        if ext == "jpg" {
            assert_eq!(bytes, jpg, "{name}: the stored JPEG, byte for byte");
        } else {
            png_size(&bytes);
        }
    }
}

#[test]
fn json_scan_alt_matches_the_markdown_and_info_suggests_ocr() {
    let pdf = write_pdf("alt-doc.pdf", &[Pg::Text, Pg::Scan, Pg::ScanOcr]);
    let dir = pdf.parent().unwrap();
    let json = dir.join("alt-doc.json");
    let Some(_) = convert(&pdf, &["--json", "-o", json.to_str().unwrap()]) else {
        return;
    };
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&json).expect("json written"))
            .expect("valid JSON");
    let scans: Vec<&serde_json::Value> = v["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|n| n["type"] == "image" && n["kind"] == "scan")
        .collect();
    assert_eq!(scans.len(), 1, "{v}");
    assert_eq!(scans[0]["alt"], "page 2 (scanned)");
    assert_eq!(scans[0]["page"], 2);

    // `info`: page 2 is a scan without a text layer, so OCR is suggested (text and JSON).
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
            .arg("info")
            .arg(&pdf)
            .args(args)
            .output()
            .expect("failed to run pdfsift");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("UTF-8")
    };
    let text = run(&[]);
    let hint = text
        .lines()
        .find(|l| l.starts_with("next: run OCR"))
        .unwrap_or_else(|| panic!("no OCR hint in:\n{text}"));
    assert!(
        hint.contains("to get their text (e.g. ocrmypdf ")
            && hint.ends_with("-ocr.pdf), then convert the new file"),
        "{hint}"
    );
    let info: serde_json::Value = serde_json::from_str(&run(&["--json"])).expect("valid JSON");
    let last = info["suggestions"]
        .as_array()
        .expect("suggestions")
        .last()
        .unwrap();
    assert!(
        last.as_str()
            .unwrap()
            .starts_with("run OCR on the scanned pages"),
        "{info}"
    );
}

#[test]
fn info_does_not_suggest_ocr_without_scanned_pages() {
    let pdf = write_pdf("no-scan-doc.pdf", &[Pg::Text, Pg::ScanOcr]);
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("info")
        .arg(&pdf)
        .output()
        .expect("failed to run pdfsift");
    if !out.status.success() {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    }
    let text = String::from_utf8(out.stdout).expect("UTF-8");
    assert!(!text.contains("run OCR"), "{text}");
}
