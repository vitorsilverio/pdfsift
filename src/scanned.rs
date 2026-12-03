//! Scanned pages (achado 017): a page whose content is one or a few raster images
//! covering most of it, with no visible text. The agent reading the Markdown must know
//! at once that the text is missing, and get an image of the page it can look at or OCR.
//!
//! The classification ([`classify`]) is pure, over [`PageFacts`]. Reading the facts
//! ([`page_images`]) and rendering ([`render_page_png`]) are the PDFium side.

use pdfium_render::prelude::*;

use crate::layout::{Char, Page, Rect};

/// Share of the page area covered by images (their union, clipped to the page) from
/// which a page can be a scan. A scanner or `img2pdf` places one image the size of the
/// page (coverage 1.00, synthetic tests); real scans are sometimes cropped or have a
/// margin. Highest coverage on a page that is not a scan, over the 18 corpus PDFs (66
/// pages): 0.177 (USGS p. 2, two photos; achado 017, table 1). 0.85 leaves room on both
/// sides. The same threshold applies to the type area ([`PageFacts::content_coverage`]):
/// LibreOffice places a scanned page inside the margins (achado 014, finding 7), 0.592 of
/// the sheet but 0.972 of the type area; the highest type-area coverage on a page that is
/// not a scan is 0.198 (USGS p. 1; achado 017, table 2).
pub const MIN_COVERAGE: f32 = 0.85;

/// Smallest type area (share of the page) trusted for [`PageFacts::content_coverage`]:
/// a document whose other pages hold one short block would otherwise make any image
/// over that block a "scan". Measured type areas: 0.489 (Typst hard-tables p. 2) to
/// 0.830 (USGS p. 1) of the page (achado 017, table 2).
pub const MIN_CONTENT_AREA: f32 = 0.4;

/// At most this many images are used for the coverage union (the largest ones): a
/// hostile page can hold thousands of image objects, and the union is quadratic.
const MAX_IMAGES: usize = 64;

/// What a page is for the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    /// A normal page (text, or anything that is not page-sized images).
    Text,
    /// Page-sized images and no text at all: the text is only in the pixels.
    Scanned,
    /// Page-sized images and text drawn only in an invisible render mode: an OCR layer
    /// (ocrmypdf, Acrobat, scanner software) under the scan. The text is usable, but it
    /// is machine-recognised.
    ScannedWithOcr,
    /// Page-sized images with visible text on top (a cover or slide background, or a
    /// scan with a stamped page number). Treated as text: what is visible is extracted.
    Mixed,
}

/// The measurements [`classify`] needs about one page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageFacts {
    pub width: f32,
    pub height: f32,
    /// Bounds of the page's image objects, top-origin.
    pub images: Vec<Rect>,
    /// Non-whitespace chars from the content stream drawn visibly.
    pub visible_chars: usize,
    /// Non-whitespace chars from the content stream in an invisible render mode.
    pub invisible_chars: usize,
    /// The document's type area ([`content_area`]), when the other pages have body text.
    pub content: Option<Rect>,
}

impl PageFacts {
    /// Counts the page's chars. Generated chars (PDFium's spaces and line breaks) and
    /// whitespace say nothing about whether text is drawn.
    pub fn new(width: f32, height: f32, images: Vec<Rect>, chars: &[Char]) -> Self {
        let mut f = PageFacts {
            width,
            height,
            images,
            ..Default::default()
        };
        for c in chars
            .iter()
            .filter(|c| !c.generated && !c.ch.is_whitespace() && !c.ch.is_control())
        {
            if c.source.invisible {
                f.invisible_chars += 1;
            } else {
                f.visible_chars += 1;
            }
        }
        f
    }

    /// Share of the page covered by the union of the images (0 when the page has no area).
    pub fn coverage(&self) -> f32 {
        let area = self.width * self.height;
        if !(area.is_finite() && area > 0.0) {
            return 0.0;
        }
        let page = Rect::new(0.0, 0.0, self.width, self.height);
        let mut rects: Vec<Rect> = self.images.iter().filter_map(|r| clip(r, &page)).collect();
        rects.sort_by(|a, b| area_of(b).total_cmp(&area_of(a)));
        rects.truncate(MAX_IMAGES);
        (union_area(&rects) / area).clamp(0.0, 1.0)
    }

    /// Share of the type area ([`PageFacts::content`]) covered by the union of the
    /// images; 0 without a usable type area (none, or under [`MIN_CONTENT_AREA`] of the
    /// page).
    pub fn content_coverage(&self) -> f32 {
        let Some(c) = self.content else { return 0.0 };
        let page = Rect::new(0.0, 0.0, self.width, self.height);
        let Some(c) = clip(&c, &page) else { return 0.0 };
        let area = area_of(&c);
        let page_area = area_of(&page);
        if !(area.is_finite() && area > 0.0 && area >= MIN_CONTENT_AREA * page_area) {
            return 0.0;
        }
        let mut rects: Vec<Rect> = self.images.iter().filter_map(|r| clip(r, &c)).collect();
        rects.sort_by(|a, b| area_of(b).total_cmp(&area_of(a)));
        rects.truncate(MAX_IMAGES);
        (union_area(&rects) / area).clamp(0.0, 1.0)
    }
}

/// The document's type area as seen from every page but `except` (an index into
/// `pages`): the bounding box of their body blocks (furniture excluded). None when no
/// other page has body text.
pub fn content_area(pages: &[Page], except: usize) -> Option<Rect> {
    pages
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != except)
        .flat_map(|(_, p)| p.blocks.iter().map(|b| b.bbox))
        .filter(|r| {
            [r.left, r.top, r.right, r.bottom]
                .iter()
                .all(|v| v.is_finite())
        })
        .reduce(|a, b| a.union(&b))
}

fn area_of(r: &Rect) -> f32 {
    r.width() * r.height()
}

fn clip(r: &Rect, page: &Rect) -> Option<Rect> {
    let vals = [r.left, r.top, r.right, r.bottom];
    if !vals.iter().all(|v| v.is_finite()) {
        return None;
    }
    let c = Rect {
        left: r.left.max(page.left),
        top: r.top.max(page.top),
        right: r.right.min(page.right),
        bottom: r.bottom.min(page.bottom),
    };
    (c.right > c.left && c.bottom > c.top).then_some(c)
}

/// Exact area of a union of rectangles: coordinate compression on x, and for each
/// x-slab the merged y-intervals of the rectangles that span it.
fn union_area(rects: &[Rect]) -> f32 {
    let mut xs: Vec<f32> = rects.iter().flat_map(|r| [r.left, r.right]).collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    let mut total = 0.0;
    for w in xs.windows(2) {
        let (x0, x1) = (w[0], w[1]);
        let mut ys: Vec<(f32, f32)> = rects
            .iter()
            .filter(|r| r.left <= x0 && r.right >= x1)
            .map(|r| (r.top, r.bottom))
            .collect();
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut covered = 0.0;
        let mut cur: Option<(f32, f32)> = None;
        for (t, b) in ys {
            match cur {
                Some((ct, cb)) if t <= cb => cur = Some((ct, cb.max(b))),
                Some((ct, cb)) => {
                    covered += cb - ct;
                    cur = Some((t, b));
                }
                None => cur = Some((t, b)),
            }
        }
        if let Some((ct, cb)) = cur {
            covered += cb - ct;
        }
        total += covered * (x1 - x0);
    }
    total
}

/// The page's kind. Conservative: anything not clearly a scan is [`PageKind::Text`].
/// The images must cover [`MIN_COVERAGE`] of the page or of the document's type area.
pub fn classify(f: &PageFacts) -> PageKind {
    if f.coverage().max(f.content_coverage()) < MIN_COVERAGE {
        return PageKind::Text;
    }
    match (f.visible_chars, f.invisible_chars) {
        (0, 0) => PageKind::Scanned,
        (0, _) => PageKind::ScannedWithOcr,
        _ => PageKind::Mixed,
    }
}

/// Bounds of the page's image objects, top-origin: top-level images, and images inside
/// form XObjects (some scanners wrap the scan in a form), clipped to the form's bounds.
pub fn page_images(page: &PdfPage, fr: &crate::layout::frame::Frame) -> Vec<Rect> {
    let to_rect = |o: &PdfPageObject| -> Option<Rect> {
        let r = o.bounds().ok()?.to_rect();
        Some(fr.rect(
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
        ))
    };
    let mut out = Vec::new();
    for obj in page.objects().iter() {
        match obj.object_type() {
            PdfPageObjectType::Image => out.extend(to_rect(&obj)),
            PdfPageObjectType::XObjectForm => {
                let Some(outer) = to_rect(&obj) else { continue };
                let Some(form) = obj.as_x_object_form_object() else {
                    continue;
                };
                // One level: the scans seen wrap the image directly. Children bounds may
                // be in form space, so they are only trusted inside the form's own box.
                let has_image = form
                    .iter()
                    .any(|c| c.object_type() == PdfPageObjectType::Image);
                if has_image {
                    let inner: Vec<Rect> = form
                        .iter()
                        .filter(|c| c.object_type() == PdfPageObjectType::Image)
                        .filter_map(|c| to_rect(&c))
                        .filter_map(|r| clip(&r, &outer))
                        .collect();
                    out.extend(inner);
                }
            }
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------- rendering

/// Resolution of the rendered page. 150 dpi keeps 10 pt body text about 21 px tall,
/// enough to read and for OCR engines (Tesseract wants ≥ 20 px x-height-ish text for
/// best results at 300 dpi, but 150 is the usual "readable preview" trade-off), at a
/// quarter of the pixels of 300 dpi.
pub const RENDER_DPI: f32 = 150.0;

/// Longest side of the rendered image, in pixels: A4 at 150 dpi is 1240 × 1754; a
/// poster-sized page would otherwise give a huge bitmap from untrusted input.
pub const MAX_RENDER_SIDE: f32 = 2400.0;

/// Pixel size of the rendered page: [`RENDER_DPI`], scaled down to fit
/// [`MAX_RENDER_SIDE`]. None for a degenerate page.
pub fn render_size(width_pt: f32, height_pt: f32) -> Option<(u32, u32)> {
    if !(width_pt.is_finite() && height_pt.is_finite() && width_pt > 0.0 && height_pt > 0.0) {
        return None;
    }
    let mut scale = RENDER_DPI / 72.0;
    let long = width_pt.max(height_pt) * scale;
    if long > MAX_RENDER_SIDE {
        scale *= MAX_RENDER_SIDE / long;
    }
    let w = (width_pt * scale).round().max(1.0) as u32;
    let h = (height_pt * scale).round().max(1.0) as u32;
    Some((w, h))
}

/// Renders the page to a PNG (white background, annotations included). Deterministic
/// for one PDFium build: fixed size, no timestamps in the file.
pub fn render_page_png(page: &PdfPage) -> anyhow::Result<Vec<u8>> {
    let (w, h) = render_size(page.width().value, page.height().value)
        .ok_or_else(|| anyhow::anyhow!("the page has no area"))?;
    let config = PdfRenderConfig::new()
        .set_fixed_size(w as Pixels, h as Pixels)
        .set_format(PdfBitmapFormat::BGRA)
        .set_clear_color(PdfColor::WHITE);
    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| anyhow::anyhow!("the PDF engine cannot draw the page: {e}"))?;
    let (bw, bh) = (
        bitmap.width().max(0) as usize,
        bitmap.height().max(0) as usize,
    );
    let bytes = bitmap.as_raw_bytes();
    let stride = if bh > 0 { bytes.len() / bh } else { 0 };
    if bw == 0 || stride < bw * 4 {
        anyhow::bail!("the PDF engine drew an empty image");
    }
    crate::images::png_from_bgra(&bytes, bw, bh, stride)
        .ok_or_else(|| anyhow::anyhow!("the page image cannot be encoded as PNG"))
}

// ---------------------------------------------------------------- writing

/// Where rendered page images go: [`crate::assets::Assets`] (ADR 0004: `--assets`,
/// `-o`, the temporary directory on stdout).
pub trait AssetSink {
    /// Writes `bytes` as `name` and returns the link to put in the Markdown.
    fn write(&mut self, name: &str, bytes: &[u8]) -> anyhow::Result<String>;
}

/// File name of a page image (ADR 0004 naming, `page` instead of the image number):
/// `ext` is `png` for a rendered page, `jpg` for a copied scan JPEG.
pub fn page_image_name(page: usize, ext: &str) -> String {
    format!("p{page:03}-page.{ext}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CharKind, CharSource, Style};

    #[test]
    fn render_size_is_150_dpi_and_capped() {
        assert_eq!(render_size(595.0, 842.0), Some((1240, 1754)));
        let (w, h) = render_size(2384.0, 3370.0).unwrap(); // A0
        assert_eq!(h, 2400);
        assert!((w as f32 - 2400.0 * 2384.0 / 3370.0).abs() <= 1.0);
        assert_eq!(render_size(0.0, 842.0), None);
        assert_eq!(render_size(f32::NAN, 842.0), None);
        assert_eq!(page_image_name(7, "png"), "p007-page.png");
        assert_eq!(page_image_name(4, "jpg"), "p004-page.jpg");
    }

    const A4: (f32, f32) = (595.0, 842.0);

    fn ch(c: char, invisible: bool) -> Char {
        Char {
            ch: c,
            bbox: Rect::new(10.0, 10.0, 15.0, 20.0),
            ink: None,
            baseline: 20.0,
            size: 10.0,
            font: "Serif".into(),
            style: Style::default(),
            generated: false,
            kind: CharKind::Text,
            source: CharSource {
                invisible,
                ..Default::default()
            },
            direction: Default::default(),
        }
    }

    fn facts(images: Vec<Rect>, chars: &[Char]) -> PageFacts {
        PageFacts::new(A4.0, A4.1, images, chars)
    }

    fn full() -> Rect {
        Rect::new(0.0, 0.0, A4.0, A4.1)
    }

    #[test]
    fn full_page_image_without_text_is_scanned() {
        assert_eq!(classify(&facts(vec![full()], &[])), PageKind::Scanned);
    }

    #[test]
    fn invisible_text_over_the_image_is_an_ocr_layer() {
        let chars = [ch('O', true), ch('C', true), ch('R', true)];
        let f = facts(vec![full()], &chars);
        assert_eq!(f.invisible_chars, 3);
        assert_eq!(classify(&f), PageKind::ScannedWithOcr);
    }

    #[test]
    fn visible_text_over_the_image_is_mixed() {
        let chars = [ch('O', true), ch('x', false)];
        assert_eq!(classify(&facts(vec![full()], &chars)), PageKind::Mixed);
    }

    #[test]
    fn generated_and_whitespace_chars_do_not_count() {
        let mut sp = ch(' ', false);
        sp.generated = true;
        let mut nl = ch('\n', false);
        nl.generated = true;
        let f = facts(vec![full()], &[sp, nl, ch(' ', false)]);
        assert_eq!((f.visible_chars, f.invisible_chars), (0, 0));
        assert_eq!(classify(&f), PageKind::Scanned);
    }

    #[test]
    fn big_photo_on_a_text_page_is_text() {
        // Twice the highest corpus coverage (USGS p. 2, 0.177), still text.
        let photo = Rect::new(0.0, 0.0, A4.0, 0.4 * A4.1);
        assert_eq!(classify(&facts(vec![photo], &[])), PageKind::Text);
        assert_eq!(classify(&facts(vec![], &[])), PageKind::Text);
    }

    #[test]
    fn scanner_margins_still_count() {
        // A scan placed with a 2 % margin on every side: coverage 0.92.
        let r = Rect::new(0.02 * A4.0, 0.02 * A4.1, 0.98 * A4.0, 0.98 * A4.1);
        assert_eq!(classify(&facts(vec![r], &[])), PageKind::Scanned);
    }

    #[test]
    fn strips_are_united_and_overlaps_counted_once() {
        // Scanners sometimes emit the page as horizontal strips; overlapping ones too.
        let strips: Vec<Rect> = (0..4)
            .map(|i| {
                let h = A4.1 / 4.0;
                Rect::new(0.0, i as f32 * h, A4.0, (i as f32 + 1.0) * h + 5.0)
            })
            .collect();
        let f = facts(strips, &[]);
        assert!((f.coverage() - 1.0).abs() < 1e-4, "{}", f.coverage());
        let twice = facts(vec![full(), full()], &[]);
        assert!((twice.coverage() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn images_outside_the_page_and_nan_are_clipped() {
        let off = Rect::new(-1000.0, -1000.0, 2000.0, 2000.0);
        assert!((facts(vec![off], &[]).coverage() - 1.0).abs() < 1e-4);
        let nan = Rect {
            left: f32::NAN,
            top: 0.0,
            right: 10.0,
            bottom: 10.0,
        };
        assert_eq!(facts(vec![nan], &[]).coverage(), 0.0);
        let zero = PageFacts::new(0.0, 0.0, vec![full()], &[]);
        assert_eq!(classify(&zero), PageKind::Text);
    }

    /// LibreOffice's scanned page (achado 014): a 458 × 648 image inside 2.5 cm margins,
    /// and the page number "4" below it, which furniture removes.
    fn libreoffice_scan() -> Rect {
        Rect::new(68.7, 70.9, 526.7, 718.9)
    }

    fn type_area() -> Rect {
        Rect::new(70.9, 70.9, 524.4, 735.0)
    }

    #[test]
    fn scan_inside_the_margins_covers_the_type_area() {
        let mut f = facts(vec![libreoffice_scan()], &[ch('4', false)]);
        assert_eq!(classify(&f), PageKind::Text, "no type area: sheet only");
        f.content = Some(type_area());
        assert!(f.coverage() < 0.6 && f.content_coverage() > 0.95);
        assert_eq!(
            classify(&f),
            PageKind::Mixed,
            "the caller drops furniture-only pages"
        );
        f.visible_chars = 0;
        assert_eq!(classify(&f), PageKind::Scanned);
    }

    #[test]
    fn photo_in_the_type_area_is_text() {
        // Kitchen-sink and USGS photos cover at most 0.198 of the type area.
        let photo = Rect::new(70.9, 70.9, 524.4, 300.0);
        let mut f = facts(vec![photo], &[]);
        f.content = Some(type_area());
        assert_eq!(classify(&f), PageKind::Text);
    }

    #[test]
    fn a_tiny_type_area_is_not_trusted() {
        // Another page with one short line must not make a small image a scan.
        let mut f = facts(vec![Rect::new(70.0, 70.0, 300.0, 120.0)], &[]);
        f.content = Some(Rect::new(70.0, 70.0, 300.0, 120.0));
        assert_eq!(f.content_coverage(), 0.0);
        assert_eq!(classify(&f), PageKind::Text);
    }

    #[test]
    fn content_area_skips_the_page_itself() {
        let block = |r: Rect| crate::layout::Block {
            lines: Vec::new(),
            bbox: r,
            size: 10.0,
            style: Style::default(),
            region: 0,
        };
        let page = |blocks: Vec<crate::layout::Block>| Page {
            number: 1,
            width: A4.0,
            height: A4.1,
            regions: Vec::new(),
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: crate::layout::frame::Frame::upright(A4.0, A4.1),
        };
        let pages = [
            page(vec![
                block(Rect::new(72.0, 72.0, 520.0, 100.0)),
                block(Rect::new(80.0, 600.0, 500.0, 760.0)),
            ]),
            page(vec![block(Rect::new(0.0, 0.0, A4.0, A4.1))]),
            page(Vec::new()),
        ];
        assert_eq!(
            content_area(&pages, 1),
            Some(Rect::new(72.0, 72.0, 520.0, 760.0))
        );
        assert_eq!(content_area(&pages[2..], 0), None);
    }

    #[test]
    fn half_covered_by_two_images_is_text() {
        let a = Rect::new(0.0, 0.0, A4.0 / 2.0, A4.1 / 2.0);
        let b = Rect::new(A4.0 / 2.0, A4.1 / 2.0, A4.0, A4.1);
        let f = facts(vec![a, b], &[]);
        assert!((f.coverage() - 0.5).abs() < 1e-4);
        assert_eq!(classify(&f), PageKind::Text);
    }
}
