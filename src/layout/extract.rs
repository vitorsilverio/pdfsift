//! Extraction: PDFium characters → [`Char`]. The only part of `layout` that touches PDFium.

use pdfium_render::prelude::*;

use super::{Char, Rect, Style};

/// Reads every character of a page, in PDFium's text order (which follows the
/// content stream). Characters PDFium cannot place (no box, no origin, NaN) are
/// skipped; they are junk for layout purposes.
pub fn page_chars(page: &PdfPage) -> Vec<Char> {
    let page_h = page.height().value;
    let Ok(text) = page.text() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for c in text.chars().iter() {
        let Some(ch) = c.unicode_char() else { continue };
        let Ok(r) = c.loose_bounds() else { continue };
        let generated = c.is_generated().unwrap_or(false);
        let size = c.scaled_font_size().value;
        let bbox = Rect::new(
            r.left().value,
            page_h - r.top().value,
            r.right().value,
            page_h - r.bottom().value,
        );
        let finite = [bbox.left, bbox.top, bbox.right, bbox.bottom, size]
            .iter()
            .all(|v| v.is_finite());
        if !finite {
            continue;
        }
        // Generated characters (PDFium's inferred spaces and "\r\n") often have a
        // degenerate box; they only matter as separators, so keep them regardless.
        let baseline = match c.origin_y() {
            Ok(y) if y.value.is_finite() => page_h - y.value,
            _ => bbox.bottom,
        };
        let raw_name = c.font_name();
        let font = strip_subset(&raw_name).to_string();
        let style = style_from_font(
            &font,
            c.font_is_bold_reenforced(),
            c.font_is_italic(),
            c.font_is_fixed_pitch(),
        );
        out.push(Char {
            ch,
            bbox,
            baseline,
            size,
            font,
            style,
            generated,
        });
    }
    out
}

/// Bounding boxes of small, roughly square vector paths: candidates for list bullets
/// drawn as shapes instead of glyphs (Chrome draws `•`, `◦`, `▪` this way). The
/// grouping stage decides, relative to the font size of the line next to them, which
/// ones are really markers. Only top-level page objects are scanned (not form XObjects).
pub fn page_path_marks(page: &PdfPage) -> Vec<Rect> {
    // Absolute bounds, in points, wide enough for bullets of 6–20 pt text.
    const MIN_SIDE: f32 = 1.0;
    const MAX_SIDE: f32 = 12.0;
    let page_h = page.height().value;
    let mut out = Vec::new();
    for obj in page.objects().iter() {
        if obj.object_type() != PdfPageObjectType::Path {
            continue;
        }
        let Ok(q) = obj.bounds() else { continue };
        let r = q.to_rect();
        let rect = Rect::new(
            r.left().value,
            page_h - r.top().value,
            r.right().value,
            page_h - r.bottom().value,
        );
        let (w, h) = (rect.width(), rect.height());
        let ok = w.is_finite()
            && h.is_finite()
            && (MIN_SIDE..=MAX_SIDE).contains(&w)
            && (MIN_SIDE..=MAX_SIDE).contains(&h)
            && w <= 1.5 * h
            && h <= 1.5 * w;
        if ok {
            out.push(rect);
        }
    }
    out
}

/// Strips the 6-uppercase-letter subset prefix (`JUNBRM+LMRoman10-Regular`).
pub fn strip_subset(name: &str) -> &str {
    match name.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.bytes().all(|b| b.is_ascii_uppercase()) => rest,
        _ => name,
    }
}

/// Bold/italic/mono from the font name first, descriptor flags second.
/// The reported weight is ignored on purpose: LaTeX mono reports 840 and LibreOffice
/// reports 400 even for `Arial-BoldMT` (docs/achados/001-kitchen-sink.md, finding 2).
pub fn style_from_font(
    name: &str,
    force_bold: bool,
    italic_flag: bool,
    fixed_pitch: bool,
) -> Style {
    let lower = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    Style {
        bold: force_bold || has(&["bold", "black", "heavy", "semibold", "demibold"]),
        italic: italic_flag || has(&["italic", "oblique", "slant"]),
        mono: fixed_pitch
            || has(&[
                "mono",
                "courier",
                "consolas",
                "code",
                "menlo",
                "typewriter",
                "lmtt",
                "cmtt",
            ]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_prefix_is_stripped_only_when_well_formed() {
        assert_eq!(
            strip_subset("JUNBRM+LMRoman10-Regular"),
            "LMRoman10-Regular"
        );
        assert_eq!(strip_subset("Arial-BoldMT"), "Arial-BoldMT");
        assert_eq!(strip_subset("abc+Foo"), "abc+Foo");
        assert_eq!(strip_subset("AAAAAA+"), "");
    }

    #[test]
    fn style_comes_from_the_name() {
        let s = style_from_font("LMRoman10-BoldItalic", false, false, false);
        assert!(s.bold && s.italic && !s.mono);
        let s = style_from_font("LMMono10-Regular", false, false, false);
        assert!(s.mono && !s.bold);
        let s = style_from_font("Arial-BoldMT", false, false, false);
        assert!(s.bold);
        let s = style_from_font("TimesNewRomanPSMT", false, false, false);
        assert_eq!(s, Style::default());
    }
}
