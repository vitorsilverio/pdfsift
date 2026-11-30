//! Block quotes (achado 025). Pure: which blocks of a page are quoted, and how deep.
//!
//! Two signals:
//! - **tags**: `BlockQuote` structure elements (Chrome and Typst nest them like the
//!   source; LibreOffice tagged writes one flat `BlockQuote` per paragraph), read by
//!   extraction into [`crate::layout::CharSource::struct_quote`];
//! - **geometry**: every line of the block starts at one x, indented from the column's
//!   left edge, and the block stops short of the column's right edge. Measured indents
//!   (left / right, em): LaTeX 2.49 / 2.49–2.63, LibreOffice 2.37 / 2.75–3.1, Typst
//!   1.0 / 1.04–1.83, Chrome 2.83 / 1.57 in kitchen-sink but 2.84 / 0 in rich-text (its
//!   CSS has no right margin there: only the tags find it).
//!
//! A geometric quote needs a block of two lines or more (an *anchor*): a single indented
//! line may be a centered title or caption. Single lines join a quote only next to an
//! anchor in the same region (the attribution `— Autor`, a short quoted paragraph), or
//! at the top of a page whose previous page ended inside a quote ([`Open`]).

use crate::layout::group::{ALIGN_TOL, is_marker};
use crate::layout::{Block, Page};

/// Smallest indent from each column edge, in em. Typst indents by 1.0 em on the left and
/// its quote lines end 1.04 em before the edge (the smallest of the 4 producers that draw
/// a right margin); 0.8 keeps a margin under that. Ragged body lines end up to 0.8 em
/// early (Chrome kitchen-sink), which is why the left indent is required too.
const MIN_INDENT: f32 = 0.8;

/// First line indented by more than the rest (LaTeX `quotation`), up to this many em:
/// the same bound as a paragraph's first-line indent (`group::MAX_FIRST_INDENT`).
const MAX_FIRST_INDENT: f32 = 3.0;

/// Blocks smaller than this × the quote's size after it are page-bottom notes: a quote
/// still open before them continues on the next page (achado 011, `FOOTNOTE_RATIO`).
const NOTE_RATIO: f32 = 0.95;

/// Smallest baseline step (em) from the block above to a geometric quote. Quotes are set
/// off by paragraph spacing: 1.78–3.06 em in the corpus (kitchen-sink and rich-text, 4
/// producers), against a line pitch of 1.15–1.2 em; the continuation of a hanging-indent
/// reference (USGS, arXiv 2509.09931), a block of its own only because of its indent,
/// sits at the line pitch. Blocks closer than `group::MAX_LEADING` (1.45) are already one
/// block unless their indents differ.
const MIN_STEP: f32 = 1.5;

/// A geometric quote is prose: its lines average at least this many words. Display
/// equations (arXiv 2509.23299: `Z t`, `1 t − r r`) and figure labels (arXiv 2502.12447)
/// are indented on both sides too.
const MIN_WORDS_PER_LINE: f32 = 4.0;

/// A geometric quote is not smaller than this × the body size: footnotes are 0.8× in the
/// corpus (achado 011) and indented at their first line; quotes measured were body size.
const MIN_SIZE_RATIO: f32 = 0.85;

/// A quote still open at the end of a page: the x of each of its levels, and its size.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub levels: Vec<f32>,
    pub size: f32,
}

/// Quote depth of each block (0: not quoted) and the quote left open at the page's end.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quotes {
    pub depth: Vec<u8>,
    pub open: Option<Open>,
}

/// The attribution line of a quote (`— Autor`) starts with an em dash or a horizontal
/// bar, which grouping takes as a list marker. Inside a quote it is quote text.
pub fn attribution(b: &Block) -> bool {
    b.lines
        .first()
        .and_then(|l| l.words.first())
        .is_some_and(|w| matches!(w.text.as_str(), "—" | "―"))
}

/// Depth from tags: more than half of the block's non-space chars under a `BlockQuote`;
/// the most common depth among them.
fn tag_depth(page: &Page, b: &Block) -> u8 {
    let mut counts = [0usize; 8];
    let mut total = 0usize;
    for w in b.lines.iter().flat_map(|l| &l.words) {
        for c in page.chars.get(w.chars.clone()).unwrap_or(&[]) {
            if c.ch.is_whitespace() {
                continue;
            }
            total += 1;
            counts[usize::from(c.source.struct_quote.min(7))] += 1;
        }
    }
    let quoted: usize = counts[1..].iter().sum();
    if quoted * 2 <= total {
        return 0;
    }
    let (d, _) = counts
        .iter()
        .enumerate()
        .skip(1)
        .max_by_key(|(i, n)| (**n, std::cmp::Reverse(*i)))
        .unwrap_or((0, &0));
    u8::try_from(d).unwrap_or(7)
}

/// The block's text x: every line starts there, the first one possibly further right.
pub(crate) fn aligned_left(b: &Block) -> Option<f32> {
    let tol = ALIGN_TOL * b.size;
    let rest = b.lines.get(1..)?;
    let Some(left) = rest.first().map(|l| l.bbox.left) else {
        return b.lines.first().map(|l| l.bbox.left);
    };
    if rest.iter().any(|l| (l.bbox.left - left).abs() > tol) {
        return None;
    }
    let first = b.lines.first()?.bbox.left;
    (first >= left - tol && first <= left + MAX_FIRST_INDENT * b.size).then_some(left)
}

/// Clusters x positions within [`ALIGN_TOL`] (sorted, single linkage).
fn levels(mut xs: Vec<f32>, size: f32) -> Vec<f32> {
    xs.sort_by(f32::total_cmp);
    let mut out: Vec<f32> = Vec::new();
    for x in xs {
        match out.last() {
            Some(l) if x - l <= ALIGN_TOL * size => {}
            _ => out.push(x),
        }
    }
    out
}

/// A block that may be quote text.
#[derive(Clone, Copy, Debug)]
struct Cand {
    /// The block's text x.
    x: f32,
    /// Quoted by itself: tagged, or indented on both sides with two lines of prose.
    anchor: bool,
    /// Two lines of prose or more: it may open a nested level.
    prose: bool,
    /// Depth from tags.
    tag: u8,
    /// Indented on both sides (a block indented on the left only is quote text only
    /// between two that are: LibreOffice's nested quote ends 0.64 em from the edge).
    full: bool,
}

/// Baseline step from the last line of `prev` to the first of `b`, in em of `b`.
fn step(prev: &Block, b: &Block) -> Option<f32> {
    let a = prev.lines.last()?.baseline;
    let c = b.lines.first()?.baseline;
    (b.size > 0.0).then(|| (c - a) / b.size)
}

fn words_per_line(b: &Block) -> f32 {
    let words: usize = b.lines.iter().map(|l| l.words.len()).sum();
    words as f32 / b.lines.len().max(1) as f32
}

/// What the caller knows about the page's blocks.
pub struct Context<'a> {
    /// Block `i` may be quote text (not a heading, table, caption, figure text, code,
    /// list item or list paragraph).
    pub eligible: &'a dyn Fn(usize) -> bool,
    /// Geometry may make block `i` a quote (false in the front matter, where indented
    /// abstracts and centered author lines are not quotes).
    pub geometric: &'a dyn Fn(usize) -> bool,
    /// Body text size of the document.
    pub body: f32,
}

/// The geometric or tagged candidate for block `j`; `prev` is the block above it in the
/// same region.
fn candidate(
    page: &Page,
    cx: &Context,
    j: usize,
    prev: Option<&Block>,
    edges: (f32, f32),
) -> Option<Cand> {
    let b = &page.blocks[j];
    if !(cx.eligible)(j) {
        return None;
    }
    let tag = tag_depth(page, b);
    if tag > 0 {
        let x = aligned_left(b).unwrap_or(b.bbox.left);
        return Some(Cand {
            x,
            anchor: true,
            prose: true,
            tag,
            full: true,
        });
    }
    if !(cx.geometric)(j) || b.size < MIN_SIZE_RATIO * cx.body {
        return None;
    }
    let left = aligned_left(b)?;
    let min = MIN_INDENT * b.size;
    if left - edges.0 < min {
        return None;
    }
    // A hanging-indent paragraph's continuation (references) is a block of its own at
    // the line pitch; a quote is set off by paragraph spacing.
    if prev.and_then(|p| step(p, b)).is_some_and(|s| s < MIN_STEP) {
        return None;
    }
    let full = edges.1 - b.bbox.right >= min;
    let prose = b.lines.len() >= 2 && words_per_line(b) >= MIN_WORDS_PER_LINE;
    Some(Cand {
        x: left,
        anchor: full && prose,
        prose,
        tag: 0,
        full,
    })
}

/// Quotes of `page`. `carry`: the quote the previous page ended in.
pub fn detect(page: &Page, cx: &Context, carry: Option<&Open>) -> Quotes {
    let n = page.blocks.len();
    let mut depth = vec![0u8; n];
    let mut open = None;
    let mut i = 0;
    while i < n {
        let region = page.blocks[i].region;
        let end = (i..n)
            .find(|&j| page.blocks[j].region != region)
            .unwrap_or(n);
        let Some(edges) = page
            .regions
            .get(region)
            .map(|r| (r.rect.left, r.rect.right))
        else {
            i = end;
            continue;
        };
        let mut cand: Vec<Option<Cand>> = (i..end)
            .map(|j| {
                let prev = (j > i).then(|| &page.blocks[j - 1]);
                candidate(page, cx, j, prev, edges)
            })
            .collect();
        // Left-only indents survive between two full candidates.
        let keep: Vec<bool> = (0..cand.len())
            .map(|k| match cand[k] {
                Some(c) if !c.full => {
                    let full_at = |m: Option<usize>| {
                        m.and_then(|m| cand.get(m).copied().flatten())
                            .is_some_and(|c| c.full)
                    };
                    full_at(k.checked_sub(1)) && full_at(Some(k + 1))
                }
                c => c.is_some(),
            })
            .collect();
        for (c, k) in cand.iter_mut().zip(keep) {
            if !k {
                *c = None;
            }
        }
        let mut k = 0;
        while k < cand.len() {
            if cand[k].is_none() {
                k += 1;
                continue;
            }
            let run_end = (k..cand.len())
                .find(|&m| cand[m].is_none())
                .unwrap_or(cand.len());
            let run: Vec<Cand> = cand[k..run_end].iter().flatten().copied().collect();
            // Continues the previous page's quote: the run opens the page.
            let carried = carry.filter(|o| {
                i == 0
                    && k == 0
                    && run.first().is_some_and(|c| {
                        o.levels
                            .iter()
                            .any(|l| (c.x - l).abs() <= ALIGN_TOL * o.size)
                    })
            });
            if carried.is_some() || run.iter().any(|c| c.anchor) {
                let size = page.blocks[i + k].size;
                let mut xs: Vec<f32> = run.iter().map(|c| c.x).collect();
                if let Some(o) = carried {
                    xs.extend(&o.levels);
                }
                let lv = levels(xs, size);
                let level = |x: f32| {
                    lv.iter()
                        .position(|l| (x - l).abs() <= ALIGN_TOL * size)
                        .unwrap_or(0)
                };
                // Single lines never open a deeper level than a block of prose has: a
                // staircase of figure labels or an equation is not a nest of quotes.
                let deepest = run
                    .iter()
                    .filter(|c| c.prose)
                    .map(|c| level(c.x))
                    .chain(
                        carried
                            .iter()
                            .flat_map(|o| o.levels.iter().map(|x| level(*x))),
                    )
                    .max()
                    .unwrap_or(0);
                for (m, c) in cand[k..run_end].iter().enumerate() {
                    let Some(c) = c else { continue };
                    let l = level(c.x);
                    if l > deepest && c.tag == 0 {
                        continue;
                    }
                    depth[i + k + m] = u8::try_from(l + 1).unwrap_or(u8::MAX).max(c.tag);
                }
                // Open at the page's end: only smaller blocks (notes) follow the run.
                if page.blocks[i + run_end..]
                    .iter()
                    .all(|b| b.size < NOTE_RATIO * size)
                {
                    open = Some(Open { levels: lv, size });
                }
            }
            k = run_end;
        }
        i = end;
    }
    Quotes { depth, open }
}

/// The block opens with a list marker that is not a quote attribution.
pub fn list_marker(b: &Block) -> bool {
    b.lines
        .first()
        .is_some_and(|l| l.words.len() >= 2 && l.words.first().is_some_and(|w| is_marker(&w.text)))
        && !attribution(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::columns::Region;
    use crate::layout::{Line, Rect, Style, Word};

    /// Five words from `x` to `right`.
    fn line(x: f32, right: f32, base: f32) -> Line {
        let step = (right - x) / 5.0;
        let words = (0..5)
            .map(|i| Word {
                text: "texto".to_string(),
                bbox: Rect::new(
                    x + step * i as f32,
                    base - 8.0,
                    x + step * (i as f32 + 1.0),
                    base + 2.0,
                ),
                baseline: base,
                size: 10.0,
                font: "F".to_string(),
                style: Style::default(),
                glued: false,
                len: 5,
                chars: 0..0,
                figure: None,
            })
            .collect();
        Line {
            bbox: Rect::new(x, base - 8.0, right, base + 2.0),
            words,
            baseline: base,
            size: 10.0,
            style: Style::default(),
        }
    }

    fn cx() -> Context<'static> {
        Context {
            eligible: &|_| true,
            geometric: &|_| true,
            body: 10.0,
        }
    }

    /// A block of `n` lines from `x` to `right`, the last line ending at `last`.
    fn block(x: f32, right: f32, last: f32, n: usize, top: f32) -> Block {
        let lines: Vec<Line> = (0..n)
            .map(|k| {
                let r = if k + 1 == n { last } else { right };
                line(x, r, top + 12.0 * k as f32)
            })
            .collect();
        let bbox = lines
            .iter()
            .skip(1)
            .fold(lines[0].bbox, |r, l| r.union(&l.bbox));
        Block {
            lines,
            bbox,
            size: 10.0,
            style: Style::default(),
            region: 0,
        }
    }

    fn page(blocks: Vec<Block>) -> Page {
        Page {
            number: 1,
            width: 420.0,
            height: 595.0,
            regions: vec![Region {
                rect: Rect::new(42.0, 40.0, 377.0, 500.0),
                band: 0,
                column: 0,
                columns: 1,
            }],
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
        }
    }

    #[test]
    fn indented_blocks_are_quotes_with_nested_levels() {
        // Body, outer quote line, nested quote (2 lines), outer line, body
        // (rich-text, LaTeX p. 3: 42.5 / 67.4 / 89.3).
        let p = page(vec![
            block(42.0, 377.0, 300.0, 2, 40.0),
            block(67.0, 340.0, 340.0, 1, 70.0),
            block(89.0, 332.0, 250.0, 2, 90.0),
            block(67.0, 330.0, 330.0, 1, 120.0),
            block(42.0, 377.0, 200.0, 3, 140.0),
        ]);
        let q = detect(&p, &cx(), None);
        assert_eq!(q.depth, vec![0, 1, 2, 1, 0]);
        assert_eq!(q.open, None);
    }

    #[test]
    fn single_lines_and_one_sided_indents_are_not_quotes() {
        let p = page(vec![
            // Centered caption, one line.
            block(150.0, 270.0, 270.0, 1, 40.0),
            // List-like paragraph indented on the left only.
            block(60.0, 377.0, 300.0, 3, 60.0),
            // Ragged paragraph short on the right only.
            block(42.0, 368.0, 200.0, 3, 100.0),
        ]);
        assert_eq!(detect(&p, &cx(), None).depth, vec![0, 0, 0]);
    }

    #[test]
    fn quote_continues_after_a_page_break() {
        let p1 = page(vec![
            block(42.0, 377.0, 300.0, 2, 40.0),
            block(67.0, 352.0, 300.0, 3, 70.0),
            // Footnote: smaller.
            Block {
                size: 8.0,
                ..block(42.0, 377.0, 300.0, 2, 400.0)
            },
        ]);
        let q = detect(&p1, &cx(), None);
        assert_eq!(q.depth, vec![0, 1, 0]);
        let open = q.open.expect("quote open at the page's end");
        // Next page: the attribution line alone, then body.
        let p2 = page(vec![
            block(66.0, 250.0, 250.0, 1, 40.0),
            block(42.0, 377.0, 300.0, 2, 60.0),
        ]);
        assert_eq!(detect(&p2, &cx(), Some(&open)).depth, vec![1, 0]);
        assert_eq!(detect(&p2, &cx(), None).depth, vec![0, 0]);
    }
}
