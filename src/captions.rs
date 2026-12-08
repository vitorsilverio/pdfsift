//! Figure captions (achado 018): for each image on a page, the text block(s) that
//! caption it, found geometrically. Pure: works on [`Page`] blocks and image bounds,
//! so the Markdown stage can use the caption as the image's alt text and drop it from
//! the paragraphs (no duplicated text).
//!
//! Measured on the corpus (achados 015 and 018; gaps from the image's bottom edge to
//! the caption block's loose top, in em of the caption's size):
//! - below the image in 18/19 captions, 0.23–1.47 em; beside it in 1/19 (USGS Fig. 1,
//!   left of the map, bottom-aligned); none above (tables have theirs above);
//! - 11/19 start with a label (`Figura 1:`, `Fig. 1.`, `Figure 2.`); the unlabelled
//!   ones (Chrome, LibreOffice via pandoc) sit 0.23–0.55 em under the image, closer
//!   than the next paragraph (0.90–1.03 em) or in italic;
//! - USGS cuts a caption into blocks: the bold `Figure 2.` label, the rest of its line,
//!   and the following lines (0.02 em below).

use crate::layout::group::{BASELINE_TOL, SIZE_TOL};
use crate::layout::{Block, Page, Rect};

/// Largest gap below the image for a labelled caption. Corpus: 0.23–1.47 em (ACM's
/// 1.47 the largest; achado 015 measured 1.49 em between ink boxes). Headings after
/// an image start 1.05–1.55 em below, but they are never captions (not eligible).
pub const MAX_GAP_LABELLED: f32 = 2.0;
/// Largest gap below the image for an unlabelled caption. Corpus: Chrome 0.23,
/// LibreOffice 0.55 em; the nearest non-caption text below an image is a heading at
/// 1.05 em (images document, ornaments).
pub const MAX_GAP_UNLABELLED: f32 = 0.75;
/// An unlabelled caption hugs its image: the block after it is at least this many
/// times farther (Chrome: 1.03 / 0.23 = 4.5×). LibreOffice's 0.90 / 0.55 = 1.6× fails
/// this, but its captions are italic.
pub const UNLABELLED_ISOLATION: f32 = 2.0;
/// Unlabelled captions have at most this many lines (corpus: 1). A longer block right
/// under an image is more likely the text that follows it.
pub const MAX_UNLABELLED_LINES: usize = 3;
/// An unlabelled caption needs a figure-sized image: icons kept by the decorative
/// filter measure 0.8–1.2 em (achado 019) and the paragraph under them is body text,
/// not a caption (LibreOffice `images`: the paragraph after the icon was taken).
pub const MIN_UNLABELLED_IMAGE: f32 = 3.0;
/// A caption's loose box may start this far above the image's bottom edge (boxes
/// include the ascent). Text further up is inside the figure. Corpus minimum gap: 0.23.
pub const OVERLAP_TOL: f32 = 0.25;
/// Blocks that continue a caption: the next one starts at most this far below it
/// (USGS: 0.02 em). The paragraph after a caption starts 0.80–1.03 em below.
pub const CONTINUATION_GAP: f32 = 0.4;
/// The rest of a caption's first line, cut off as its own block (USGS: the bold
/// `Figure 2.` and the regular text are 1.0 em apart).
pub const SAME_ROW_GAP: f32 = 2.0;
/// Beside the image: the caption's right (left) edge comes this close to the image's
/// left (right) edge, and its bottom is this close to the image's bottom. USGS Fig. 1:
/// the caption overlaps the map form's white margin, bottom 1.2 em above the map's.
pub const BESIDE_GAP: f32 = 2.0;
pub const BESIDE_BOTTOM_TOL: f32 = 2.0;
/// An `/Alt` adds nothing to a caption when this share of its words is in the caption.
/// Corpus: equal (Chrome, Typst kitchen-sink: 1.0), caption without the label (USGS
/// Fig. 2 and 3: 1.0), paraphrase (USGS Fig. 1: 10/12 = 0.83); the real descriptions
/// of the images document share 0.14 and 0.27 with their caption.
pub const REDUNDANT_SHARE: f32 = 0.75;

/// Caption labels seen in the corpus (Portuguese and English), lowercase.
const LABELS: &[&str] = &["figura", "figure", "fig."];

/// The caption of one image: block indices in reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub blocks: Vec<usize>,
    /// Starts with a `Figure N` label.
    pub labelled: bool,
}

/// The caption of each image, in the order given. `alts` are the images' `/Alt` texts
/// (may be empty), `eligible` says which blocks may be captions (paragraphs: not
/// headings, list items, code or table cells). An image
/// whose bounds equal an earlier one's (images of one figure form, placed at the
/// form's bounds) gets none, and a block captions at most one image.
pub fn find(
    page: &Page,
    images: &[Rect],
    alts: &[&str],
    eligible: &dyn Fn(usize) -> bool,
) -> Vec<Option<Caption>> {
    let mut taken = vec![false; page.blocks.len()];
    let mut out: Vec<Option<Caption>> = Vec::with_capacity(images.len());
    for (k, img) in images.iter().enumerate() {
        if images[..k].contains(img) {
            out.push(None);
            continue;
        }
        let ok = |bi: usize| eligible(bi) && !taken.get(bi).copied().unwrap_or(true);
        let alt = alts.get(k).copied().unwrap_or("");
        // A labelled caption beside the image beats an unlabelled block under it (USGS
        // Fig. 1: under the map is the footer's `Fact Sheet 2024–3057`).
        let c = match below(page, img, alt, &ok) {
            Some(c) if c.labelled => Some(c),
            under => beside(page, img, &ok).or(under),
        };
        if let Some(c) = &c {
            for &bi in &c.blocks {
                if let Some(t) = taken.get_mut(bi) {
                    *t = true;
                }
            }
        }
        out.push(c);
    }
    out
}

/// Every word of the block is drawn inside a figure form: diagram labels, not text
/// around the figure.
fn is_figure_text(b: &Block) -> bool {
    let mut words = b.lines.iter().flat_map(|l| &l.words).peekable();
    words.peek().is_some() && words.all(|w| w.figure.is_some())
}

fn first_baseline(b: &Block) -> f32 {
    b.lines.first().map_or(b.bbox.bottom, |l| l.baseline)
}

fn union(page: &Page, blocks: &[usize]) -> Option<Rect> {
    let mut it = blocks.iter().filter_map(|&bi| page.blocks.get(bi));
    let first = it.next()?.bbox;
    Some(it.fold(first, |r, b| {
        Rect::new(
            r.left.min(b.bbox.left),
            r.top.min(b.bbox.top),
            r.right.max(b.bbox.right),
            r.bottom.max(b.bbox.bottom),
        )
    }))
}

/// The first block under the image (nearest row, leftmost block of that row), if it is
/// a caption.
fn below(page: &Page, img: &Rect, alt: &str, ok: &dyn Fn(usize) -> bool) -> Option<Caption> {
    let under = |b: &Block| {
        !is_figure_text(b)
            && b.bbox.h_overlap(img) > 0.0
            && b.bbox.top >= img.bottom - OVERLAP_TOL * b.size
    };
    let nearest = page
        .blocks
        .iter()
        .filter(|b| under(b))
        .map(|b| b.bbox.top)
        .min_by(f32::total_cmp)?;
    let (start, b) = page
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| under(b) && b.bbox.top <= nearest + BASELINE_TOL * b.size)
        .min_by(|a, b| a.1.bbox.left.total_cmp(&b.1.bbox.left))?;
    if !ok(start) {
        return None;
    }
    let gap = (b.bbox.top - img.bottom) / b.size.max(f32::EPSILON);
    let labelled = is_labelled(b);
    if labelled {
        if gap > MAX_GAP_LABELLED {
            return None;
        }
        let blocks = extend(page, start, ok);
        return Some(Caption { blocks, labelled });
    }
    if gap > MAX_GAP_UNLABELLED
        || b.lines.len() > MAX_UNLABELLED_LINES
        || img.bottom - img.top < MIN_UNLABELLED_IMAGE * b.size
    {
        return None;
    }
    let blocks = extend(page, start, ok);
    let cap = union(page, &blocks)?;
    // Italic (LibreOffice). Not "smaller than the body": USGS's 7 pt bold footer
    // `Fact Sheet 2024–3057` sits 0.38 em under the map; no unlabelled caption of the
    // corpus is smaller than the body.
    let distinct = b.style.italic;
    let same_as_alt = !alt.trim().is_empty() && {
        let text = blocks_text(page, &blocks);
        redundant(alt, &text) && redundant(&text, alt)
    };
    // The next text under the caption is much farther than the caption from the image.
    let after = page
        .blocks
        .iter()
        .enumerate()
        .filter(|(bi, o)| {
            !blocks.contains(bi) && o.bbox.h_overlap(&cap) > 0.0 && o.bbox.top >= cap.bottom
        })
        .map(|(_, o)| o.bbox.top - cap.bottom)
        .min_by(f32::total_cmp);
    let isolated = after.is_some_and(|a| a >= UNLABELLED_ISOLATION * (b.bbox.top - img.bottom));
    (distinct || same_as_alt || isolated).then_some(Caption { blocks, labelled })
}

/// A labelled caption beside the image, bottom-aligned with it (USGS Fig. 1).
fn beside(page: &Page, img: &Rect, ok: &dyn Fn(usize) -> bool) -> Option<Caption> {
    page.blocks.iter().enumerate().find_map(|(bi, b)| {
        let s = b.size;
        let outside = b.bbox.left < img.left || b.bbox.left >= img.right;
        if !(ok(bi) && outside && b.bbox.top >= img.top && is_labelled(b) && !is_figure_text(b)) {
            return None;
        }
        // The label alone is narrow (`Figure 1.`): measure the whole caption.
        let blocks = extend(page, bi, ok);
        let u = union(page, &blocks)?;
        let left = u.left < img.left && u.right >= img.left - BESIDE_GAP * s;
        let right = u.left >= img.right && u.left <= img.right + BESIDE_GAP * s;
        let aligned = u.bottom <= img.bottom + OVERLAP_TOL * s
            && img.bottom - u.bottom <= BESIDE_BOTTOM_TOL * s;
        ((left || right) && aligned).then_some(Caption {
            blocks,
            labelled: true,
        })
    })
}

/// The caption's start block plus the blocks that follow it in reading order and are
/// part of it: the rest of its first line, then lines just below.
fn extend(page: &Page, start: usize, ok: &dyn Fn(usize) -> bool) -> Vec<usize> {
    let mut blocks = vec![start];
    let Some(first) = page.blocks.get(start) else {
        return blocks;
    };
    let base = first_baseline(first);
    let mut cap = first.bbox;
    for (bi, b) in page.blocks.iter().enumerate().skip(start + 1) {
        let s = first.size.max(b.size);
        let same_size = (b.size - first.size).abs() <= SIZE_TOL * s;
        let same_row = blocks.len() == 1
            && (first_baseline(b) - base).abs() <= BASELINE_TOL * s
            && b.bbox.left >= cap.right - BASELINE_TOL * s
            && b.bbox.left - cap.right <= SAME_ROW_GAP * s;
        let below = b.bbox.top >= cap.bottom - OVERLAP_TOL * s
            && b.bbox.top - cap.bottom <= CONTINUATION_GAP * s
            && b.bbox.h_overlap(&cap) > 0.0;
        if !(ok(bi) && same_size && (same_row || below) && !is_figure_text(b)) {
            break;
        }
        blocks.push(bi);
        cap = Rect::new(
            cap.left.min(b.bbox.left),
            cap.top.min(b.bbox.top),
            cap.right.max(b.bbox.right),
            cap.bottom.max(b.bbox.bottom),
        );
    }
    blocks
}

fn blocks_text(page: &Page, blocks: &[usize]) -> String {
    blocks
        .iter()
        .filter_map(|&bi| page.blocks.get(bi))
        .flat_map(|b| &b.lines)
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The block starts with a figure caption label and a number: `Figura 1:`, `Fig. 1.`,
/// `Figure 2.`, `Figure 3 –`. The number must be followed by punctuation, or the label
/// must be bold and the text after it not (ACM, USGS), so that a paragraph opening with
/// "Figure 1 shows…" is not taken for a caption.
pub fn is_labelled(b: &Block) -> bool {
    label(b, LABELS) == Label::Strong
}

/// How sure a caption label is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    /// No `Label N` at the start.
    None,
    /// `Label N` followed by text, no punctuation: `Table I Class-Wise…` (Word, IEEE
    /// style without the period), but also "Table 2 shows…" in a paragraph.
    Weak,
    /// `Label N` followed by punctuation (`:` `.` `–`…), alone on its line, a bold label
    /// before regular text, or a continuation mark (`Table 3 (continued)`).
    Strong,
}

/// The number after a label: arabic digits with sub-numbers (`2.1`, `3-2`), or a roman
/// numeral (`TABLE IV` of the IEEE templates). Returns the rest of the text.
fn number(rest: &str) -> Option<&str> {
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        // Roman numeral (lowercased): must end the word, so `Table in` or `Tabela
        // mostra` are not numbers.
        let n: usize = rest
            .chars()
            .take_while(|c| matches!(c, 'i' | 'v' | 'x' | 'l' | 'c'))
            .map(char::len_utf8)
            .sum();
        let tail = &rest[n..];
        return (n > 0 && !tail.starts_with(char::is_alphanumeric)).then_some(tail);
    }
    let mut tail = &rest[digits..];
    // Sub-numbers: `2.1`, `3-2` are part of the number.
    while let Some(t) = tail.strip_prefix(['.', '-'])
        && t.starts_with(|c: char| c.is_ascii_digit())
    {
        tail = t.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    // A sub-figure letter: `1a`, `1(b)` are rare; not accepted (conservative).
    (!tail.starts_with(char::is_alphanumeric)).then_some(tail)
}

/// The block's caption label among `labels` (lowercase).
pub fn label(b: &Block, labels: &[&str]) -> Label {
    let Some(line) = b.lines.first() else {
        return Label::None;
    };
    let text = line.text().to_lowercase();
    // `figure` must not be the start of a longer word (`figures`, `figurative`,
    // `tableau` read as `table`).
    let Some(rest) = labels.iter().find_map(|l| {
        text.strip_prefix(l)
            .filter(|r| l.ends_with('.') || !r.starts_with(char::is_alphabetic))
    }) else {
        return Label::None;
    };
    let Some(tail) = number(rest.trim_start()) else {
        return Label::None;
    };
    let t = tail.trim_start();
    let punct = t.is_empty() || t.starts_with(['.', ':', '–', '—', '-', '|']);
    let bold_label = line.words.first().is_some_and(|w| w.style.bold)
        && line.words.iter().any(|w| !w.style.bold);
    if punct || bold_label && tail.starts_with(char::is_whitespace) || is_continued(&text) {
        Label::Strong
    } else {
        Label::Weak
    }
}

/// The text starts with a table caption label, a number and punctuation (`Table
/// 3.2.1.4-3. HIRS/3 …`): the [`Label::Strong`] test of [`label`] without the style.
pub fn is_table_caption_text(text: &str) -> bool {
    let text = text.trim_start().to_lowercase();
    TABLE_LABELS.iter().any(|l| {
        text.strip_prefix(l)
            .filter(|r| l.ends_with('.') || !r.starts_with(char::is_alphabetic))
            .and_then(|r| number(r.trim_start()))
            .is_some_and(|tail| {
                let t = tail.trim_start();
                !t.is_empty() && t.starts_with(['.', ':', '–', '—', '-', '|'])
            })
    })
}

/// Marks of a table caption repeated on the next page (achado 027 left them unseen).
const CONTINUED: &[&str] = &[
    "(continued",
    "(cont.",
    "(continuação",
    "(continuacao",
    "(continuación",
    "(suite",
    "(fortsetzung",
    "continued from",
];

/// The line (lowercase) says the table continues an earlier part.
fn is_continued(lower: &str) -> bool {
    CONTINUED.iter().any(|c| lower.contains(c))
}

// ---------------------------------------------------------------- tables (achado 031)

/// Table caption labels, lowercase (decision 0009): English, Portuguese, French,
/// German. `tab.` is the abbreviation some journals use.
pub const TABLE_LABELS: &[&str] = &["tableau", "tabelle", "tabela", "table", "tab."];

/// Largest gap between an unlabelled (or weakly labelled) caption and its table, em.
/// Corpus (achado 031): Chrome 1.08 (centred), LibreOffice 0.54 (italic), Word
/// `Table I` 0.41–0.56 (centred). Unlabelled text above a table that is not a caption
/// sits 0.40–1.44 em above it, so the gap alone decides nothing: a style signal is
/// also required.
pub const TABLE_MAX_GAP_UNLABELLED: f32 = 1.5;
/// A centred caption: its centre within this many em of the table's or the region's
/// centre (corpus: 0.00–0.11 em off the table's; Chrome's left-aligned tables have the
/// caption centred on the page, 0.0 em off the region's centre).
pub const CENTRE_TOL: f32 = 0.5;
/// A centred caption is narrower than its region: it starts at least this far right of
/// the region's left edge and ends this far left of its right edge. A justified
/// paragraph over a centred table is also "centred" (LaTeX hard-tables: 0.08 em), but
/// it spans the region.
pub const NARROW_MARGIN: f32 = 1.0;

/// The caption of a table: block indices in reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct TableCaption {
    pub blocks: Vec<usize>,
    /// The caption was below the table (it is moved above it in the output).
    pub below: bool,
    /// A repeated caption marking a continuation (`Table 3 (continued)`).
    pub continued: bool,
}

/// The caption of each table of a page (`tables`: each table's block indices). A
/// caption above is looked for first for every table, so the caption between two
/// tables goes to the one under it (Word 2509.09931: `Table II` is 0.56 em above its
/// table and 2.73 em under Table I). Below, only a strongly labelled block is taken.
/// `eligible` says which blocks may be captions (paragraphs not in a table).
pub fn find_tables(
    page: &Page,
    tables: &[&[usize]],
    eligible: &dyn Fn(usize) -> bool,
) -> Vec<Option<TableCaption>> {
    let mut taken = vec![false; page.blocks.len()];
    for t in tables {
        for &bi in t.iter() {
            if let Some(x) = taken.get_mut(bi) {
                *x = true;
            }
        }
    }
    let rects: Vec<Option<Rect>> = tables.iter().map(|t| union(page, t)).collect();
    let mut out: Vec<Option<TableCaption>> = vec![None; tables.len()];
    for below_pass in [false, true] {
        for (k, rect) in rects.iter().enumerate() {
            let Some(rect) = rect else { continue };
            if out[k].is_some() {
                continue;
            }
            let ok = |bi: usize| eligible(bi) && !taken.get(bi).copied().unwrap_or(true);
            let found = if below_pass {
                table_below(page, rect, &ok)
            } else {
                table_above(page, rect, &ok)
            };
            if let Some(c) = &found {
                for &bi in &c.blocks {
                    if let Some(t) = taken.get_mut(bi) {
                        *t = true;
                    }
                }
            }
            out[k] = found;
        }
    }
    out
}

/// The caption block's label as a table caption; a figure label never captions a
/// table.
pub(crate) fn table_label(b: &Block) -> Option<Label> {
    (label(b, LABELS) == Label::None).then(|| label(b, TABLE_LABELS))
}

fn caption_of(page: &Page, start: usize, below: bool, ok: &dyn Fn(usize) -> bool) -> TableCaption {
    let blocks = extend(page, start, ok);
    let continued = page
        .blocks
        .get(start)
        .and_then(|b| b.lines.first())
        .is_some_and(|l| is_continued(&l.text().to_lowercase()));
    TableCaption {
        blocks,
        below,
        continued,
    }
}

/// The block right above the table (nearest bottom edge; leftmost on that row), if it
/// is its caption.
fn table_above(page: &Page, t: &Rect, ok: &dyn Fn(usize) -> bool) -> Option<TableCaption> {
    let over = |b: &Block| {
        !is_figure_text(b)
            && b.bbox.h_overlap(t) > 0.0
            && b.bbox.bottom <= t.top + OVERLAP_TOL * b.size
    };
    let nearest = page
        .blocks
        .iter()
        .filter(|b| over(b))
        .map(|b| b.bbox.bottom)
        .max_by(f32::total_cmp)?;
    let (start, b) = page
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| over(b) && b.bbox.bottom >= nearest - BASELINE_TOL * b.size)
        .min_by(|a, b| a.1.bbox.left.total_cmp(&b.1.bbox.left))?;
    if !ok(start) {
        return None;
    }
    let gap = (t.top - b.bbox.bottom) / b.size.max(f32::EPSILON);
    let accepted = match table_label(b)? {
        Label::Strong => gap <= MAX_GAP_LABELLED,
        Label::Weak | Label::None => gap <= TABLE_MAX_GAP_UNLABELLED && styled_apart(page, b, t),
    };
    accepted.then(|| caption_of(page, start, false, ok))
}

/// A strongly labelled caption right under the table (none in the corpus: every table
/// caption measured is above; IEEE and ACM put them above too).
fn table_below(page: &Page, t: &Rect, ok: &dyn Fn(usize) -> bool) -> Option<TableCaption> {
    let under = |b: &Block| {
        !is_figure_text(b)
            && b.bbox.h_overlap(t) > 0.0
            && b.bbox.top >= t.bottom - OVERLAP_TOL * b.size
    };
    let nearest = page
        .blocks
        .iter()
        .filter(|b| under(b))
        .map(|b| b.bbox.top)
        .min_by(f32::total_cmp)?;
    let (start, b) = page
        .blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| under(b) && b.bbox.top <= nearest + BASELINE_TOL * b.size)
        .min_by(|a, b| a.1.bbox.left.total_cmp(&b.1.bbox.left))?;
    let gap = (b.bbox.top - t.bottom) / b.size.max(f32::EPSILON);
    (ok(start) && table_label(b)? == Label::Strong && gap <= MAX_GAP_LABELLED)
        .then(|| caption_of(page, start, true, ok))
}

/// An unlabelled caption looks unlike the text around it: italic (LibreOffice), or
/// short, centred over the table or the region and not spanning the region (Chrome,
/// Word). At most [`MAX_UNLABELLED_LINES`] lines, and not an introduction ending in a
/// colon ("E dentro das células de uma tabela:", rich-text, 0.40 em above its table).
fn styled_apart(page: &Page, b: &Block, t: &Rect) -> bool {
    if b.lines.len() > MAX_UNLABELLED_LINES {
        return false;
    }
    let ends_colon = b
        .lines
        .last()
        .and_then(|l| l.words.last())
        .is_some_and(|w| w.text.ends_with(':'));
    if ends_colon {
        return false;
    }
    if b.style.italic {
        return true;
    }
    let s = b.size;
    let region = page.regions.get(b.region).map(|r| r.rect);
    // Every line centred on one axis: the table's or the region's.
    let on = |axis: f32| {
        b.lines
            .iter()
            .all(|l| ((l.bbox.left + l.bbox.right) / 2.0 - axis).abs() <= CENTRE_TOL * s)
    };
    let centred =
        on((t.left + t.right) / 2.0) || region.is_some_and(|r| on((r.left + r.right) / 2.0));
    // Not a line spanning the region: margins on both sides, or centred lines of
    // different lengths (Chrome hard-tables T3: two lines, the first 0.93 em from the
    // region's left edge).
    let narrow = region.is_none_or(|r| {
        b.bbox.left >= r.left + NARROW_MARGIN * s && b.bbox.right <= r.right - NARROW_MARGIN * s
    });
    let lefts = b.lines.iter().map(|l| l.bbox.left);
    let ragged =
        lefts.clone().fold(f32::MIN, f32::max) - lefts.fold(f32::MAX, f32::min) > NARROW_MARGIN * s;
    centred && (narrow || ragged)
}

/// Lowercase alphanumeric words.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `alt` says nothing that `caption` does not: at least [`REDUNDANT_SHARE`] of
/// its words are in the caption. An empty `alt` is redundant.
pub fn redundant(alt: &str, caption: &str) -> bool {
    let a = words(alt);
    if a.is_empty() {
        return true;
    }
    let c = words(caption);
    let found = a.iter().filter(|w| c.contains(w)).count();
    found as f32 >= REDUNDANT_SHARE * a.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::columns::Region;
    use crate::layout::{Line, Style, Word};

    fn word(t: &str, x: f32, base: f32, size: f32, style: Style) -> Word {
        let w = 0.5 * size * t.chars().count() as f32;
        Word {
            text: t.into(),
            bbox: Rect::new(x, base - 0.9 * size, x + w, base + 0.25 * size),
            baseline: base,
            size,
            font: "F".into(),
            style,
            glued: false,
            len: t.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A block of lines (text, x), `size` pt, 1.2 em pitch from `base`.
    fn block(lines: &[(&str, f32)], base: f32, size: f32, style: Style) -> Block {
        let lines: Vec<Line> = lines
            .iter()
            .enumerate()
            .map(|(i, (t, x))| {
                let b = base + 1.2 * size * i as f32;
                let mut words = Vec::new();
                let mut cx = *x;
                for part in t.split(' ') {
                    let w = word(part, cx, b, size, style);
                    cx = w.bbox.right + 0.3 * size;
                    words.push(w);
                }
                let bbox = Rect::new(
                    words[0].bbox.left,
                    words[0].bbox.top,
                    words.last().unwrap().bbox.right,
                    words[0].bbox.bottom,
                );
                Line {
                    words,
                    bbox,
                    baseline: b,
                    size,
                    style,
                }
            })
            .collect();
        let bbox = lines.iter().skip(1).fold(lines[0].bbox, |r, l| {
            Rect::new(
                r.left.min(l.bbox.left),
                r.top.min(l.bbox.top),
                r.right.max(l.bbox.right),
                r.bottom.max(l.bbox.bottom),
            )
        });
        Block {
            lines,
            bbox,
            size,
            style,
            region: 0,
        }
    }

    fn page(blocks: Vec<Block>) -> Page {
        Page {
            number: 1,
            width: 612.0,
            height: 792.0,
            regions: vec![Region {
                rect: Rect::new(0.0, 0.0, 612.0, 792.0),
                band: 0,
                column: 0,
                columns: 1,
            }],
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: crate::layout::frame::Frame::upright(612.0, 792.0),
        }
    }

    const R: Style = Style {
        bold: false,
        italic: false,
        mono: false,
    };
    const I: Style = Style {
        bold: false,
        italic: true,
        mono: false,
    };

    fn all(_: usize) -> bool {
        true
    }

    fn found(p: &Page, img: Rect, alt: &str) -> Option<Vec<usize>> {
        find(p, &[img], &[alt], &all)
            .pop()
            .flatten()
            .map(|c| c.blocks)
    }

    #[test]
    fn labels() {
        let l = |t: &str| is_labelled(&block(&[(t, 0.0)], 100.0, 10.0, R));
        assert!(l("Figura 1: Gráfico"));
        assert!(l("Fig. 1. Averaged"));
        assert!(l("Figure 2."));
        assert!(l("FIGURE 3 – Map"));
        assert!(l("Figure 2.1: Detail"));
        assert!(l("Figura\u{a0}1: com NBSP"));
        assert!(!l("Figure 1 shows the results"));
        assert!(!l("Figures 1 and 2"));
        assert!(!l("Figurative 1."));
        assert!(!l("A Figura 1: mostra"));
        assert!(!l("Figura: sem número"));
    }

    #[test]
    fn labelled_caption_below_within_two_em() {
        let img = Rect::new(100.0, 100.0, 300.0, 200.0);
        // 10 pt text: top = base - 9.
        let cap = block(&[("Figura 1: Gráfico de barras", 120.0)], 222.0, 10.0, R);
        let next = block(&[("O parágrafo seguinte.", 72.0)], 250.0, 10.0, R);
        let p = page(vec![cap.clone(), next.clone()]);
        assert_eq!(found(&p, img, ""), Some(vec![0]));
        // 1.47 em (ACM) passes; 2.5 em does not.
        let far = block(&[("Figura 1: Gráfico", 120.0)], 234.0, 10.0, R);
        assert_eq!(found(&page(vec![far]), img, ""), None);
        // A heading (not eligible) right below blocks the search.
        let only_second = |bi: usize| bi == 1;
        let p = page(vec![next.clone(), cap]);
        let p2 = Page {
            blocks: vec![
                block(&[("Título", 100.0)], 215.0, 10.0, R),
                p.blocks[1].clone(),
            ],
            ..p
        };
        assert_eq!(find(&p2, &[img], &[""], &only_second), vec![None]);
    }

    #[test]
    fn unlabelled_needs_italic_alt_or_isolation() {
        let img = Rect::new(100.0, 100.0, 300.0, 200.0);
        // Chrome: 0.23 em below, next paragraph ~1 em under it.
        let cap = block(&[("Gráfico de barras de exemplo", 100.0)], 213.8, 12.0, R);
        let next = block(&[("O parágrafo depois da figura.", 90.0)], 241.0, 12.0, R);
        assert_eq!(
            found(&page(vec![cap.clone(), next.clone()]), img, ""),
            Some(vec![0])
        );
        // Same gap between image, block and next block: a paragraph, not a caption.
        let para = block(&[("Texto logo abaixo.", 100.0)], 223.0, 12.0, R);
        let next2 = block(&[("Outro parágrafo.", 100.0)], 246.0, 12.0, R);
        assert_eq!(
            found(&page(vec![para.clone(), next2.clone()]), img, ""),
            None
        );
        // ... unless italic (LibreOffice) or equal to the /Alt (Chrome kitchen-sink).
        let it = block(&[("Texto logo abaixo.", 100.0)], 213.8, 12.0, I);
        assert_eq!(
            found(&page(vec![it, next2.clone()]), img, ""),
            Some(vec![0])
        );
        let close = block(&[("Texto logo abaixo.", 100.0)], 213.8, 12.0, R);
        let next3 = block(&[("Outro parágrafo.", 100.0)], 233.1, 12.0, R);
        assert_eq!(
            found(&page(vec![close.clone(), next3.clone()]), img, ""),
            None
        );
        assert_eq!(
            found(&page(vec![close, next3]), img, "Texto logo abaixo"),
            Some(vec![0])
        );
        // Too far for an unlabelled caption.
        let far = block(&[("Gráfico", 100.0)], 225.0, 12.0, I);
        assert_eq!(found(&page(vec![far]), img, ""), None);
    }

    #[test]
    fn split_caption_blocks_are_joined() {
        // USGS: `Figure 2.` (bold) | rest of the line | following lines.
        let img = Rect::new(30.0, 238.0, 200.0, 353.7);
        let b = Style { bold: true, ..R };
        let label = block(&[("Figure 2.", 31.0)], 365.6, 9.5, b);
        let rest = block(&[("U.S. Geological", 73.0)], 365.6, 9.5, R);
        let more = block(
            &[("hydrologic technician", 31.0), ("measures a level.", 31.0)],
            377.4,
            9.5,
            R,
        );
        let next = block(&[("Unrelated.", 31.0)], 420.0, 9.5, R);
        let p = page(vec![label, rest, more, next]);
        assert_eq!(found(&p, img, ""), Some(vec![0, 1, 2]));
    }

    #[test]
    fn beside_bottom_aligned_and_groups() {
        // USGS Fig. 1: caption left of the map, overlapping its white margin.
        let map = Rect::new(141.0, 508.0, 572.7, 756.6);
        let cap = block(
            &[
                ("Figure 1. The 2024 federally", 36.0),
                ("funded National Groundwater", 36.0),
                ("network sites.", 36.0),
            ],
            717.0,
            9.5,
            R,
        );
        let p = page(vec![cap]);
        let got = find(&p, &[map, map], &["", ""], &all);
        assert_eq!(got[0].as_ref().map(|c| c.blocks.clone()), Some(vec![0]));
        // The second image of the same figure form gets nothing.
        assert_eq!(got[1], None);
        // Not bottom-aligned: no caption.
        let high = block(&[("Figure 1. The 2024", 36.0)], 530.0, 9.5, R);
        assert_eq!(found(&page(vec![high]), map, ""), None);
    }

    #[test]
    fn redundancy_of_alt() {
        assert!(redundant(
            "Gráfico de barras de exemplo",
            "Figura 1: Gráfico de barras de exemplo"
        ));
        assert!(redundant(
            "Map showing the 2024 federally funded National Groundwater Climate Response Network sites.",
            "Figure 1. The 2024 federally funded National Groundwater Climate Response Network sites."
        ));
        assert!(!redundant(
            "Paisagem com céu azul que fica alaranjado perto do horizonte, um sol difuso à direita e duas camadas de colinas verdes",
            "Figura 1: Pôr do sol sintético sobre colinas, gerado por script"
        ));
        assert!(redundant("", "x"));
    }

    /// Table label strength (achado 031).
    #[test]
    fn table_labels() {
        let l = |t: &str| label(&block(&[(t, 0.0)], 100.0, 10.0, R), TABLE_LABELS);
        assert_eq!(l("Tabela 1: Siglas"), Label::Strong);
        assert_eq!(l("Table 2. Results"), Label::Strong);
        assert_eq!(l("TABLE IV"), Label::Strong);
        assert_eq!(l("Tab. 3: x"), Label::Strong);
        assert_eq!(l("Tableau 2 : x"), Label::Strong);
        assert_eq!(l("Tabelle 3 (Fortsetzung)"), Label::Strong);
        assert_eq!(l("Table 3 (continued)"), Label::Strong);
        assert_eq!(l("Table I Class-Wise Accuracies"), Label::Weak);
        assert_eq!(l("Table 2 shows the results"), Label::Weak);
        assert_eq!(l("Tables 1 and 2"), Label::None);
        assert_eq!(l("Table in the appendix"), Label::None);
        assert_eq!(l("A Tabela 1: mostra"), Label::None);
        // Figure labels are unchanged.
        assert!(is_labelled(&block(
            &[("Figure IV. Map", 0.0)],
            100.0,
            10.0,
            R
        )));
    }

    /// A table: one block of `rows` lines from x 100 to ~300, starting at `base`.
    fn table_block(base: f32, rows: usize) -> Block {
        let lines: Vec<(&str, f32)> = (0..rows).map(|_| ("aaaa bbbb cccc dddd", 100.0)).collect();
        block(&lines, base, 10.0, R)
    }

    fn table_caps(p: &Page, tables: &[&[usize]]) -> Vec<Option<(Vec<usize>, bool, bool)>> {
        find_tables(p, tables, &|_| true)
            .into_iter()
            .map(|c| c.map(|c| (c.blocks, c.below, c.continued)))
            .collect()
    }

    #[test]
    fn table_caption_above_labelled_and_paragraph_rejected() {
        // `Tabela 1:` 0.74 em above the table (LaTeX): taken.
        let cap = block(&[("Tabela 1: Siglas", 100.0)], 200.0, 10.0, R);
        let t = table_block(216.4, 3);
        let p = page(vec![cap, t]);
        assert_eq!(table_caps(&p, &[&[1]]), vec![Some((vec![0], false, false))]);
        // A paragraph "Table 2 shows…" right above a table: weak label, left-aligned,
        // not centred, not italic: not a caption.
        let para = block(
            &[("Table 2 shows the results of the two runs", 0.0)],
            200.0,
            10.0,
            R,
        );
        let p = page(vec![para, table_block(216.4, 3)]);
        assert_eq!(table_caps(&p, &[&[1]]), vec![None]);
        // Same with no label at all, ending in a colon (rich-text, 0.40 em).
        let intro = block(&[("E dentro das células:", 100.0)], 200.0, 10.0, I);
        let p = page(vec![intro, table_block(213.0, 3)]);
        assert_eq!(table_caps(&p, &[&[1]]), vec![None]);
    }

    #[test]
    fn table_caption_unlabelled_needs_style() {
        // LibreOffice: italic, 0.54 em above, left-aligned.
        let it = block(&[("Siglas citadas", 90.0)], 200.0, 12.0, I);
        let t = table_block(219.0, 3);
        assert_eq!(
            table_caps(&page(vec![it, t.clone()]), &[&[1]]),
            vec![Some((vec![0], false, false))]
        );
        // Chrome: regular, 1.08 em above, centred on the table (x 100..~395, centre
        // ~247.5); the text is 14 chars × 5 = 70 pt wide.
        let t = table_block(226.0, 3);
        let centre = (t.bbox.left + t.bbox.right) / 2.0;
        let c = block(&[("Siglas citadas", centre - 37.0)], 200.0, 10.0, R);
        assert_eq!(
            table_caps(&page(vec![c, t.clone()]), &[&[1]]),
            vec![Some((vec![0], false, false))]
        );
        // The same text left-aligned: a paragraph.
        let l = block(&[("Siglas citadas", 100.0)], 200.0, 10.0, R);
        assert_eq!(table_caps(&page(vec![l, t.clone()]), &[&[1]]), vec![None]);
        // Centred but too far (2 em).
        let far = block(&[("Siglas citadas", centre - 37.0)], 189.0, 10.0, R);
        assert_eq!(table_caps(&page(vec![far, t]), &[&[1]]), vec![None]);
    }

    #[test]
    fn table_caption_between_two_tables_goes_below_it() {
        // Word 2509.09931: `Table I` (weak, centred, 8 pt) above table 1; `Table II`
        // 2.7 em under table 1 and 0.56 em above table 2.
        let t1 = table_block(130.0, 2);
        let t2 = table_block(200.0, 2);
        let centre = (t1.bbox.left + t1.bbox.right) / 2.0;
        let c1 = block(&[("Table I Class-Wise", centre - 36.0)], 120.0, 8.0, R);
        let c2 = block(&[("Table II Device-Wise", centre - 40.0)], 188.0, 8.0, R);
        let p = page(vec![c1, t1, c2, t2]);
        assert_eq!(
            table_caps(&p, &[&[1], &[3]]),
            vec![Some((vec![0], false, false)), Some((vec![2], false, false))]
        );
    }

    #[test]
    fn table_caption_below_only_when_labelled() {
        let t = table_block(100.0, 3);
        // Table bottom: 100 + 2.4 * 10 + 2.5 = 126.5.
        let cap = block(&[("Table 3: Results.", 100.0)], 140.0, 10.0, R);
        let next = block(&[("Unrelated text after it.", 100.0)], 170.0, 10.0, R);
        let p = page(vec![t.clone(), cap, next.clone()]);
        assert_eq!(table_caps(&p, &[&[0]]), vec![Some((vec![1], true, false))]);
        // Unlabelled text below is never taken, even italic.
        let it = block(&[("Resultados.", 100.0)], 140.0, 10.0, I);
        let p = page(vec![t, it, next]);
        assert_eq!(table_caps(&p, &[&[0]]), vec![None]);
    }

    #[test]
    fn table_caption_continued() {
        let cap = block(&[("Tabela 3 (continuação)", 100.0)], 30.0, 10.0, R);
        let t = table_block(46.4, 3);
        let p = page(vec![cap, t]);
        assert_eq!(table_caps(&p, &[&[1]]), vec![Some((vec![0], false, true))]);
    }
}
