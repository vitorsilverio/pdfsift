//! Decorative images (achado 019): ornaments, rules, spacers, banners and repeated
//! header logos are not written and not referenced, so they cost the reader no tokens.
//! Content images are never dropped for being small: the icons of a table cell (✓/✗) and
//! the USGS map insets (49 × 36 pt) are content.
//!
//! Pure: the PDFium side ([`crate::images::candidates`]) gives one [`Occurrence`] per
//! drawn image and [`page_text`] the body lines of each page; [`classify`] decides.
//!
//! Rules, first match wins:
//! 1. **Artifact**: the object (or an enclosing form) is in `/Artifact` marked content, or
//!    the structure element owning its MCID is an `Artifact` (InDesign: the page-1 banner
//!    of four USGS fact sheets, `Document > Art > Artifact`).
//! 2. **Tiny**: a native side of at most [`TINY_PIXELS`] or a displayed side under
//!    [`TINY_EM`]: spacers, hairlines, tracking pixels.
//! 3. **Rule**: aspect over [`RULE_ASPECT`] with the short side under [`RULE_EM`]: raster
//!    horizontal or vertical rules.
//! 4. **Repeated**: the same data ([`crate::images::Key`]) drawn on at least
//!    [`REPEAT_MIN_PAGES`] pages and [`REPEAT_PAGE_SHARE`] of the text pages, never
//!    inline with text, and either outside the body text's vertical extent (header or
//!    footer logo) or strip-shaped ([`STRIP_ASPECT`]) without alt text (a section
//!    separator: the ornament of the `images` corpus document, 5 times on 3 pages).

use std::collections::BTreeMap;

use crate::images::Key;
use crate::layout::{Page, Rect};

/// A native side of this many pixels or fewer is never content: spacers, 1-pixel rules,
/// tracking pixels (achado 015, rule 5b). Smallest content image measured: the 32 × 32
/// icons of the `images` document; the old cut was 16 (achado 016).
pub const TINY_PIXELS: u32 = 8;
/// Displayed side under this many body ems: hairlines and dots. Smallest content image
/// measured: the inline icon of the `images` document, 9.8–10 pt for 10–12 pt text
/// (0.8–1.0 em); the table icons are 12 pt (1.0–1.2 em).
pub const TINY_EM: f32 = 0.5;
/// Raster rule: longer than this many times its thickness … (achado 015, rule 5c; no
/// raster rule in the corpus, all rules are vector paths).
pub const RULE_ASPECT: f32 = 20.0;
/// … and thinner than this many body ems.
pub const RULE_EM: f32 = 1.0;
/// A repeated image this elongated is a separator, not a figure. Content images measured
/// on 18 PDFs (achado 019): aspect 1.0–3.50 (widest: an arXiv 2509.10593 panel, 3.50;
/// USGS map inset 3.39). Decorative: the ornament 14.6–15.2, the USGS banner 8.49.
pub const STRIP_ASPECT: f32 = 6.0;
/// Repetition: at least this many distinct pages …
pub const REPEAT_MIN_PAGES: usize = 2;
/// … and at least this share of the text pages (as furniture, achado 008). The ornament
/// is on 3 of 3 text pages; the `ok` icon on 2 of 3 (LaTeX, Typst), but inline.
pub const REPEAT_PAGE_SHARE: f32 = 0.5;
/// A body line overlapping this share of the shorter of the two heights makes the image
/// inline (a glyph-like icon in a text line or a table row). The table icons overlap
/// their row's line fully; the ornament overlaps no line (it sits alone between blocks).
pub const INLINE_OVERLAP: f32 = 0.5;
/// Same height on two pages, for a header or footer logo: as furniture text (achado 008,
/// `furniture::POS_TOL`).
pub const POS_TOL: f32 = 0.5;
/// Body size used when the document has no text (an image-only page is not scanned only
/// when it has drawings; the em rules then work in points of a 10 pt body).
pub const FALLBACK_BODY: f32 = 10.0;

/// Why an image is decorative.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    Artifact,
    Tiny,
    Rule,
    Repeated,
}

/// One drawn image.
#[derive(Clone, Debug, PartialEq)]
pub struct Occurrence {
    /// Index into the `pages` given to [`classify`].
    pub page: usize,
    /// Bounds on the page, top-origin.
    pub rect: Rect,
    pub key: Key,
    /// Native pixel size.
    pub pixels: (u32, u32),
    /// `/Artifact` mark, or an `Artifact` structure element.
    pub artifact: bool,
    /// The tags give it alt text (author-declared content).
    pub alt: bool,
}

/// What [`classify`] needs to know of a page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageText {
    /// Whether the page counts for [`REPEAT_PAGE_SHARE`] (scanned pages do not).
    pub counted: bool,
    /// Bounds of the body lines (furniture excluded).
    pub lines: Vec<Rect>,
}

impl PageText {
    /// Top of the topmost and bottom of the bottommost body line.
    fn extent(&self) -> Option<(f32, f32)> {
        self.lines.iter().fold(None, |acc, l| match acc {
            None => Some((l.top, l.bottom)),
            Some((t, b)) => Some((t.min(l.top), b.max(l.bottom))),
        })
    }
}

/// The body lines of a layout page (headers, footers and page numbers are furniture and
/// stay out: a logo beside the running head is not "inline").
pub fn page_text(page: &Page, counted: bool) -> PageText {
    PageText {
        counted,
        lines: page
            .blocks
            .iter()
            .flat_map(|b| &b.lines)
            .map(|l| l.bbox)
            .collect(),
    }
}

/// Decision per occurrence (same order): `Some(reason)` when decorative. `body` is the
/// document's body font size in points.
pub fn classify(occs: &[Occurrence], pages: &[PageText], body: f32) -> Vec<Option<Reason>> {
    let em = if body.is_finite() && body > 0.0 {
        body
    } else {
        FALLBACK_BODY
    };
    let mut out: Vec<Option<Reason>> = occs.iter().map(|o| single(o, em)).collect();

    let counted = pages.iter().filter(|p| p.counted).count();
    let min_pages = REPEAT_MIN_PAGES.max((REPEAT_PAGE_SHARE * counted as f32).ceil() as usize);
    let mut groups: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for (i, o) in occs.iter().enumerate() {
        groups.entry(o.key).or_default().push(i);
    }
    for members in groups.values() {
        let mut on: Vec<usize> = members
            .iter()
            .map(|&i| occs[i].page)
            .filter(|&p| pages.get(p).is_some_and(|p| p.counted))
            .collect();
        on.sort_unstable();
        on.dedup();
        if on.len() < min_pages {
            continue;
        }
        let page_of = |i: usize| pages.get(occs[i].page);
        if members
            .iter()
            .any(|&i| page_of(i).is_some_and(|p| inline(&occs[i].rect, p)))
        {
            continue;
        }
        let strip = members
            .iter()
            .all(|&i| aspect(&occs[i].rect) > STRIP_ASPECT)
            && !members.iter().any(|&i| occs[i].alt);
        let in_band = |i: usize| page_of(i).is_some_and(|p| outside_body(&occs[i].rect, p));
        for &i in members {
            // A logo: in the band, and at the same height on another page, also in the
            // band. Outside the body alone is not enough: on a page with one line of
            // text, every image below it is "outside" (achado 016's synthetic PDF).
            let band = in_band(i)
                && members.iter().any(|&j| {
                    occs[j].page != occs[i].page
                        && (occs[j].rect.top - occs[i].rect.top).abs() <= POS_TOL * em
                        && in_band(j)
                });
            if out[i].is_none() && (strip || band) {
                out[i] = Some(Reason::Repeated);
            }
        }
    }
    out
}

/// Rules that look at one image alone.
fn single(o: &Occurrence, em: f32) -> Option<Reason> {
    if o.artifact {
        return Some(Reason::Artifact);
    }
    let (w, h) = (o.rect.width(), o.rect.height());
    let short = w.min(h);
    if o.pixels.0.min(o.pixels.1) <= TINY_PIXELS || !short.is_finite() || short < TINY_EM * em {
        return Some(Reason::Tiny);
    }
    if aspect(&o.rect) > RULE_ASPECT && short < RULE_EM * em {
        return Some(Reason::Rule);
    }
    None
}

/// Long side over short side (∞ for a degenerate rectangle).
fn aspect(r: &Rect) -> f32 {
    let (w, h) = (r.width(), r.height());
    let short = w.min(h);
    if short > 0.0 {
        w.max(h) / short
    } else {
        f32::INFINITY
    }
}

/// A body line shares the image's row (an icon in a sentence or in a table cell).
fn inline(r: &Rect, page: &PageText) -> bool {
    page.lines.iter().any(|l| {
        let overlap = l.bottom.min(r.bottom) - l.top.max(r.top);
        overlap > INLINE_OVERLAP * l.height().min(r.height())
    })
}

/// The image's centre is above the first body line or below the last one: the header
/// and footer band (achado 008). A page without body text has no band.
fn outside_body(r: &Rect, page: &PageText) -> bool {
    let cy = (r.top + r.bottom) / 2.0;
    page.extent()
        .is_some_and(|(top, bottom)| cy < top || cy > bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn occ(page: usize, rect: Rect, key: u64, px: (u32, u32)) -> Occurrence {
        Occurrence {
            page,
            rect,
            key: (100, key, px.0, px.1),
            pixels: px,
            artifact: false,
            alt: false,
        }
    }

    /// A page of body lines 12 pt tall every 14 pt between y = 100 and y = 700.
    fn text_page() -> PageText {
        PageText {
            counted: true,
            lines: (0..43)
                .map(|i| {
                    let top = 100.0 + 14.0 * i as f32;
                    Rect::new(72.0, top, 520.0, top + 12.0)
                })
                .filter(|l| !(300.0..340.0).contains(&l.top))
                .collect(),
        }
    }

    #[test]
    fn single_image_rules() {
        let pages = vec![text_page()];
        let photo = occ(0, Rect::new(100.0, 302.0, 400.0, 338.0), 1, (480, 320));
        let mut artifact = photo.clone();
        artifact.artifact = true;
        let spacer = occ(0, Rect::new(100.0, 302.0, 400.0, 338.0), 2, (1, 1));
        let dot = occ(0, Rect::new(100.0, 302.0, 104.0, 306.0), 3, (32, 32));
        let rule = occ(0, Rect::new(72.0, 310.0, 520.0, 318.0), 4, (900, 16));
        let banner = occ(0, Rect::new(72.0, 302.0, 520.0, 336.0), 5, (900, 68));
        let got = classify(&[photo, artifact, spacer, dot, rule, banner], &pages, 10.0);
        assert_eq!(
            got,
            [
                None,
                Some(Reason::Artifact),
                Some(Reason::Tiny),
                Some(Reason::Tiny),
                Some(Reason::Rule),
                // 13:1 but thicker than 1 em and drawn once: kept.
                None,
            ]
        );
    }

    #[test]
    fn repeated_separator_is_dropped_but_not_repeated_inline_icons() {
        let pages = vec![text_page(), text_page(), text_page(), PageText::default()];
        // Ornament 227 × 15 pt alone between blocks on 3 of 3 text pages.
        let orn = |p| occ(p, Rect::new(71.0, 310.0, 298.0, 325.0), 7, (360, 24));
        // Icon 12 × 12 pt inside a text line (y 128–140) on 2 pages.
        let icon = |p| occ(p, Rect::new(333.0, 128.0, 345.0, 140.0), 8, (32, 32));
        let occs = [orn(0), orn(1), orn(2), icon(0), icon(1), icon(1)];
        let got = classify(&occs, &pages, 10.0);
        assert_eq!(got[..3], [Some(Reason::Repeated); 3]);
        assert_eq!(got[3..], [None; 3]);
        // With alt text the strip is declared content.
        let mut tagged = occs[..3].to_vec();
        tagged[1].alt = true;
        assert_eq!(classify(&tagged, &pages, 10.0), [None; 3]);
        // On fewer than half of the text pages: kept.
        assert_eq!(classify(&occs[..1], &pages, 10.0), [None]);
    }

    #[test]
    fn repeated_logo_in_the_header_band_only() {
        let pages = vec![text_page(), text_page()];
        // A square logo above the body text on both pages, then large on page 2's body.
        let logo = |p, r| occ(p, r, 9, (200, 200));
        let occs = [
            logo(0, Rect::new(72.0, 40.0, 112.0, 80.0)),
            logo(1, Rect::new(480.0, 41.0, 520.0, 81.0)),
            logo(1, Rect::new(200.0, 310.0, 236.0, 338.0)),
        ];
        assert_eq!(
            classify(&occs, &pages, 10.0),
            [Some(Reason::Repeated), Some(Reason::Repeated), None]
        );
        // Outside the body on both pages, but at different heights: kept.
        let moved = [
            logo(0, Rect::new(72.0, 40.0, 112.0, 80.0)),
            logo(1, Rect::new(72.0, 720.0, 112.0, 760.0)),
        ];
        assert_eq!(classify(&moved, &pages, 10.0), [None, None]);
        // A square image repeated in the body at the same place (achado 016's synthetic
        // PDF): kept.
        let body = [
            logo(0, Rect::new(200.0, 310.0, 236.0, 338.0)),
            logo(1, Rect::new(200.0, 310.0, 236.0, 338.0)),
        ];
        assert_eq!(classify(&body, &pages, 10.0), [None, None]);
    }

    #[test]
    fn no_text_and_degenerate_geometry_do_not_panic() {
        let pages = vec![PageText {
            counted: true,
            lines: vec![],
        }];
        let flat = occ(0, Rect::new(0.0, 0.0, 100.0, 0.0), 1, (100, 100));
        let nan = occ(0, Rect::new(f32::NAN, 0.0, 1.0, 1.0), 2, (100, 100));
        let far = occ(9, Rect::new(0.0, 0.0, 100.0, 100.0), 3, (100, 100));
        let got = classify(&[flat, nan, far], &pages, 0.0);
        assert_eq!(got, [Some(Reason::Tiny), Some(Reason::Tiny), None]);
    }
}
