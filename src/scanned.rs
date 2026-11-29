//! Scanned pages (achado 017): a page whose content is one or a few raster images
//! covering most of it, with no visible text. The agent reading the Markdown must know
//! at once that the text is missing, and get an image of the page it can look at or OCR.
//!
//! The classification ([`classify`]) is pure, over [`PageFacts`]. Reading the facts
//! ([`page_images`]) and rendering ([`render_page_png`]) are the PDFium side.

use pdfium_render::prelude::*;

use crate::layout::{Char, Rect};

/// Share of the page area covered by images (their union, clipped to the page) from
/// which a page can be a scan. A scanner or `img2pdf` places one image the size of the
/// page (coverage 1.00, synthetic tests); real scans are sometimes cropped or have a
/// margin. Highest coverage on a page that is not a scan, over the 18 corpus PDFs (66
/// pages): 0.177 (USGS p. 2, two photos; achado 017, table 1). 0.85 leaves room on both
/// sides.
pub const MIN_COVERAGE: f32 = 0.85;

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
pub fn classify(f: &PageFacts) -> PageKind {
    if f.coverage() < MIN_COVERAGE {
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
pub fn page_images(page: &PdfPage) -> Vec<Rect> {
    let page_h = page.height().value;
    let to_rect = |o: &PdfPageObject| -> Option<Rect> {
        let r = o.bounds().ok()?.to_rect();
        Some(Rect::new(
            r.left().value,
            page_h - r.top().value,
            r.right().value,
            page_h - r.bottom().value,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CharKind, CharSource, Style};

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

    #[test]
    fn half_covered_by_two_images_is_text() {
        let a = Rect::new(0.0, 0.0, A4.0 / 2.0, A4.1 / 2.0);
        let b = Rect::new(A4.0 / 2.0, A4.1 / 2.0, A4.0, A4.1);
        let f = facts(vec![a, b], &[]);
        assert!((f.coverage() - 0.5).abs() < 1e-4);
        assert_eq!(classify(&f), PageKind::Text);
    }
}
