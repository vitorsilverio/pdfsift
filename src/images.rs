//! Image objects of a page, as files (achado 016, ADR 0004). The PDFium side: walk the
//! page objects (form XObjects included), decide JPEG copy or PNG decode, read the alt
//! text from the structure tree. Placement in the reading order is pure
//! ([`crate::markdown::place_images`]).
//!
//! - **JPEG copy**: one `DCTDecode` filter, DeviceGray/DeviceRGB (or ICC with 1 or 3
//!   components), the raw stream starts with the JPEG SOI marker and PDFium's rendering
//!   is fully opaque (no SMask, no stencil mask). CMYK JPEGs are often stored inverted
//!   (Adobe APP14) and a `/Decode` array can invert anything, so those are decoded.
//! - **PNG**: everything else, from `FPDFImageObj_GetRenderedBitmap` (applies the
//!   colour space, the SMask and image masks), falling back to the raw bitmap.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat};
use pdfium_render::prelude::*;

use crate::layout::Rect;
use crate::layout::extract::FIGURE_MAX_PAGE_SHARE;
use crate::tags::{Elem, MarkValue, ObjMarks, RawPage};

/// Images with fewer pixels than this on either side are not content: spacer and rule
/// images, 1×1 tracking pixels, tiny bullets. A first, conservative cut (a measured
/// decorative filter is another microtask).
pub const MIN_PIXELS: u32 = 16;
/// Images drawn smaller than this share of the page area are skipped (bullets, small
/// icons). Conservative on purpose: 0.25 % of a Letter page is ~33 × 33 pt. Smallest
/// content image of the corpus: the USGS logo 154 × 46 px drawn 73.9 × 21.8 pt
/// (0.33 %), kept.
pub const MIN_PAGE_SHARE: f32 = 0.0025;
/// Safety caps against hostile files: images per document, decoded pixels per image
/// (a 200 MP image would need 800 MB as RGBA), bytes of one raw JPEG stream.
pub const MAX_IMAGES: usize = 2000;
pub const MAX_PIXELS: u64 = 50_000_000;
pub const MAX_JPEG_BYTES: usize = 64 << 20;
/// Form XObjects nested deeper than this are not entered.
const MAX_FORM_DEPTH: usize = 16;
/// A child of a form whose bounds fall outside the form's own bounds by more than this
/// (points) is reported in form-local coordinates (achado 010 saw it for Type3 glyphs);
/// the form's bounds are used for placement then.
const FORM_RECT_TOL: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Jpeg,
    Png,
}

impl Format {
    pub fn ext(self) -> &'static str {
        match self {
            Format::Jpeg => "jpg",
            Format::Png => "png",
        }
    }
}

/// One image of a page, ready to be written.
pub struct PageImage {
    /// Bounds on the page, top-origin.
    pub rect: Rect,
    /// Top-level index of the figure form XObject the image is drawn in (a form smaller
    /// than half the page, as in achado 012), and that form's bounds. The USGS map is
    /// one form with 4 images (mainland, Alaska, Hawaii, Puerto Rico): they are placed
    /// together, at the form's position.
    pub figure: Option<(usize, Rect)>,
    /// `/Alt` (or `/ActualText`) of the structure element that owns the image's MCID.
    pub alt: Option<String>,
    pub format: Format,
    pub bytes: Vec<u8>,
}

/// Counts for the report and the tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub found: usize,
    pub skipped_small: usize,
    pub failed: usize,
    pub capped: usize,
}

/// The images of one page, in content-stream order. `budget` is decremented per image
/// returned (the document-wide [`MAX_IMAGES`]).
pub fn page_images(
    doc: &PdfDocument,
    page: &PdfPage,
    raw: Option<&RawPage>,
    budget: &mut usize,
    stats: &mut Stats,
    warnings: &mut Vec<String>,
    page_number: usize,
) -> Vec<PageImage> {
    let page_w = page.width().value;
    let page_h = page.height().value;
    let page_area = page_w * page_h;
    // Read lazily: most pages have no image.
    let mut tagged: Option<(Vec<ObjMarks>, Vec<Elem>)> = None;
    let mut out = Vec::new();
    let mut visit = |obj: &PdfPageObject, path: &[usize], rect: Rect, form: Option<Rect>| {
        let Some(img) = obj.as_image_object() else {
            return;
        };
        stats.found += 1;
        let (w, h) = match (img.width(), img.height()) {
            (Ok(w), Ok(h)) => (u32::try_from(w).unwrap_or(0), u32::try_from(h).unwrap_or(0)),
            _ => (0, 0),
        };
        let area = rect.width() * rect.height();
        if w < MIN_PIXELS
            || h < MIN_PIXELS
            || !(area.is_finite() && area >= MIN_PAGE_SHARE * page_area)
        {
            stats.skipped_small += 1;
            return;
        }
        if u64::from(w) * u64::from(h) > MAX_PIXELS || *budget == 0 {
            stats.capped += 1;
            warnings.push(format!(
                "page {page_number}: image of {w}x{h} px skipped (over the size or count limit)"
            ));
            return;
        }
        let Some((format, bytes)) = encode(doc, img) else {
            stats.failed += 1;
            warnings.push(format!(
                "page {page_number}: an image could not be decoded and was skipped"
            ));
            return;
        };
        *budget -= 1;
        let (marks, tree) = tagged.get_or_insert_with(|| {
            (
                raw.map(|r| r.object_marks()).unwrap_or_default(),
                raw.map(|r| r.structure()).unwrap_or_default(),
            )
        });
        let figure = form
            .filter(|f| f.width() * f.height() < FIGURE_MAX_PAGE_SHARE * page_area)
            .and_then(|f| Some((*path.first()?, f)));
        out.push(PageImage {
            rect,
            figure,
            alt: mcid_of(marks, path).and_then(|m| alt_for(tree, m)),
            format,
            bytes,
        });
    };
    for (i, obj) in page.objects().iter().enumerate() {
        walk(&obj, &mut vec![i], None, page_h, &mut visit, 0);
    }
    out
}

/// Called for each image object: the object, its path, its bounds and the bounds of
/// its top-level form (if any).
type Visit<'v> = dyn FnMut(&PdfPageObject, &[usize], Rect, Option<Rect>) + 'v;

fn walk(
    obj: &PdfPageObject,
    path: &mut Vec<usize>,
    form_rect: Option<Rect>,
    page_h: f32,
    visit: &mut Visit,
    depth: usize,
) {
    let rect = obj.bounds().ok().map(|q| {
        let r = q.to_rect();
        Rect::new(
            r.left().value,
            page_h - r.top().value,
            r.right().value,
            page_h - r.bottom().value,
        )
    });
    match obj.object_type() {
        PdfPageObjectType::Image => {
            let rect = match (rect, form_rect) {
                (Some(r), Some(f)) if !inside(&r, &f) => Some(f),
                (r, f) => r.or(f),
            };
            if let Some(rect) = rect.filter(|r| r.width().is_finite() && r.height().is_finite()) {
                visit(obj, path, rect, form_rect);
            }
        }
        PdfPageObjectType::XObjectForm if depth < MAX_FORM_DEPTH => {
            let Some(form) = obj.as_x_object_form_object() else {
                return;
            };
            let outer = form_rect.or(rect);
            for j in 0..form.len() {
                if let Ok(child) = form.get(j) {
                    path.push(j);
                    walk(&child, path, outer, page_h, visit, depth + 1);
                    path.pop();
                }
            }
        }
        _ => {}
    }
}

fn inside(r: &Rect, f: &Rect) -> bool {
    r.left >= f.left - FORM_RECT_TOL
        && r.right <= f.right + FORM_RECT_TOL
        && r.top >= f.top - FORM_RECT_TOL
        && r.bottom <= f.bottom + FORM_RECT_TOL
}

/// JPEG copy when safe, PNG otherwise (module doc). None when PDFium cannot decode it.
fn encode(doc: &PdfDocument, img: &PdfPageImageObject) -> Option<(Format, Vec<u8>)> {
    let rendered = img
        .get_processed_image(doc)
        .or_else(|_| img.get_raw_image())
        .ok();
    if jpeg_candidate(img) {
        let opaque = rendered.as_ref().is_some_and(is_opaque);
        if opaque
            && let Some(raw) = raw_stream(img)
            && raw.len() <= MAX_JPEG_BYTES
            && raw.starts_with(&[0xFF, 0xD8, 0xFF])
        {
            return Some((Format::Jpeg, raw));
        }
    }
    let png = to_png(rendered?)?;
    Some((Format::Png, png))
}

/// The image stream as stored (filters not applied). pdfium-render 0.9.6 asserts that
/// PDFium returns the same length on its two calls; a panic there must not abort the
/// conversion, so it is caught and the image is decoded instead.
fn raw_stream(img: &PdfPageImageObject) -> Option<Vec<u8>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| img.get_raw_image_data()))
        .ok()?
        .ok()
}

fn jpeg_candidate(img: &PdfPageImageObject) -> bool {
    let filters: Vec<String> = img.filters().iter().map(|f| f.name().to_string()).collect();
    if filters != ["DCTDecode"] {
        return false;
    }
    let bpp = img.bits_per_pixel().unwrap_or(0);
    match img.color_space() {
        Ok(PdfColorSpace::DeviceGray) => bpp == 8,
        Ok(PdfColorSpace::DeviceRGB) => bpp == 24,
        Ok(PdfColorSpace::CalibratedICCProfile) => bpp == 8 || bpp == 24,
        _ => false,
    }
}

fn is_opaque(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageRgba8(b) => b.pixels().all(|p| p.0[3] == 255),
        DynamicImage::ImageLumaA8(b) => b.pixels().all(|p| p.0[1] == 255),
        _ => !img.color().has_alpha(),
    }
}

/// PNG with the smallest pixel format that loses nothing: alpha dropped when every pixel
/// is opaque, grey when every pixel has r = g = b (scans, line art).
fn to_png(img: DynamicImage) -> Option<Vec<u8>> {
    let img = match img {
        DynamicImage::ImageRgba8(b) => {
            let opaque = b.pixels().all(|p| p.0[3] == 255);
            let grey = b.pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]);
            let d = DynamicImage::ImageRgba8(b);
            match (opaque, grey) {
                (true, true) => DynamicImage::ImageLuma8(d.to_luma8()),
                (true, false) => DynamicImage::ImageRgb8(d.to_rgb8()),
                (false, true) => DynamicImage::ImageLumaA8(d.to_luma_alpha8()),
                (false, false) => d,
            }
        }
        other => other,
    };
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

/// Innermost MCID on the mark chain of the object at `path` (the object's own marks,
/// then its enclosing forms').
fn mcid_of(marks: &[ObjMarks], path: &[usize]) -> Option<i32> {
    let mut level = marks;
    let mut found = None;
    for &i in path {
        let m = level.get(i)?;
        for mark in &m.marks {
            if let Some(MarkValue::Int(v)) = mark.get("MCID") {
                found = Some(*v);
            }
        }
        level = &m.children;
    }
    found
}

/// Alt text of the structure element owning `mcid`, or of its nearest ancestor with one
/// (the `Figure` usually owns the MCID itself). `/Alt` first, then `/ActualText`.
pub fn alt_for(tree: &[Elem], mcid: i32) -> Option<String> {
    fn go(e: &Elem, mcid: i32, inherited: Option<&str>, depth: usize) -> Option<String> {
        let own = e
            .alt
            .as_deref()
            .or(e.actual_text.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let here = own.or(inherited);
        if e.mcids.contains(&mcid) {
            return here.map(str::to_string);
        }
        if depth >= 64 {
            return None;
        }
        e.children.iter().find_map(|c| go(c, mcid, here, depth + 1))
    }
    tree.iter().find_map(|e| go(e, mcid, None, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elem(kind: &str, alt: Option<&str>, mcids: Vec<i32>, children: Vec<Elem>) -> Elem {
        Elem {
            kind: kind.into(),
            alt: alt.map(Into::into),
            actual_text: None,
            expansion: None,
            mcids,
            children,
        }
    }

    #[test]
    fn alt_comes_from_the_owning_element_or_its_ancestor() {
        let tree = vec![elem(
            "Document",
            None,
            vec![],
            vec![
                elem("Figure", Some("A cat"), vec![3], vec![]),
                elem(
                    "Figure",
                    Some("Chart"),
                    vec![],
                    vec![elem("Span", None, vec![7], vec![])],
                ),
                elem("P", None, vec![9], vec![]),
            ],
        )];
        assert_eq!(alt_for(&tree, 3).as_deref(), Some("A cat"));
        assert_eq!(alt_for(&tree, 7).as_deref(), Some("Chart"));
        assert_eq!(alt_for(&tree, 9), None);
        assert_eq!(alt_for(&tree, 42), None);
    }

    #[test]
    fn mcid_is_the_innermost_on_the_path() {
        use crate::tags::Mark;
        let mark = |v| Mark {
            name: "Figure".into(),
            params: vec![("MCID".into(), MarkValue::Int(v))],
        };
        let marks = vec![
            ObjMarks::default(),
            ObjMarks {
                marks: vec![mark(4)],
                children: vec![
                    ObjMarks::default(),
                    ObjMarks {
                        marks: vec![mark(8)],
                        children: vec![],
                    },
                ],
            },
        ];
        assert_eq!(mcid_of(&marks, &[0]), None);
        assert_eq!(mcid_of(&marks, &[1, 0]), Some(4));
        assert_eq!(mcid_of(&marks, &[1, 1]), Some(8));
        assert_eq!(mcid_of(&marks, &[5]), None);
    }

    #[test]
    fn png_drops_alpha_and_colour_when_unused() {
        let grey = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            20,
            20,
            image::Rgba([7, 7, 7, 255]),
        ));
        let png = to_png(grey).unwrap();
        let back = image::load_from_memory(&png).unwrap();
        assert_eq!(back.color(), image::ColorType::L8);
        let clear = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            20,
            20,
            image::Rgba([7, 8, 9, 0]),
        ));
        let back = image::load_from_memory(&to_png(clear).unwrap()).unwrap();
        assert_eq!(back.color(), image::ColorType::Rgba8);
    }
}
