//! Extraction: PDFium characters → [`Char`]. The only part of `layout` that touches PDFium
//! (through `pdfium-render` and, for marked content, the raw handle in [`crate::tags`]).

use std::collections::{BTreeMap, BTreeSet};

use pdfium_render::prelude::*;

use super::frame::{self, Direction, Frame};
use super::{Artifact, Char, CharKind, CharSource, Figure, Rect, Style, TagCell};
use crate::tags::{Elem, Mark, MarkValue, ObjMarks, RawPage};

/// Reads every character of a page, in PDFium's text order (which follows the
/// content stream). Characters PDFium cannot place (no box, no origin, NaN) are
/// skipped; they are junk for layout purposes.
///
/// With `raw` (the same page on a raw PDFium handle), each char also gets its source
/// object and marked-content signals ([`CharSource`], achado 007). Every char is
/// classified and normalized ([`classify`], [`split_ligature`]).
pub fn page_chars(page: &PdfPage, raw: Option<&RawPage>) -> Vec<Char> {
    page_text(page, raw).1
}

/// The page's reading frame and its chars in it (achado 037). The frame is the display
/// frame ([`page_frame`]) turned further when most of the page's text reads sideways or
/// upside down on the displayed page ([`frame::page_turn`]): a page turned in a viewer and
/// saved, a landscape table printed on a portrait page. Every other position read from the
/// page must go through the same frame ([`super::Page::frame`]).
pub fn page_text(page: &PdfPage, raw: Option<&RawPage>) -> (Frame, Vec<Char>) {
    let display = page_frame(page);
    let Ok(text) = page.text() else {
        return (display, Vec::new());
    };
    let fr = display.turned(frame::page_turn(&direction_counts(&text, &display)));
    let chars = chars_in(page, &text, raw, &fr);
    (fr, chars)
}

/// The frame [`page_text`] reads the page in, for debug output.
pub fn reading_frame(page: &PdfPage) -> Frame {
    page_text(page, None).0
}

/// Visible, non-blank chars per [`Direction`] on the displayed page, in
/// [`frame::DIRECTIONS`] order.
fn direction_counts(text: &PdfPageText, fr: &Frame) -> [usize; 5] {
    let chars = text.chars();
    let mut n = [0usize; 5];
    for i in 0..chars.len() {
        let Ok(c) = chars.get(i as PdfPageTextCharIndex) else {
            continue;
        };
        if c.is_generated().unwrap_or(true)
            || unicode_at(&chars, i, &c).is_none_or(char::is_whitespace)
        {
            continue;
        }
        let Ok(m) = c.matrix() else { continue };
        let d = frame::direction(fr, m.a(), m.b());
        if let Some(k) = frame::DIRECTIONS.iter().position(|x| *x == d) {
            n[k] += 1;
        }
    }
    n
}

/// The char at index `i` of the text page. PDFium reports UTF-16 code units, so a char
/// above U+FFFF (mathematical italic `𝑇` = U+1D447 from Google Docs equations, emoji)
/// takes two indices with the same box. pdfium-render's `unicode_char` turns each half
/// into `None`, which dropped those chars silently (achado 039). Here the high surrogate
/// carries the whole char and the low one stays `None`, so it is skipped.
pub(crate) fn unicode_at(
    chars: &PdfPageTextChars<'_>,
    i: usize,
    c: &PdfPageTextChar<'_>,
) -> Option<char> {
    let v = c.unicode_value();
    if is_high_surrogate(v) {
        let lo = chars
            .get(i.saturating_add(1) as PdfPageTextCharIndex)
            .ok()?
            .unicode_value();
        return combine_surrogates(v, lo);
    }
    char::from_u32(v)
}

/// A Mathematical Alphanumeric Symbol whose style only says "this is a variable"
/// (bold, italic, bold italic, sans-serif, monospace; Latin, Greek and digits) as the plain
/// letter or digit: `𝑇𝑜𝑡𝑎𝑙` → `Total`. To an LLM the styled form costs 2-4 tokens per
/// letter and does not match a search for the word (decisão 0010). Script, fraktur and
/// double-struck are kept: there the style carries meaning (`ℒ`, `𝔤`, `𝔸`).
fn fold_math_alnum(c: char) -> char {
    const LATIN: [u32; 8] = [
        0x1D400, // bold
        0x1D434, // italic (its h is U+210E)
        0x1D468, // bold italic
        0x1D5A0, // sans-serif
        0x1D5D4, // sans-serif bold
        0x1D608, // sans-serif italic
        0x1D63C, // sans-serif bold italic
        0x1D670, // monospace
    ];
    const GREEK: [u32; 5] = [0x1D6A8, 0x1D6E2, 0x1D71C, 0x1D756, 0x1D790];
    const DIGITS: [u32; 4] = [0x1D7CE, 0x1D7E2, 0x1D7EC, 0x1D7F6]; // not 0x1D7D8 (double-struck)
    let v = u32::from(c);
    if v == 0x210E {
        return 'h';
    }
    let plain = |u: u32| char::from_u32(u).unwrap_or(c);
    for start in LATIN {
        if (start..start + 52).contains(&v) {
            let k = v - start;
            return plain(if k < 26 {
                u32::from(b'A') + k
            } else {
                u32::from(b'a') + k - 26
            });
        }
    }
    for start in GREEK {
        if (start..start + 58).contains(&v) {
            const TAIL: [u32; 7] = [0x2202, 0x03F5, 0x03D1, 0x03F0, 0x03D5, 0x03F1, 0x03D6];
            return plain(match v - start {
                17 => 0x03F4,                   // capital theta symbol sits in the hole of U+03A2
                k @ 0..=24 => 0x0391 + k,       // Α..Ω
                25 => 0x2207,                   // ∇
                k @ 26..=50 => 0x03B1 + k - 26, // α..ω (ς included)
                k => TAIL[(k - 51) as usize],   // ∂ ϵ ϑ ϰ ϕ ϱ ϖ
            });
        }
    }
    match v {
        0x1D6A4 => return 'ı',
        0x1D6A5 => return 'ȷ',
        0x1D7CA => return 'Ϝ',
        0x1D7CB => return 'ϝ',
        _ => {}
    }
    for start in DIGITS {
        if (start..start + 10).contains(&v) {
            return plain(u32::from(b'0') + v - start);
        }
    }
    c
}

fn is_high_surrogate(v: u32) -> bool {
    (0xD800..0xDC00).contains(&v)
}

/// The char a UTF-16 surrogate pair stands for; `None` unless `hi` is high and `lo` low.
fn combine_surrogates(hi: u32, lo: u32) -> Option<char> {
    if !is_high_surrogate(hi) || !(0xDC00..0xE000).contains(&lo) {
        return None;
    }
    char::from_u32(0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00))
}

fn chars_in(page: &PdfPage, text: &PdfPageText, raw: Option<&RawPage>, fr: &Frame) -> Vec<Char> {
    let fr = *fr;
    let chars = text.chars();
    let total = chars.len();
    let signals = raw
        .map(|r| PageSignals::new(&r.object_marks(), &r.char_objects(), &r.structure()))
        // The raw char -> object map comes from a second text page; it lines up with this
        // one only if both have the same number of chars (true on the whole corpus,
        // achado 007). Otherwise no signals rather than wrong ones.
        .filter(|s| s.char_count() == total);
    let figures = figure_forms(page, &fr);
    let mut out = Vec::new();
    // Iterate by index: the crate's iterator stops at the first char it fails to read,
    // and the index is what links a char to the raw signals.
    for i in 0..total {
        let Ok(c) = chars.get(i as PdfPageTextCharIndex) else {
            continue;
        };
        let Some(ch) = unicode_at(&chars, i, &c).map(fold_math_alnum) else {
            continue;
        };
        let Ok(r) = c.loose_bounds() else { continue };
        let generated = c.is_generated().unwrap_or(false);
        // Font size × the text matrix's scale across the baseline (area / baseline
        // length). PDFium's `scaled_font_size` multiplies by the matrix's `d` alone, which
        // is 0 for text turned a quarter (the arXiv stamp, every glyph of a page drawn for
        // `/Rotate 90`) and negative upside down (achado 037, 010 finding 7). Identical to
        // it for upright text, shear (synthetic italics) included.
        let m = c.matrix().ok();
        let (size, direction) = match m {
            Some(m) => {
                let (a, b, cc, d) = (m.a(), m.b(), m.c(), m.d());
                (
                    c.unscaled_font_size().value * frame::across_scale(a, b, cc, d),
                    frame::direction(&fr, a, b),
                )
            }
            None => (c.scaled_font_size().value, Direction::Upright),
        };
        let bbox = fr.rect(
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
        );
        let finite = [bbox.left, bbox.top, bbox.right, bbox.bottom, size]
            .iter()
            .all(|v| v.is_finite());
        if !finite {
            continue;
        }
        // Text outside the visible page box (printer slugs, crop notes, text pushed off
        // the CropBox) is not on the page anyone sees (achado 037, page 7). Generated
        // chars follow their neighbours.
        let (cx, cy) = (bbox.center_x(), (bbox.top + bbox.bottom) / 2.0);
        if !generated && !fr.contains(cx, cy, OUTSIDE_SLACK) {
            continue;
        }
        let ink = c
            .tight_bounds()
            .ok()
            .map(|t| {
                fr.rect(
                    t.left().value,
                    t.bottom().value,
                    t.right().value,
                    t.top().value,
                )
            })
            .filter(|t| {
                [t.left, t.top, t.right, t.bottom]
                    .iter()
                    .all(|v| v.is_finite())
            });
        // Generated characters (PDFium's inferred spaces and "\r\n") often have a
        // degenerate box; they only matter as separators, so keep them regardless.
        // The baseline is the origin's distance across the reading direction: for upright
        // glyphs the display y of the origin.
        let baseline = match (c.origin_x(), c.origin_y()) {
            (Ok(x), Ok(y)) if x.value.is_finite() && y.value.is_finite() => {
                fr.point(x.value, y.value).1
            }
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
        // PDFium's hyphen flag is only asked for hyphen-like chars. An error counts as
        // "yes" for U+0002, which PDFium emits for nothing but line-end hyphens.
        let (ch, kind) = classify(ch, || c.is_hyphen().unwrap_or(ch == '\u{2}'));
        let mut source = signals.as_ref().map(|s| s.source(i)).unwrap_or_default();
        source.figure = signals.as_ref().and_then(|s| s.form_of(i)).and_then(|t| {
            let rect = figures.get(t as usize).copied().flatten()?;
            Some(Figure { object: t, rect })
        });
        // Generated chars have no text object (the call fails): visible by default.
        source.invisible = matches!(
            c.render_mode(),
            Ok(PdfPageTextRenderMode::Invisible | PdfPageTextRenderMode::InvisibleClipping)
        );
        out.extend(split_ligature(Char {
            ch,
            bbox,
            ink,
            baseline,
            size,
            font,
            style,
            generated,
            kind,
            source,
            direction,
        }));
    }
    out
}

/// How far (points) a glyph's centre may lie outside the visible page box and still be
/// kept: page boxes and glyph boxes are both rounded by producers. Absolute, not in em:
/// it compares two page-level boxes. The text this drops in the corpus lies 42 pt or more
/// outside (achado 037, page 7).
pub const OUTSIDE_SLACK: f32 = 1.0;

/// The page's display frame (achado 037): PDFium's page box (CropBox clipped to the
/// MediaBox, what `FPDF_GetPageBoundingBox` returns despite its name) and `/Rotate`.
/// Falls back to the MediaBox, then to an upright box of the page's display size.
pub fn page_frame(page: &PdfPage) -> Frame {
    let rotation = match page.rotation() {
        Ok(PdfPageRenderRotation::Degrees90) => 90,
        Ok(PdfPageRenderRotation::Degrees180) => 180,
        Ok(PdfPageRenderRotation::Degrees270) => 270,
        _ => 0,
    };
    let b = page.boundaries();
    let boxed = b.bounding().or_else(|_| b.media()).ok().map(|bx| {
        let r = bx.bounds;
        Frame::new(
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
            rotation,
        )
    });
    match boxed {
        Some(f) if f.width() > 0.0 && f.height() > 0.0 => f,
        _ => Frame::upright(page.width().value, page.height().value),
    }
}

/// Character kind and normalized character (achado 003, findings 1 and 3).
///
/// - U+0002 flagged by `FPDFText_IsHyphen` is PDFium's line-end hyphen: it becomes `-`
///   with [`CharKind::LineEndHyphen`]. It is never deleted here: it is a real compound
///   hyphen in 4 of 5 Chrome cases and in 3 to 7 cases per hyphenating producer.
/// - A `-`, U+2010 or U+00AD that PDFium flags as a line-end hyphen is the same thing.
/// - Any other U+00AD is [`CharKind::SoftHyphen`] (Typst leaves the author's unused ones).
///
/// A U+0002 that PDFium does not flag is left alone (a control char: a word separator).
/// `is_hyphen` is only called for hyphen-like chars.
pub fn classify(ch: char, is_hyphen: impl FnOnce() -> bool) -> (char, CharKind) {
    if !matches!(ch, '\u{2}' | '-' | '\u{2010}' | '\u{AD}') {
        return (ch, CharKind::Text);
    }
    if is_hyphen() {
        ('-', CharKind::LineEndHyphen)
    } else if ch == '\u{AD}' {
        (ch, CharKind::SoftHyphen)
    } else {
        (ch, CharKind::Text)
    }
}

/// Letters of a Latin presentation-form ligature (U+FB00–U+FB06, their NFKC forms).
pub fn ligature_letters(ch: char) -> Option<&'static str> {
    Some(match ch {
        '\u{FB00}' => "ff",
        '\u{FB01}' => "fi",
        '\u{FB02}' => "fl",
        '\u{FB03}' => "ffi",
        '\u{FB04}' => "ffl",
        '\u{FB05}' | '\u{FB06}' => "st",
        _ => return None,
    })
}

/// Replaces a presentation-form ligature by one char per letter, splitting its box into
/// equal parts with the same baseline. No corpus PDF reaches this (PDFium applies
/// Chrome's ActualText, and the other producers map ligatures 1→n in ToUnicode, achado
/// 003 finding 4), but other PDFs can. Splitting, rather than one char with two letters,
/// keeps `Char::ch` a single char and mirrors what PDFium itself does with Chrome's
/// ActualText ligatures (`f` 324.18–326.47, `i` 326.47–328.76): adjacent boxes and zero
/// gap, so the letters stay in one word.
pub fn split_ligature(c: Char) -> Vec<Char> {
    let Some(letters) = ligature_letters(c.ch) else {
        return vec![c];
    };
    let n = letters.chars().count() as f32;
    let w = c.bbox.width() / n;
    letters
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            let left = c.bbox.left + w * i as f32;
            Char {
                ch,
                bbox: Rect::new(left, c.bbox.top, left + w, c.bbox.bottom),
                ..c.clone()
            }
        })
        .collect()
}

/// Marked-content signals of one page object (flattened depth-first).
#[derive(Clone, Debug, Default, PartialEq)]
struct ObjSignals {
    mcid: Option<i32>,
    actual_text: Option<String>,
    artifact: Option<Artifact>,
    /// Some text-page char comes from this object.
    has_chars: bool,
}

/// Everything extraction reads from the raw handle for one page, as plain data, so the
/// logic is testable without PDFium.
#[derive(Clone, Debug, Default)]
pub struct PageSignals {
    /// Flat object index of each raw text-page char.
    char_obj: Vec<Option<u32>>,
    objects: Vec<ObjSignals>,
    /// MCID -> ActualText of the structure element that owns it (or of its nearest
    /// ancestor with one). LibreOffice tagged: 99 `Span`s with U+00AD (achado 007, finding 4).
    struct_actual: BTreeMap<i32, String>,
    /// MCID -> level of the nearest `H1`..`H6` ancestor element.
    struct_heading: BTreeMap<i32, u8>,
    /// MCID -> number of `BlockQuote` elements above it (achado 025).
    struct_quote: BTreeMap<i32, u8>,
    /// MCIDs inside a `Note` / `FENote` element.
    struct_note: BTreeSet<i32>,
    /// MCID -> table cell that owns it (achado 029).
    struct_cell: BTreeMap<i32, TagCell>,
    /// Top-level object index of the form XObject each raw char is drawn in (None
    /// outside forms).
    char_form: Vec<Option<u32>>,
}

impl PageSignals {
    /// `marks`: [`RawPage::object_marks`]; `char_paths`: [`RawPage::char_objects`];
    /// `tree`: [`RawPage::structure`].
    pub fn new(marks: &[ObjMarks], char_paths: &[Option<Vec<usize>>], tree: &[Elem]) -> Self {
        let mut objects = Vec::new();
        let mut index = BTreeMap::new();
        for (i, m) in marks.iter().enumerate() {
            flatten(m, vec![i], &[], &mut objects, &mut index, 0);
        }
        let char_obj: Vec<Option<u32>> = char_paths
            .iter()
            .map(|p| p.as_ref().and_then(|p| index.get(p).copied()))
            .collect();
        for o in char_obj.iter().flatten() {
            if let Some(obj) = objects.get_mut(*o as usize) {
                obj.has_chars = true;
            }
        }
        let char_form = char_paths
            .iter()
            .map(|p| match p.as_deref() {
                Some([top, _, ..]) => u32::try_from(*top).ok(),
                _ => None,
            })
            .collect();
        let mut struct_actual = BTreeMap::new();
        for e in tree {
            collect_struct_actual(e, None, &mut struct_actual, 0);
        }
        let mut struct_heading = BTreeMap::new();
        for e in tree {
            collect_struct_heading(e, None, &mut struct_heading, 0);
        }
        let mut struct_quote = BTreeMap::new();
        for e in tree {
            collect_struct_quote(e, 0, &mut struct_quote, 0);
        }
        let mut struct_note = BTreeSet::new();
        for e in tree {
            collect_struct_note(e, false, &mut struct_note, 0);
        }
        let mut claims = BTreeMap::new();
        let mut tables = 0;
        for e in tree {
            collect_struct_cells(e, &mut tables, &mut claims, &mut Vec::new(), 0);
        }
        let mut others = Vec::new();
        for e in tree {
            other_mcids(e, &mut others, 0);
        }
        let struct_cell = resolve_claims(claims, &others);
        PageSignals {
            char_obj,
            objects,
            struct_actual,
            struct_heading,
            struct_quote,
            struct_note,
            struct_cell,
            char_form,
        }
    }

    /// Top-level index of the form XObject raw char `i` is drawn in.
    pub fn form_of(&self, i: usize) -> Option<u32> {
        self.char_form.get(i).copied().flatten()
    }

    pub fn char_count(&self) -> usize {
        self.char_obj.len()
    }

    /// Signals of raw text-page char `i`.
    pub fn source(&self, i: usize) -> CharSource {
        let Some(o) = self.char_obj.get(i).copied().flatten() else {
            return CharSource::default();
        };
        let Some(obj) = self.objects.get(o as usize) else {
            return CharSource::default();
        };
        // First char of its object: the previous raw char comes from another object
        // (generated chars have none, so a generated space before it also counts).
        let first = i == 0 || self.char_obj.get(i - 1).copied().flatten() != Some(o);
        let hidden_text_before = if first && o > 0 {
            self.objects
                .get(o as usize - 1)
                .filter(|p| !p.has_chars)
                .and_then(|p| p.actual_text.clone())
        } else {
            None
        };
        CharSource {
            object: Some(o),
            mcid: obj.mcid,
            actual_text: obj.actual_text.clone(),
            struct_actual_text: obj.mcid.and_then(|m| self.struct_actual.get(&m).cloned()),
            struct_heading: obj.mcid.and_then(|m| self.struct_heading.get(&m).copied()),
            struct_quote: obj
                .mcid
                .and_then(|m| self.struct_quote.get(&m).copied())
                .unwrap_or(0),
            struct_note: obj.mcid.is_some_and(|m| self.struct_note.contains(&m)),
            struct_cell: obj.mcid.and_then(|m| self.struct_cell.get(&m).copied()),
            artifact: obj.artifact.clone(),
            hidden_text_before,
            figure: None,
            invisible: false,
        }
    }
}

const MAX_DEPTH: usize = 64;

/// Depth-first, pre-order: each object, then the children of a form XObject. Children
/// inherit their ancestors' marks (outermost first), so "innermost" looks at the child's
/// own marks before the form's.
fn flatten<'m>(
    m: &'m ObjMarks,
    path: Vec<usize>,
    outer: &[&'m Mark],
    objects: &mut Vec<ObjSignals>,
    index: &mut BTreeMap<Vec<usize>, u32>,
    depth: usize,
) {
    let Ok(flat) = u32::try_from(objects.len()) else {
        return;
    };
    let mut chain: Vec<&Mark> = outer.to_vec();
    chain.extend(m.marks.iter());
    objects.push(obj_signals(&chain));
    if depth < MAX_DEPTH {
        for (j, child) in m.children.iter().enumerate() {
            let mut p = path.clone();
            p.push(j);
            flatten(child, p, &chain, objects, index, depth + 1);
        }
    }
    index.insert(path, flat);
}

fn obj_signals(chain: &[&Mark]) -> ObjSignals {
    let mcid = chain.iter().rev().find_map(|m| match m.get("MCID") {
        Some(MarkValue::Int(v)) => Some(*v),
        _ => None,
    });
    let actual_text = chain
        .iter()
        .rev()
        .find_map(|m| m.str_param("ActualText"))
        .map(str::to_string);
    let artifact = chain
        .iter()
        .rev()
        .find(|m| m.name == "Artifact")
        .map(|m| Artifact {
            // Always None with PDFium chromium/8179, which cannot read name values
            // (achado 007, finding 1); kept for a PDFium that can, or a string Subtype.
            subtype: match m.get("Subtype") {
                Some(MarkValue::Name(s) | MarkValue::Str(s)) => Some(s.clone()),
                _ => None,
            },
            has_params: !m.params.is_empty(),
            pagination: m.get("Subtype").is_some()
                || matches!(m.get("Type"), Some(MarkValue::Name(t)) if t == "Pagination"),
        });
    ObjSignals {
        mcid,
        actual_text,
        artifact,
        has_chars: false,
    }
}

/// MCID -> ActualText, the innermost element with an ActualText winning (by the standard
/// it replaces the whole subtree's content, so an inherited one still covers the MCID).
fn collect_struct_actual(
    e: &Elem,
    inherited: Option<&str>,
    out: &mut BTreeMap<i32, String>,
    depth: usize,
) {
    let at = e.actual_text.as_deref().or(inherited);
    if let Some(at) = at {
        for m in &e.mcids {
            out.entry(*m).or_insert_with(|| at.to_string());
        }
    }
    if depth < MAX_DEPTH {
        for c in &e.children {
            collect_struct_actual(c, at, out, depth + 1);
        }
    }
}

/// MCID -> heading level of the nearest `H1`..`H6` element at or above it. Only the
/// standard names are read (no RoleMap): a custom role is simply not a heading.
fn collect_struct_heading(
    e: &Elem,
    inherited: Option<u8>,
    out: &mut BTreeMap<i32, u8>,
    depth: usize,
) {
    let own = e
        .kind
        .strip_prefix('H')
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (1..=6).contains(n));
    let level = own.or(inherited);
    if let Some(l) = level {
        for m in &e.mcids {
            out.entry(*m).or_insert(l);
        }
    }
    if depth < MAX_DEPTH {
        for c in &e.children {
            collect_struct_heading(c, level, out, depth + 1);
        }
    }
}

/// MCID -> number of `BlockQuote` elements at or above it. Chrome and Typst nest them
/// like the source (a quote inside a quote is depth 2); LibreOffice tagged writes one
/// flat `BlockQuote` per paragraph, so its depth is 1 at most (achado 025). Only the
/// standard name is read (no RoleMap).
fn collect_struct_quote(e: &Elem, inherited: u8, out: &mut BTreeMap<i32, u8>, depth: usize) {
    let own = inherited.saturating_add(u8::from(e.kind == "BlockQuote"));
    if own > 0 {
        for m in &e.mcids {
            out.entry(*m).or_insert(own);
        }
    }
    if depth < MAX_DEPTH {
        for c in &e.children {
            collect_struct_quote(c, own, out, depth + 1);
        }
    }
}

/// MCID -> table cell, for every `Table` element at or below `e` (achado 029). Rows are
/// the `TR` children of the table, directly or through `THead`/`TBody`/`TFoot` (Typst);
/// cells are the `TH`/`TD` children of a row. Everything below a cell belongs to it,
/// except a nested table, whose cells win for their own MCIDs (it is collected first).
/// Standard names only (no RoleMap), like the headings.
fn collect_struct_cells(
    e: &Elem,
    tables: &mut u32,
    out: &mut BTreeMap<i32, Vec<TagCell>>,
    all: &mut Vec<TagCell>,
    depth: usize,
) {
    if depth >= MAX_DEPTH {
        return;
    }
    if e.kind != "Table" {
        for c in &e.children {
            collect_struct_cells(c, tables, out, all, depth + 1);
        }
        return;
    }
    let table = *tables;
    *tables = tables.saturating_add(1);
    let mut rows: Vec<(&Elem, bool)> = Vec::new();
    for c in &e.children {
        match c.kind.as_str() {
            "TR" => rows.push((c, false)),
            "THead" | "TBody" | "TFoot" => rows.extend(
                c.children
                    .iter()
                    .filter(|r| r.kind == "TR")
                    .map(|r| (r, c.kind == "THead")),
            ),
            // Caption and anything else: may hold a nested table, never a cell.
            _ => collect_struct_cells(c, tables, out, all, depth + 1),
        }
    }
    for (ri, (row, head)) in rows.iter().enumerate() {
        let cells = row
            .children
            .iter()
            .filter(|c| matches!(c.kind.as_str(), "TH" | "TD"));
        for (ci, cell) in cells.enumerate() {
            // Nested tables first, so their cells keep their MCIDs.
            for c in &cell.children {
                collect_struct_cells(c, tables, out, all, depth + 3);
            }
            let tc = TagCell {
                table,
                row: u32::try_from(ri).unwrap_or(u32::MAX),
                cell: u32::try_from(ci).unwrap_or(u32::MAX),
                col_span: span(cell.num_attr("Table", "ColSpan")),
                row_span: span(cell.num_attr("Table", "RowSpan")),
                header: *head || cell.kind == "TH",
            };
            all.push(tc);
            let mut mcids = Vec::new();
            subtree_mcids(cell, &mut mcids, 0);
            for m in mcids {
                let claims = out.entry(m).or_default();
                if !claims.contains(&tc) {
                    claims.push(tc);
                }
            }
        }
    }
}

/// One cell per MCID from the cells that list it, and the own MCIDs of every element
/// outside the cells (`others`).
///
/// PDFium puts an element in a page's tree when any of its marked-content kids is on the
/// page, and then lists *all* its kids, those on other pages too (achado 043). Chrome
/// repeats a `thead` on every page: its cells hold one MCID per page (`mcid=15,8`), and
/// the 15 of page 1 is, on page 2, the number of a body cell; on another page the same
/// number is a heading's. An MCID listed by one element is that element's. One listed by
/// several belongs to the claimant that has no MCID of its own to stand on (it is on this
/// page only through this one): an element that also has an MCID no one else lists is on
/// the page through that one, and its claim is the foreign page's. With no such single
/// claimant the MCID is dropped; when every claimant has an MCID of its own, the first cell
/// keeps it.
fn resolve_claims(
    claims: BTreeMap<i32, Vec<TagCell>>,
    others: &[Vec<i32>],
) -> BTreeMap<i32, TagCell> {
    // Listings per MCID: the cells, then the outside elements.
    let listed = |m: i32| -> usize {
        claims.get(&m).map_or(0, Vec::len) + others.iter().filter(|o| o.contains(&m)).count()
    };
    // Cells and outside elements that stand on an MCID of their own.
    let anchored_cell = |c: &TagCell| {
        claims
            .iter()
            .any(|(m, who)| who.contains(c) && listed(*m) == 1)
    };
    let anchored_other = |o: &Vec<i32>| o.iter().any(|m| listed(*m) == 1);
    let mut out = BTreeMap::new();
    for (m, who) in &claims {
        let bare_cells: Vec<&TagCell> = who.iter().filter(|c| !anchored_cell(c)).collect();
        let bare_others = others
            .iter()
            .filter(|o| o.contains(m) && !anchored_other(o))
            .count();
        match (listed(*m), bare_cells.as_slice(), bare_others) {
            // Listed once: its owner.
            (1, _, _) => {
                if let [only] = who.as_slice() {
                    out.insert(*m, *only);
                }
            }
            (_, [only], 0) => {
                out.insert(*m, **only);
            }
            // Every claimant stands on MCIDs of its own (a paragraph that runs over the page
            // break lists the MCIDs of both pages, LibreOffice tagged T9): nothing tells them
            // apart, and the first cell keeps it, as before achado 043.
            (_, [], 0) => {
                if let Some(first) = who.first() {
                    out.insert(*m, *first);
                }
            }
            _ => {}
        }
    }
    out
}

/// Own MCIDs of every element that is not inside a table cell: what can compete with a
/// cell for an MCID ([`resolve_claims`]).
fn other_mcids(e: &Elem, out: &mut Vec<Vec<i32>>, depth: usize) {
    if depth >= MAX_DEPTH {
        return;
    }
    if !e.mcids.is_empty() {
        out.push(e.mcids.iter().copied().filter(|m| *m >= 0).collect());
    }
    for c in &e.children {
        if matches!(c.kind.as_str(), "TH" | "TD") {
            continue; // its subtree is the cell's
        }
        other_mcids(c, out, depth + 1);
    }
}

/// Every cell of every `Table` in the tree, in tree order, including cells with no content
/// on the page (achado 043). Google Docs writes a `TD > P` with an empty text object for a
/// colour column; its MCID has no char, so no word carries the cell.
pub fn tag_cells(tree: &[Elem]) -> Vec<TagCell> {
    let (mut tables, mut all) = (0, Vec::new());
    for e in tree {
        collect_struct_cells(e, &mut tables, &mut BTreeMap::new(), &mut all, 0);
    }
    all
}

/// A `/ColSpan` or `/RowSpan` value: a positive integer, 1 otherwise. Capped, since a
/// huge span from a broken file would only make empty columns.
fn span(v: Option<f32>) -> u32 {
    const MAX_SPAN: f32 = 1000.0;
    match v {
        Some(f) if (1.0..=MAX_SPAN).contains(&f) && f.fract() == 0.0 => f as u32,
        _ => 1,
    }
}

/// Every MCID at or below `e` (negative entries are kids that are elements, not content).
fn subtree_mcids(e: &Elem, out: &mut Vec<i32>, depth: usize) {
    out.extend(e.mcids.iter().copied().filter(|m| *m >= 0));
    if depth < MAX_DEPTH {
        for c in &e.children {
            if c.kind != "Table" {
                subtree_mcids(c, out, depth + 1);
            }
        }
    }
}

/// MCIDs at or below a `Note` / `FENote` element (standard names only, like the
/// headings). Typst kitchen-sink: `Note` holds the footnote body and its `Lbl`.
fn collect_struct_note(e: &Elem, inside: bool, out: &mut BTreeSet<i32>, depth: usize) {
    let inside = inside || matches!(e.kind.as_str(), "Note" | "FENote");
    if inside {
        out.extend(e.mcids.iter().copied());
    }
    if depth < MAX_DEPTH {
        for c in &e.children {
            collect_struct_note(c, inside, out, depth + 1);
        }
    }
}

/// Bounding boxes of small, roughly square vector paths: candidates for list bullets
/// drawn as shapes instead of glyphs (Chrome draws `•`, `◦`, `▪` this way). The
/// grouping stage decides, relative to the font size of the line next to them, which
/// ones are really markers. Only top-level page objects are scanned (not form XObjects).
pub fn page_path_marks(page: &PdfPage, fr: &Frame) -> Vec<Rect> {
    // Absolute bounds, in points, wide enough for bullets of 6–20 pt text.
    const MIN_SIDE: f32 = 1.0;
    const MAX_SIDE: f32 = 12.0;
    let mut out = Vec::new();
    for obj in page.objects().iter() {
        if obj.object_type() != PdfPageObjectType::Path {
            continue;
        }
        let Ok(q) = obj.bounds() else { continue };
        let r = q.to_rect();
        let rect = fr.rect(
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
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

/// A form XObject covering at least this share of the page area is a page wrapper
/// (pdfTeX `\includepdf`, imposition tools), not a figure. Figures with text measured
/// in achado 012: 13 % (arXiv 2509.23299 p. 2), 18 % (Word diagram, 2509.09931 p. 2),
/// 34 % (USGS map, fs20243057 p. 1).
pub const FIGURE_MAX_PAGE_SHARE: f32 = 0.5;

/// For each top-level page object, its bounds (top-origin) when it is a form XObject
/// smaller than [`FIGURE_MAX_PAGE_SHARE`] of the page: a figure whose text labels must
/// not shape the page columns (achado 012, item 1). Indices match the raw handle's
/// (`FPDFPage_GetObject`), since both walk the same page object list.
pub fn figure_forms(page: &PdfPage, fr: &Frame) -> Vec<Option<Rect>> {
    let page_area = fr.width() * fr.height();
    page.objects()
        .iter()
        .map(|obj| {
            if obj.object_type() != PdfPageObjectType::XObjectForm {
                return None;
            }
            let r = obj.bounds().ok()?.to_rect();
            let rect = fr.rect(
                r.left().value,
                r.bottom().value,
                r.right().value,
                r.top().value,
            );
            let area = rect.width() * rect.height();
            (area.is_finite() && page_area > 0.0 && area < FIGURE_MAX_PAGE_SHARE * page_area)
                .then_some(rect)
        })
        .collect()
}

/// Thin horizontal vector paths (rules): at most `MAX_THICK` pt tall and at least
/// `MIN_LEN` pt long, top-level page objects only. Column detection uses the ones that
/// cross a gutter to cut it (booktabs rules of a `table*`, achado 012). Filled thin
/// rectangles count too: Word and LibreOffice draw table borders that way.
pub fn page_rules(page: &PdfPage, fr: &Frame) -> Vec<Rect> {
    // booktabs: 0.4–0.8 pt; a 3 pt bar is still a rule, a shaded box is not.
    const MAX_THICK: f32 = 3.0;
    const MIN_LEN: f32 = 20.0;
    let mut out = Vec::new();
    for obj in page.objects().iter() {
        if obj.object_type() != PdfPageObjectType::Path {
            continue;
        }
        let Ok(q) = obj.bounds() else { continue };
        let r = q.to_rect();
        let rect = fr.rect(
            r.left().value,
            r.bottom().value,
            r.right().value,
            r.top().value,
        );
        let (w, h) = (rect.width(), rect.height());
        if w.is_finite() && h.is_finite() && h <= MAX_THICK && w >= MIN_LEN {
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
/// Weight relative to the body does not help either: Chrome reports 610 for
/// `TimesNewRomanPS-ItalicMT` and 415 for `TimesNewRomanPS-BoldMT` (achado 022).
///
/// Besides the usual words, the style part of the name (after the last `-` or `,`) is
/// read for the codes of real fonts (achado 010): URW `Medi`/`MediItal`
/// (`NimbusRomNo9L-Medi`, weight 700), Adobe `It`/`BoldIt`/`Ital`/`Obl`, and the
/// Linux Libertine/Biolinum Type 1 codes after `T` (`TB` bold, `TI` italic with
/// ItalicAngle −12, `TBO` bold with ItalicAngle 0: the `O` is not oblique).
pub fn style_from_font(
    name: &str,
    force_bold: bool,
    italic_flag: bool,
    fixed_pitch: bool,
) -> Style {
    let lower = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    // Style part of `Family-Style` / `Family,Style`; empty without a separator.
    let token = lower.rfind(['-', ',']).map_or("", |i| &lower[i + 1..]);
    // `medium` is a different weight (500) in most families; only URW's `Medi` is bold.
    let urw_bold = token.starts_with("medi") && !token.starts_with("medium");
    let adobe_italic = token.ends_with("it") || token.contains("ital") || token.contains("obl");
    let libertine = ["linlibertine", "linbiolinum"]
        .iter()
        .find_map(|f| lower.strip_prefix(f))
        .and_then(|code| code.strip_prefix('t'))
        .filter(|code| code.len() <= 3 && code.chars().all(|c| c.is_ascii_alphabetic()));
    Style {
        bold: force_bold
            || urw_bold
            || libertine.is_some_and(|c| c.contains('b'))
            || has(&["bold", "black", "heavy", "semibold", "demibold"]),
        italic: italic_flag
            || adobe_italic
            || libertine.is_some_and(|c| c.contains('i'))
            || has(&["italic", "oblique", "slant"]),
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

/// Top-level page objects for figure detection ([`crate::figures`], achado 020): kind,
/// page bounds (top-origin), MCIDs and `/Artifact` from `marks` ([`RawPage::object_marks`],
/// same order; empty without the raw handle). For a form XObject, what it holds
/// (recursively) and the union of its descendants that have an area, mapped to the page
/// through the form matrices (PDFium reports form children in form space: the LaTeX chart's
/// labels sit 195 pt below the form) and clipped to the form's own bounds.
pub fn page_drawings(
    page: &PdfPage,
    marks: &[ObjMarks],
    fr: &Frame,
) -> Vec<crate::figures::Drawing> {
    use crate::figures::{Content, DrawKind, Drawing};
    let to_rect = |l: f32, b: f32, r: f32, t: f32| fr.rect(l, b, r, t);
    let mut out = Vec::new();
    for (i, obj) in page.objects().iter().enumerate() {
        let Ok(q) = obj.bounds() else { continue };
        let b = q.to_rect();
        let mut rect = to_rect(
            b.left().value,
            b.bottom().value,
            b.right().value,
            b.top().value,
        );
        let (kind, content) = match obj.object_type() {
            PdfPageObjectType::Path => (
                DrawKind::Path,
                Content {
                    paths: 1,
                    ..Content::default()
                },
            ),
            PdfPageObjectType::Image => (
                DrawKind::Image,
                Content {
                    images: 1,
                    ..Content::default()
                },
            ),
            PdfPageObjectType::Text => {
                if rect.width() <= 0.0 || rect.height() <= 0.0 {
                    continue;
                }
                (
                    DrawKind::Text,
                    Content {
                        texts: 1,
                        ..Content::default()
                    },
                )
            }
            PdfPageObjectType::XObjectForm => {
                let mut c = Content::default();
                let inner = form_content(&obj, &mut c, 0);
                if let Some([l, bo, r, t]) = inner {
                    let own = rect;
                    let x = to_rect(l, bo, r, t);
                    let clipped = Rect {
                        left: x.left.max(own.left),
                        top: x.top.max(own.top),
                        right: x.right.min(own.right),
                        bottom: x.bottom.min(own.bottom),
                    };
                    if clipped.width() > 0.0 && clipped.height() > 0.0 {
                        rect = clipped;
                    }
                }
                (DrawKind::Form, c)
            }
            _ => (DrawKind::Other, Content::default()),
        };
        let m = marks.get(i);
        let mut mcids = Vec::new();
        if let Some(m) = m {
            collect_mcids(m, &mut mcids, 0);
        }
        mcids.sort_unstable();
        mcids.dedup();
        out.push(Drawing {
            index: i,
            kind,
            rect,
            content,
            mcids,
            artifact: m.is_some_and(|m| m.marks.iter().any(|k| k.name == "Artifact")),
        });
    }
    out
}

fn collect_mcids(m: &ObjMarks, out: &mut Vec<i32>, depth: usize) {
    for k in &m.marks {
        if let Some(MarkValue::Int(v)) = k.get("MCID") {
            out.push(*v);
        }
    }
    if depth < MAX_DEPTH {
        for c in &m.children {
            collect_mcids(c, out, depth + 1);
        }
    }
}

/// Counts what a form holds and returns the union of its descendants with an area, in
/// the coordinate space the form itself is placed in (PDF user space, `[l, b, r, t]`).
fn form_content(
    obj: &PdfPageObject,
    c: &mut crate::figures::Content,
    depth: usize,
) -> Option<[f32; 4]> {
    let form = obj.as_x_object_form_object()?;
    let matrix = obj.matrix().ok();
    let mut acc: Option<[f32; 4]> = None;
    for child in form.iter() {
        let r = match child.object_type() {
            PdfPageObjectType::XObjectForm if depth < MAX_DEPTH => {
                form_content(&child, c, depth + 1)
            }
            t => {
                let Ok(q) = child.bounds() else { continue };
                let b = q.to_rect();
                let r = [
                    b.left().value,
                    b.bottom().value,
                    b.right().value,
                    b.top().value,
                ];
                let has_area = r[2] > r[0] && r[3] > r[1] && r.iter().all(|v| v.is_finite());
                match t {
                    PdfPageObjectType::Path => c.paths += 1,
                    PdfPageObjectType::Image => c.images += 1,
                    PdfPageObjectType::Text if has_area => c.texts += 1,
                    _ => {}
                }
                has_area.then_some(r)
            }
        };
        if let Some(r) = r {
            acc = Some(match acc {
                None => r,
                Some(a) => [
                    a[0].min(r[0]),
                    a[1].min(r[1]),
                    a[2].max(r[2]),
                    a[3].max(r[3]),
                ],
            });
        }
    }
    let [l, b, r, t] = acc?;
    let Some(m) = matrix else {
        return Some([l, b, r, t]);
    };
    let mut out = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for (x, y) in [(l, b), (l, t), (r, b), (r, t)] {
        let (px, py) = m.apply_to_points(PdfPoints::new(x), PdfPoints::new(y));
        out[0] = out[0].min(px.value);
        out[1] = out[1].min(py.value);
        out[2] = out[2].max(px.value);
        out[3] = out[3].max(py.value);
    }
    out.iter().all(|v| v.is_finite()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn math_letters_fold_only_where_the_style_is_not_meaning() {
        let fold = |s: &str| s.chars().map(fold_math_alnum).collect::<String>();
        assert_eq!(fold("𝑇𝑜𝑡𝑎𝑙 𝑑𝑒 𝑖𝑠𝑠𝑢𝑒𝑠"), "Total de issues");
        assert_eq!(fold("𝑓𝑒𝑐ℎ𝑎𝑑𝑎𝑠"), "fechadas"); // italic h is U+210E
        assert_eq!(fold("𝐀𝐳 𝑨𝒛 𝖠𝗓 𝗔𝘇 𝘈𝘻 𝘼𝙯 𝙰𝚣"), "Az Az Az Az Az Az Az");
        assert_eq!(fold("𝛂𝛀 𝜋 𝜕 𝚹 𝜍"), "αΩ π ∂ ϴ ς");
        assert_eq!(fold("𝟎𝟗 𝟢 𝟬 𝟶 𝚤𝚥"), "09 0 0 0 ıȷ");
        // Kept: script, fraktur, double-struck letters and digits, and plain text.
        assert_eq!(fold("𝒜 𝔤 𝔸 𝟙 ℝ ﬁ ²"), "𝒜 𝔤 𝔸 𝟙 ℝ ﬁ ²");
    }

    #[test]
    fn surrogate_pairs_become_one_char() {
        // Mathematical italic capital T (Google Docs equations) and an emoji.
        assert_eq!(combine_surrogates(0xD835, 0xDC47), Some('𝑇'));
        assert_eq!(combine_surrogates(0xD83D, 0xDE00), Some('😀'));
        // A lone or reversed half is not a char.
        assert_eq!(combine_surrogates(0xD835, 0x0041), None);
        assert_eq!(combine_surrogates(0xDC47, 0xD835), None);
        assert_eq!(combine_surrogates(0x0041, 0xDC47), None);
    }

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

    #[test]
    fn style_codes_of_real_fonts() {
        let st = |n: &str| style_from_font(n, false, false, false);
        let (b, i) = (|s: Style| s.bold, |s: Style| s.italic);
        // achado 010: URW and Linux Libertine codes without "Bold" in the name.
        assert!(b(st("NimbusRomNo9L-Medi")) && !i(st("NimbusRomNo9L-Medi")));
        let s = st("NimbusRomNo9L-MediItal");
        assert!(s.bold && s.italic);
        assert_eq!(st("NimbusRomNo9L-Regu"), Style::default());
        assert!(i(st("NimbusRomNo9L-ReguItal")) && !b(st("NimbusRomNo9L-ReguItal")));
        assert!(b(st("LinLibertineTB")) && !i(st("LinLibertineTB")));
        assert!(i(st("LinLibertineTI")) && !b(st("LinLibertineTI")));
        assert!(b(st("LinBiolinumTBO")) && !i(st("LinBiolinumTBO")));
        let s = st("LinLibertineTBI");
        assert!(s.bold && s.italic);
        assert_eq!(st("LinLibertineT"), Style::default());
        assert_eq!(st("LinBiolinumT"), Style::default());
        assert!(i(st("MinionPro-It")) && i(st("MinionPro-BoldIt")) && b(st("MinionPro-BoldIt")));
        assert!(i(st("Helvetica-Oblique")) && i(st("Helvetica-BoldObl")));
        // Not bold: Medium is another weight; names that merely end in letters.
        assert_eq!(st("Roboto-Medium"), Style::default());
        assert_eq!(st("Univers-Condensed"), Style::default());
        assert_eq!(st("Calibri"), Style::default());
        assert_eq!(st("Arial-Light"), Style::default());
    }

    #[test]
    fn hyphens_are_classified_not_deleted() {
        assert_eq!(classify('\u{2}', || true), ('-', CharKind::LineEndHyphen));
        // A U+0002 PDFium does not flag stays a control char (a word separator).
        assert_eq!(classify('\u{2}', || false), ('\u{2}', CharKind::Text));
        assert_eq!(
            classify('\u{AD}', || false),
            ('\u{AD}', CharKind::SoftHyphen)
        );
        assert_eq!(classify('\u{AD}', || true), ('-', CharKind::LineEndHyphen));
        assert_eq!(classify('-', || false), ('-', CharKind::Text));
        // PDFium is not even asked for ordinary letters.
        assert_eq!(classify('a', || panic!("asked")), ('a', CharKind::Text));
    }

    fn letter(ch: char, left: f32, right: f32) -> Char {
        Char {
            ch,
            bbox: Rect::new(left, 90.0, right, 102.0),
            ink: None,
            baseline: 100.0,
            size: 10.0,
            font: "Serif".into(),
            style: Style::default(),
            generated: false,
            kind: CharKind::Text,
            source: CharSource {
                object: Some(3),
                ..Default::default()
            },
            direction: Default::default(),
        }
    }

    #[test]
    fn ligatures_split_into_adjacent_letters() {
        let parts = split_ligature(letter('\u{FB03}', 10.0, 25.0));
        let text: String = parts.iter().map(|c| c.ch).collect();
        assert_eq!(text, "ffi");
        let edges: Vec<(f32, f32)> = parts.iter().map(|c| (c.bbox.left, c.bbox.right)).collect();
        assert_eq!(edges, [(10.0, 15.0), (15.0, 20.0), (20.0, 25.0)]);
        assert!(
            parts
                .iter()
                .all(|c| c.baseline == 100.0 && c.source.object == Some(3))
        );
        assert_eq!(split_ligature(letter('f', 0.0, 3.0)).len(), 1);
        for (lig, s) in [('\u{FB00}', "ff"), ('\u{FB01}', "fi"), ('\u{FB02}', "fl")] {
            assert_eq!(ligature_letters(lig), Some(s));
        }
        assert_eq!(ligature_letters('\u{FB06}'), Some("st"));
        assert_eq!(ligature_letters('\u{FB07}'), None);
        // The split letters form one word.
        let mut chars = vec![letter('o', 5.0, 10.0)];
        chars.extend(split_ligature(letter('\u{FB01}', 10.0, 16.0)));
        chars.push(letter('m', 16.0, 22.0));
        let words = crate::layout::group::words(&chars);
        assert_eq!(words.len(), 1);
        assert_eq!(words[0].text, "ofim");
    }

    fn mark(name: &str, params: &[(&str, MarkValue)]) -> Mark {
        Mark {
            name: name.into(),
            params: params
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect(),
        }
    }

    fn obj(marks: Vec<Mark>) -> ObjMarks {
        ObjMarks {
            marks,
            children: Vec::new(),
        }
    }

    fn elem(kind: &str, actual: Option<&str>, mcids: Vec<i32>, children: Vec<Elem>) -> Elem {
        Elem {
            kind: kind.into(),
            alt: None,
            actual_text: actual.map(String::from),
            expansion: None,
            mcids,
            children,
            attrs: Vec::new(),
        }
    }

    #[test]
    fn page_signals_follow_achado_007() {
        let str_ = |s: &str| MarkValue::Str(s.into());
        let marks = vec![
            // 0: Typst line "sa", MCID 60.
            obj(vec![mark("Span", &[("MCID", MarkValue::Int(60))])]),
            // 1: Typst real hyphen: Span(MCID) > Span(ActualText="-").
            obj(vec![
                mark("Span", &[("MCID", MarkValue::Int(60))]),
                mark("Span", &[("ActualText", str_("-"))]),
            ]),
            // 2: the repeated hyphen, which yields no chars.
            obj(vec![mark("Span", &[("ActualText", str_("-"))])]),
            // 3: next line "gem"; MCID 61 is a structure Span with ActualText U+00AD.
            obj(vec![mark("Span", &[("MCID", MarkValue::Int(61))])]),
            // 4: a pagination artifact (PDFium returns its name values as unreadable).
            obj(vec![mark(
                "Artifact",
                &[("Subtype", MarkValue::Other("name"))],
            )]),
            // 5: a form XObject whose child 0 inherits the form's MCID.
            ObjMarks {
                marks: vec![mark("P", &[("MCID", MarkValue::Int(7))])],
                children: vec![obj(vec![mark("Span", &[("ActualText", str_("fi"))])])],
            },
        ];
        let paths = vec![
            Some(vec![0]),
            Some(vec![0]),
            Some(vec![1]),
            None, // generated "\r\n"
            Some(vec![3]),
            Some(vec![3]),
            Some(vec![4]),
            Some(vec![5, 0]),
            Some(vec![9]), // unknown object: no signals
        ];
        let tree = vec![elem(
            "P",
            None,
            vec![60],
            vec![elem("Span", Some("\u{AD}"), vec![61], Vec::new())],
        )];
        let s = PageSignals::new(&marks, &paths, &tree);
        assert_eq!(s.char_count(), 9);
        assert_eq!(s.struct_actual.get(&61).map(String::as_str), Some("\u{AD}"));
        assert!(!s.struct_actual.contains_key(&60));

        let hyphen = s.source(2);
        assert_eq!(hyphen.object, Some(1));
        assert_eq!(hyphen.mcid, Some(60));
        assert_eq!(hyphen.actual_text.as_deref(), Some("-"));
        // Object 0 has chars, so nothing is hidden before the hyphen.
        assert_eq!(hyphen.hidden_text_before, None);

        assert_eq!(s.source(3), CharSource::default());
        let g = s.source(4);
        assert_eq!(g.hidden_text_before.as_deref(), Some("-"));
        assert_eq!(g.struct_actual_text.as_deref(), Some("\u{AD}"));
        // Only the first char of an object carries it.
        assert_eq!(s.source(5).hidden_text_before, None);

        let a = s.source(6).artifact.expect("artifact");
        assert_eq!((a.subtype, a.has_params, a.pagination), (None, true, true));

        let child = s.source(7);
        // Flat index: objects 0..=5 are 0..=5, the form's child is 6.
        assert_eq!(child.object, Some(6));
        assert_eq!(child.mcid, Some(7));
        assert_eq!(child.actual_text.as_deref(), Some("fi"));

        assert_eq!(s.source(8), CharSource::default());
        assert_eq!(s.source(99), CharSource::default());
    }

    #[test]
    fn table_cells_follow_the_tree() {
        use crate::tags::Attr;
        let span = |k: &str, v: f32| Attr {
            owner: Some("Table".into()),
            key: k.into(),
            value: MarkValue::Num(v),
        };
        let cell = |kind: &str, m: i32, attrs: Vec<Attr>| {
            let mut e = elem(kind, None, vec![], vec![elem("P", None, vec![m], vec![])]);
            e.attrs = attrs;
            e
        };
        // Typst-like: THead/TBody; a row-spanning TH and a column-spanning TD; a caption
        // child that is no cell; a broken span value.
        let tree = vec![elem(
            "Table",
            None,
            vec![],
            vec![
                elem("Caption", None, vec![1], vec![]),
                elem(
                    "THead",
                    None,
                    vec![],
                    vec![elem(
                        "TR",
                        None,
                        vec![],
                        vec![
                            cell("TH", 2, vec![span("RowSpan", 2.0)]),
                            cell("TH", 3, vec![span("ColSpan", 2.5)]),
                        ],
                    )],
                ),
                elem(
                    "TBody",
                    None,
                    vec![],
                    vec![elem(
                        "TR",
                        None,
                        vec![],
                        vec![cell("TD", 4, vec![span("ColSpan", 2.0)])],
                    )],
                ),
            ],
        )];
        let s = PageSignals::new(&[], &[], &tree);
        assert!(!s.struct_cell.contains_key(&1));
        let c = |m: i32| s.struct_cell[&m];
        assert_eq!(
            (c(2).row, c(2).cell, c(2).row_span, c(2).header),
            (0, 0, 2, true)
        );
        assert_eq!((c(3).row, c(3).cell, c(3).col_span), (0, 1, 1));
        assert_eq!(
            (c(4).row, c(4).cell, c(4).col_span, c(4).header),
            (1, 0, 2, false)
        );
        assert_eq!(c(4).table, 0);
    }

    /// Chrome repeats a `thead` on every page and PDFium lists all the header's MCIDs, those
    /// of the other page too (achado 043): the header cell of page 2 holds 15 (page 1's
    /// number) and 8 (its own); on page 2, 15 is the number of a body cell, and on another
    /// page 8 could be a heading's.
    #[test]
    fn mcids_listed_for_other_pages_go_to_the_element_on_this_page() {
        let cell = |kind: &str, ms: Vec<i32>| {
            elem(
                kind,
                None,
                vec![],
                vec![elem(
                    "P",
                    None,
                    vec![],
                    vec![elem("NonStruct", None, ms, vec![])],
                )],
            )
        };
        let row = |cells: Vec<Elem>| elem("TR", None, vec![], cells);
        let tree = vec![
            // A heading outside the table whose MCID 11 the header also lists.
            elem(
                "H1",
                None,
                vec![],
                vec![elem("NonStruct", None, vec![11], vec![])],
            ),
            elem(
                "Table",
                None,
                vec![],
                vec![
                    row(vec![cell("TH", vec![15, 8]), cell("TH", vec![16, 11])]),
                    row(vec![cell("TD", vec![15]), cell("TD", vec![17])]),
                ],
            ),
        ];
        let s = PageSignals::new(&[], &[], &tree);
        let at = |m: i32| s.struct_cell.get(&m).map(|c| (c.row, c.cell));
        // 8: only the header lists it. 15: the body cell has nothing else to stand on.
        assert_eq!(at(8), Some((0, 0)));
        assert_eq!(at(15), Some((1, 0)));
        // 11: the heading (outside any cell) has nothing else; the header cell has 16.
        assert_eq!(at(11), None);
        assert_eq!(at(16), Some((0, 1)));
        assert_eq!(at(17), Some((1, 1)));
        // All four cells are listed, empty or not.
        assert_eq!(tag_cells(&tree).len(), 4);
    }
}
