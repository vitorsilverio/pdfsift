//! Image objects of a page, as files (achados 015 and 016, ADR 0004). Everything is read
//! through the raw PDFium handle ([`crate::tags::RawDoc`]); placement in the reading
//! order is pure ([`crate::markdown::place_images`]).
//!
//! - **JPEG copy** (achado 015, rule 3): filters exactly `[DCTDecode]`, colour space
//!   Gray/RGB/CalGray/CalRGB/ICC at 8 or 24 bpp, and the stored bytes start with the
//!   JPEG SOI marker `FF D8 FF`. CMYK JPEGs are often stored inverted (Adobe APP14), and
//!   JPX is rarely readable by agents: those are decoded. Not copied either: a JPEG
//!   with a mask, or with an EXIF orientation (achado 016, "Máscara e alfa").
//! - **PNG** for everything else, from `FPDFImageObj_GetBitmap`: native pixel size,
//!   colour space converted (achado 015, items 2–4). It ignores the mask, so the alpha
//!   comes from a native-size render ([`RawDoc::image_rendered_native`]) and is kept
//!   only when some pixel is not opaque.
//! - **Scanned page** made of one upright JPEG: copied as the page image
//!   ([`scan_jpeg`], achado 017).

use crate::layout::Rect;
use crate::layout::extract::FIGURE_MAX_PAGE_SHARE;
use crate::layout::frame::Frame;
use crate::tags::{Elem, ImageInfo, NativePixels, RawDoc, RawPage, fnv1a};

/// Safety caps against hostile files: images per document, decoded pixels per image
/// (50 MP is 200 MB as RGBA), bytes of one copied JPEG stream.
pub const MAX_IMAGES: usize = 2000;
pub const MAX_PIXELS: u64 = 50_000_000;
pub const MAX_JPEG_BYTES: usize = 64 << 20;
/// A child of a form whose bounds fall outside the form's content bounds by more than
/// this (points) is taken to be in form-local coordinates (achado 010 saw it for Type3
/// glyphs); the form's bounds are used for placement then.
const FORM_RECT_TOL: f32 = 1.0;

// FPDF_COLORSPACE_* (fpdf_edit.h).
const CS_GRAY: i32 = 1;
const CS_RGB: i32 = 2;
const CS_CALGRAY: i32 = 4;
const CS_CALRGB: i32 = 5;
const CS_ICC: i32 = 7;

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

/// Same image data drawn twice (achado 015, rule 4): stored length and hash, native
/// pixel size. Not the object number: PDFium does not give it, and InDesign stores
/// identical streams under different numbers.
pub type Key = (usize, u64, u32, u32);

/// An image object worth exporting, before decoding.
pub struct Candidate {
    /// Object path (`[i]`, `[i, j]` inside form `i`).
    pub path: Vec<usize>,
    /// Bounds on the page, top-origin.
    pub rect: Rect,
    /// Top-level index of the figure form XObject the image is drawn in (smaller than
    /// half the page, as in achado 012) and that form's content bounds. The USGS map is
    /// one form with 4 images (mainland, Alaska, Hawaii, Puerto Rico): they are placed
    /// together, at the form's position.
    pub figure: Option<(usize, Rect)>,
    /// `/Alt` (or `/ActualText`) of the structure element owning the image's MCID (or
    /// its enclosing form's).
    pub alt: Option<String>,
    pub key: Key,
    /// In `/Artifact` marked content, or owned by an `Artifact` structure element
    /// (achado 019): decorative by the producer's own declaration.
    pub artifact: bool,
    jpeg: bool,
}

/// Counts for the report and the tests.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub found: usize,
    pub failed: usize,
    pub capped: usize,
}

/// The exportable images of one page, in content-stream order.
pub fn candidates(
    raw: &RawDoc,
    page: &RawPage,
    frame: &Frame,
    stats: &mut Stats,
) -> Vec<Candidate> {
    let infos = raw.page_image_objects(page);
    if infos.is_empty() {
        return Vec::new();
    }
    let tree = if infos.iter().any(|i| i.mcid.is_some()) {
        page.structure()
    } else {
        Vec::new()
    };
    let page_area = frame.width() * frame.height();
    // Bounds are in user space: [left, bottom, right, top] (achado 037).
    let to_rect = |b: [f32; 4]| frame.rect(b[0], b[1], b[2], b[3]);
    let mut out = Vec::new();
    for info in infos {
        stats.found += 1;
        let form = info.form_bounds.map(to_rect);
        let rect = match (info.bounds.map(to_rect), form) {
            (Some(r), Some(f)) if !inside(&r, &f) => Some(f),
            (r, f) => r.or(f),
        };
        let Some(rect) = rect.filter(|r| r.width().is_finite() && r.height().is_finite()) else {
            stats.failed += 1;
            continue;
        };
        // Size alone decides nothing here: decorative images are found over the whole
        // document by `crate::decorative` (achado 019).
        let (w, h) = info.pixels.unwrap_or((0, 0));
        let figure = form
            .filter(|f| f.width() * f.height() < FIGURE_MAX_PAGE_SHARE * page_area)
            .and_then(|f| Some((*info.path.first()?, f)));
        out.push(Candidate {
            rect,
            figure,
            alt: info.mcid.and_then(|m| alt_for(&tree, m)),
            key: (info.raw_len, info.raw_hash, w, h),
            artifact: info.artifact || info.mcid.is_some_and(|m| artifact_elem(&tree, m)),
            jpeg: jpeg_copyable(&info),
            path: info.path,
        });
    }
    out
}

fn inside(r: &Rect, f: &Rect) -> bool {
    r.left >= f.left - FORM_RECT_TOL
        && r.right <= f.right + FORM_RECT_TOL
        && r.top >= f.top - FORM_RECT_TOL
        && r.bottom <= f.bottom + FORM_RECT_TOL
}

/// Achado 015, rule 3, on what the walk already knows (the magic bytes are checked on
/// the data itself too).
fn jpeg_copyable(info: &ImageInfo) -> bool {
    info.filters.len() == 1
        && info.filters[0] == "DCTDecode"
        && matches!(
            (info.colorspace, info.bits_per_pixel),
            (CS_GRAY | CS_CALGRAY, 8) | (CS_RGB | CS_CALRGB, 24) | (CS_ICC, 8 | 24)
        )
        && info.raw_magic.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// The file contents: the JPEG stream as stored, or a PNG of the native pixels. None
/// when PDFium cannot decode it or it is over the caps.
pub fn encode(raw: &RawDoc, page: &RawPage, c: &Candidate) -> Option<(Format, Vec<u8>)> {
    // `GetBitmap` ignores `/SMask` and `FPDFPageObj_HasTransparency` does not see it
    // (achado 015, items 2–3), so the only way to know is to render: every image pays
    // one native-size render. A JPEG with a mask (LibreOffice stores PNGs with alpha as
    // DCT + SMask, achado 014) is decoded and written as PNG with the alpha.
    let rendered = raw.image_rendered_native(page, &c.path, MAX_PIXELS);
    let alpha = rendered.as_ref().and_then(translucent_alpha);
    if c.jpeg
        && alpha.is_none()
        && let Some(data) = copyable_jpeg(raw, page, c)
    {
        return Some((Format::Jpeg, data));
    }
    let px = raw.image_pixels(page, &c.path, MAX_PIXELS)?;
    let px = match alpha {
        Some(a) => with_alpha(&px, &a)?,
        None => px,
    };
    Some((Format::Png, png_from_pixels(&px)?))
}

/// The JPEG of a scanned page, to write instead of rendering it (achado 017, "Cópia do
/// JPEG"): the page is one upright image and text objects only ([`RawPage::sole_image`]),
/// the image passes the same copy rules as any other (achado 015 rule 3, EXIF
/// orientation) and has no mask. A noisy A4 scan rendered to PNG is ~2 MB; its JPEG is
/// the original pixels at a fraction of that. None: render the page.
pub fn scan_jpeg(raw: &RawDoc, page: &RawPage) -> Option<Vec<u8>> {
    let index = page.sole_image()?;
    let info = raw
        .page_image_objects(page)
        .into_iter()
        .find(|i| i.path == [index])?;
    if !jpeg_copyable(&info) || info.raw_len > MAX_JPEG_BYTES {
        return None;
    }
    let rendered = raw.image_rendered_native(page, &info.path, MAX_PIXELS)?;
    if translucent_alpha(&rendered).is_some() {
        return None;
    }
    let data = raw.image_raw_data(page, &info.path);
    (data.starts_with(&[0xFF, 0xD8, 0xFF]) && fnv1a(&data) == info.raw_hash && !jpeg_rotated(&data))
        .then_some(data)
}

/// The stored JPEG stream of a copyable candidate, re-checked on the bytes themselves.
fn copyable_jpeg(raw: &RawDoc, page: &RawPage, c: &Candidate) -> Option<Vec<u8>> {
    if !c.jpeg || c.key.0 > MAX_JPEG_BYTES {
        return None;
    }
    let data = raw.image_raw_data(page, &c.path);
    (data.starts_with(&[0xFF, 0xD8, 0xFF]) && fnv1a(&data) == c.key.1 && !jpeg_rotated(&data))
        .then_some(data)
}

/// True when the JPEG carries an EXIF orientation other than "normal" (1). PDF ignores
/// EXIF (the page draws the pixels as stored), but image viewers apply it: the copy
/// would open rotated or mirrored compared to the page. Such files are decoded to PNG.
/// Only the segments before the scan data are read; a malformed header counts as normal.
pub fn jpeg_rotated(data: &[u8]) -> bool {
    let mut i = 2;
    while i + 4 <= data.len() && data[i] == 0xFF {
        let marker = data[i + 1];
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = usize::from(u16::from_be_bytes([data[i + 2], data[i + 3]]));
        let Some(seg) = data.get(i + 4..i + 2 + len.max(2)) else {
            break;
        };
        if marker == 0xE1 && seg.starts_with(b"Exif\0\0") {
            return exif_orientation(&seg[6..]).is_some_and(|o| o > 1);
        }
        i += 2 + len;
    }
    false
}

/// Orientation tag (0x0112) of IFD0 in a TIFF block.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let le = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |o: usize| -> Option<u16> {
        let b = [*tiff.get(o)?, *tiff.get(o + 1)?];
        Some(if le {
            u16::from_le_bytes(b)
        } else {
            u16::from_be_bytes(b)
        })
    };
    let u32_at = |o: usize| -> Option<u32> {
        let b = [
            *tiff.get(o)?,
            *tiff.get(o + 1)?,
            *tiff.get(o + 2)?,
            *tiff.get(o + 3)?,
        ];
        Some(if le {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        })
    };
    let ifd = usize::try_from(u32_at(4)?).ok()?;
    let n = usize::from(u16_at(ifd)?);
    (0..n.min(256)).find_map(|k| {
        let e = ifd + 2 + 12 * k;
        (u16_at(e)? == 0x0112).then(|| u16_at(e + 8)).flatten()
    })
}

/// The alpha plane of a native-size render ([`RawDoc::image_rendered_native`]) when some
/// pixel is not fully opaque; None for an opaque image (no mask, or a mask that is all
/// 255, like the three USGS map insets of achado 015), which keeps its old output.
pub fn translucent_alpha(rendered: &NativePixels) -> Option<Vec<u8>> {
    if rendered.channels != 4 {
        return None;
    }
    let alpha: Vec<u8> = rendered
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| p[3])
        .collect();
    alpha.iter().any(|&a| a < 255).then_some(alpha)
}

/// `GetBitmap`'s exact colours (grey or RGB) with the render's alpha, as RGBA. The colour
/// comes from the decoder, not from the render, so it is the image's own pixels even under
/// fully transparent areas. None when the sizes disagree.
pub fn with_alpha(px: &NativePixels, alpha: &[u8]) -> Option<NativePixels> {
    let n = usize::try_from(px.width).ok()? * usize::try_from(px.height).ok()?;
    let ch = usize::from(px.channels);
    if alpha.len() != n || px.data.len() != n * ch || !matches!(ch, 1 | 3 | 4) {
        return None;
    }
    let mut data = Vec::with_capacity(n * 4);
    for (p, &a) in px.data.chunks_exact(ch).zip(alpha) {
        match ch {
            1 => data.extend_from_slice(&[p[0], p[0], p[0], a]),
            _ => data.extend_from_slice(&[p[0], p[1], p[2], a]),
        }
    }
    Some(NativePixels {
        width: px.width,
        height: px.height,
        channels: 4,
        data,
    })
}

/// PNG with the smallest pixel format that loses nothing: alpha dropped when every pixel
/// is opaque, grey when every pixel has r = g = b (scans, line art, the USGS map).
pub fn png_from_pixels(px: &NativePixels) -> Option<Vec<u8>> {
    let (w, h) = (px.width, px.height);
    let n = usize::try_from(w).ok()? * usize::try_from(h).ok()?;
    let ch = usize::from(px.channels);
    if n == 0 || !matches!(ch, 1 | 3 | 4) || px.data.len() != n * ch {
        return None;
    }
    let opaque = ch != 4 || px.data.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let grey = ch == 1
        || px
            .data
            .chunks_exact(ch)
            .all(|p| p[0] == p[1] && p[1] == p[2]);
    let (color, data): (png::ColorType, Vec<u8>) = match (ch, opaque, grey) {
        (1, _, _) => (png::ColorType::Grayscale, px.data.clone()),
        (_, true, true) => (
            png::ColorType::Grayscale,
            px.data.chunks_exact(ch).map(|p| p[0]).collect(),
        ),
        (_, true, false) => (
            png::ColorType::Rgb,
            px.data
                .chunks_exact(ch)
                .flat_map(|p| [p[0], p[1], p[2]])
                .collect(),
        ),
        (_, false, true) => (
            png::ColorType::GrayscaleAlpha,
            px.data
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|p| [p[0], p[3]])
                .collect(),
        ),
        (_, false, false) => (png::ColorType::Rgba, px.data.clone()),
    };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().ok()?;
        writer.write_image_data(&data).ok()?;
        writer.finish().ok()?;
    }
    Some(out)
}

/// BGRA rows (PDFium's rendered bitmap, `stride` bytes per row) to PNG, alpha dropped
/// (pages are rendered on white). For the scanned-page stage (achado 017).
pub fn png_from_bgra(bgra: &[u8], width: usize, height: usize, stride: usize) -> Option<Vec<u8>> {
    if width == 0
        || height == 0
        || stride < width * 4
        || bgra.len() < stride * (height - 1) + width * 4
    {
        return None;
    }
    let mut data = Vec::with_capacity(width * height * 3);
    for row in 0..height {
        for p in bgra[row * stride..row * stride + width * 4]
            .as_chunks::<4>()
            .0
        {
            data.extend_from_slice(&[p[2], p[1], p[0]]);
        }
    }
    png_from_pixels(&NativePixels {
        width: u32::try_from(width).ok()?,
        height: u32::try_from(height).ok()?,
        channels: 3,
        data,
    })
}

/// Whether the structure element owning `mcid`, or one of its ancestors, is an
/// `Artifact` (InDesign puts the page-1 banner of USGS fact sheets in
/// `Document > Art > Artifact`, achado 019; not a standard structure type, but the intent
/// is plain).
pub fn artifact_elem(tree: &[Elem], mcid: i32) -> bool {
    fn go(e: &Elem, mcid: i32, inherited: bool, depth: usize) -> Option<bool> {
        let here = inherited || e.kind == "Artifact";
        if e.mcids.contains(&mcid) {
            return Some(here);
        }
        if depth >= 64 {
            return None;
        }
        e.children.iter().find_map(|c| go(c, mcid, here, depth + 1))
    }
    tree.iter().find_map(|e| go(e, mcid, false, 0)) == Some(true)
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
            attrs: Vec::new(),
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
        assert!(!artifact_elem(&tree, 3));
        let banner = vec![elem(
            "Document",
            None,
            vec![],
            vec![elem(
                "Art",
                None,
                vec![],
                vec![elem("Artifact", None, vec![0], vec![])],
            )],
        )];
        assert!(artifact_elem(&banner, 0));
        assert!(!artifact_elem(&banner, 1));
    }

    fn decode(png_bytes: &[u8]) -> (png::ColorType, u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(png_bytes))
            .read_info()
            .unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        buf.truncate(info.buffer_size());
        (info.color_type, info.width, info.height, buf)
    }

    #[test]
    fn png_drops_alpha_and_colour_when_unused() {
        let px = |channels: u8, p: &[u8]| NativePixels {
            width: 2,
            height: 2,
            channels,
            data: p.repeat(4),
        };
        let (c, w, h, d) = decode(&png_from_pixels(&px(3, &[7, 7, 7])).unwrap());
        assert_eq!((c, w, h, d), (png::ColorType::Grayscale, 2, 2, vec![7; 4]));
        let (c, .., d) = decode(&png_from_pixels(&px(4, &[1, 2, 3, 255])).unwrap());
        assert_eq!((c, d), (png::ColorType::Rgb, [1, 2, 3].repeat(4)));
        let (c, .., d) = decode(&png_from_pixels(&px(4, &[1, 2, 3, 0])).unwrap());
        assert_eq!((c, d), (png::ColorType::Rgba, [1, 2, 3, 0].repeat(4)));
        let (c, .., d) = decode(&png_from_pixels(&px(4, &[5, 5, 5, 9])).unwrap());
        assert_eq!((c, d), (png::ColorType::GrayscaleAlpha, [5, 9].repeat(4)));
        // Inconsistent buffers are refused, not panicked on.
        let mut bad = px(3, &[1, 2, 3]);
        bad.data.pop();
        assert!(png_from_pixels(&bad).is_none());
    }

    #[test]
    fn alpha_is_kept_only_when_some_pixel_is_not_opaque() {
        let rendered = |a: [u8; 4]| NativePixels {
            width: 2,
            height: 2,
            channels: 4,
            data: a.iter().flat_map(|&x| [9, 9, 9, x]).collect(),
        };
        assert_eq!(translucent_alpha(&rendered([255; 4])), None);
        assert_eq!(
            translucent_alpha(&rendered([255, 0, 115, 255])),
            Some(vec![255, 0, 115, 255])
        );
        // Colour from the decoder, alpha from the render; grey is expanded.
        let grey = NativePixels {
            width: 2,
            height: 1,
            channels: 1,
            data: vec![10, 20],
        };
        let rgba = with_alpha(&grey, &[0, 200]).unwrap();
        assert_eq!(rgba.channels, 4);
        assert_eq!(rgba.data, vec![10, 10, 10, 0, 20, 20, 20, 200]);
        let (c, .., d) = decode(&png_from_pixels(&rgba).unwrap());
        assert_eq!(
            (c, d),
            (png::ColorType::GrayscaleAlpha, vec![10, 0, 20, 200])
        );
        assert!(
            with_alpha(&grey, &[0]).is_none(),
            "size mismatch is refused"
        );
    }

    /// SOI, APP0 (JFIF), APP1 (Exif, IFD0 with one Orientation entry), SOS.
    fn jpeg_with_orientation(little_endian: bool, orientation: u16) -> Vec<u8> {
        let u16b = |v: u16| {
            if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let u32b = |v: u32| {
            if little_endian {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let mut tiff = Vec::new();
        tiff.extend_from_slice(if little_endian { b"II" } else { b"MM" });
        tiff.extend_from_slice(&u16b(42));
        tiff.extend_from_slice(&u32b(8));
        tiff.extend_from_slice(&u16b(1));
        tiff.extend_from_slice(&u16b(0x0112));
        tiff.extend_from_slice(&u16b(3));
        tiff.extend_from_slice(&u32b(1));
        tiff.extend_from_slice(&u16b(orientation));
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&u32b(0));
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xE1];
        j.extend_from_slice(&u16::try_from(app1.len() + 2).unwrap().to_be_bytes());
        j.extend_from_slice(&app1);
        j.extend_from_slice(&[0xFF, 0xDA, 0, 2, 0xFF, 0xD9]);
        j
    }

    #[test]
    fn exif_orientation_other_than_normal_blocks_the_copy() {
        for le in [true, false] {
            assert!(!jpeg_rotated(&jpeg_with_orientation(le, 1)));
            assert!(jpeg_rotated(&jpeg_with_orientation(le, 6)));
        }
        // No Exif, truncated or garbage: treated as normal, never a panic.
        assert!(!jpeg_rotated(&[
            0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xDA
        ]));
        let mut cut = jpeg_with_orientation(true, 6);
        cut.truncate(20);
        assert!(!jpeg_rotated(&cut));
        assert!(!jpeg_rotated(&[0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF]));
        assert!(!jpeg_rotated(&[]));
    }

    #[test]
    fn bgra_rows_with_padding_become_rgb() {
        // 1×2 image, stride 8 (4 bytes of padding per row).
        let bgra = [3, 2, 1, 255, 0, 0, 0, 0, 30, 20, 10, 255, 0, 0, 0, 0];
        let (c, w, h, d) = decode(&png_from_bgra(&bgra, 1, 2, 8).unwrap());
        assert_eq!(
            (c, w, h, d),
            (png::ColorType::Rgb, 1, 2, vec![1, 2, 3, 10, 20, 30])
        );
        assert!(png_from_bgra(&bgra, 1, 3, 8).is_none());
    }
}
