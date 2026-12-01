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

/// The block starts with a caption label and a number: `Figura 1:`, `Fig. 1.`,
/// `Figure 2.`, `Figure 3 –`. The number must be followed by punctuation, or the label
/// must be bold and the text after it not (ACM, USGS), so that a paragraph opening with
/// "Figure 1 shows…" is not taken for a caption.
pub fn is_labelled(b: &Block) -> bool {
    let Some(line) = b.lines.first() else {
        return false;
    };
    let text = line.text().to_lowercase();
    let Some(rest) = LABELS.iter().find_map(|l| text.strip_prefix(l)) else {
        return false;
    };
    // `figure` must not be the start of a longer word (`figures`, `figurative`).
    if rest.starts_with(char::is_alphabetic) {
        return false;
    }
    let rest = rest.trim_start();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return false;
    }
    let mut tail = &rest[digits..];
    // Sub-numbers: `2.1`, `3-2` are part of the number.
    while let Some(t) = tail.strip_prefix(['.', '-'])
        && t.starts_with(|c: char| c.is_ascii_digit())
    {
        tail = t.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    // A sub-figure letter: `1a`, `1(b)` are rare; not accepted (conservative).
    let punct = tail.is_empty()
        || tail
            .trim_start()
            .starts_with(['.', ':', '–', '—', '-', '|']);
    let bold_label = line.words.first().is_some_and(|w| w.style.bold)
        && line.words.iter().any(|w| !w.style.bold);
    punct || bold_label && tail.starts_with(char::is_whitespace)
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
}
