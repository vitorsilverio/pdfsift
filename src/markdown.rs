//! Stages 6–8 (docs/arquitetura.md): classify the layout blocks (heading, paragraph,
//! list item, code), join paragraphs across column and page breaks, undo line-end
//! hyphenation and emit Markdown (docs/uso.md, achado 011).
//!
//! A pure function over [`crate::layout`] types: no PDFium here, so every rule is
//! unit-tested with synthetic pages. The PDFium side (outline, files, stdout) is in
//! [`crate::convert`].
//!
//! Heading signals, most reliable first (skill pdf-internals, "Signal priority"):
//! the outline, then `H1`..`H6` tags, then typography. Only one source is used per
//! document, so two sources never disagree inside one output. When unsure, a paragraph.

use std::collections::{BTreeMap, BTreeSet};

use crate::captions;
use crate::footnotes::{self, Notes};
use crate::inline::{self, Attr, Context, RichChar};
use crate::layout::group::{
    ALIGN_TOL, BASELINE_TOL, LINE_SPLIT_GAP, SCRIPT_MAX_RATIO, SIZE_TOL, WORD_GAP,
};
use crate::layout::hyphen::{self, Candidate, Decision, DocEvidence, HyphenSignals};
use crate::layout::table::{self, Align, Body};
use crate::layout::{Block, Char, CharKind, Line, Page, Rect, Word};
use crate::links::Link;
use crate::lists::{self, PartKind};
use crate::quotes;

/// One outline (bookmark) entry, flattened in document order.
#[derive(Clone, Debug, PartialEq)]
pub struct OutlineEntry {
    pub title: String,
    /// 1 = top level.
    pub level: usize,
    /// 1-based target page.
    pub page: usize,
}

/// Where headings come from. `Auto` is the product; the others exist to validate each
/// source on the whole corpus (hidden `--heading-source` flag).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeadingSource {
    #[default]
    Auto,
    Outline,
    Tags,
    Typography,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// File name shown in the metadata comment (never an absolute path: determinism).
    pub source_name: String,
    /// 1-based pages to emit; None = all. Analysis always covers the whole document.
    pub pages: Option<BTreeSet<usize>>,
    pub page_markers: bool,
    pub heading_source: HeadingSource,
    /// Images to place in the reading order (achado 016), any order.
    pub images: Vec<Image>,
    /// Assets directory shown in the metadata comment (`images=…`), when a file was
    /// written there.
    pub images_dir: Option<String>,
    /// Scan classification by 1-based page (achado 017). A page missing here was not
    /// classified (an empty one is then reported as possibly scanned).
    pub scans: BTreeMap<usize, ScanNote>,
    /// Label blocks of the figures rendered as one picture (achado 020).
    pub figures: Vec<FigureLabels>,
    /// `/Link` annotations with a URI, any page and order (achado 022).
    pub links: Vec<Link>,
    /// The catalog's `/Lang` (`en-US`), which picks the de-hyphenation's language cues
    /// over the word-count guess (achado 026).
    pub lang: Option<String>,
}

/// Blocks drawn inside a figure that [`crate::figures`] found (achado 020).
#[derive(Clone, Debug, PartialEq)]
pub struct FigureLabels {
    /// 1-based page number.
    pub page: usize,
    /// Bounds of the figure: the [`Image`] with the same page and rect is its picture.
    pub rect: Rect,
    /// Indices into [`Page::blocks`]. They leave the text flow either way, so paragraphs
    /// around the figure join as without it.
    pub blocks: Vec<usize>,
    /// The figure was written as a picture: its labels are dropped (the reader sees
    /// them in the image; token economy). Otherwise (`--no-images`, a failed render)
    /// they follow the figure's placeholder as one `figure text` comment.
    pub rendered: bool,
}

/// An image of the document, already written (or not, with `--no-images`).
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// 1-based page number.
    pub page: usize,
    /// Bounds on the page, top-origin.
    pub rect: Rect,
    /// Link to the file (wrapped by [`crate::assets::md_destination`] on output); None
    /// with `--no-images` (only the alt text is emitted then).
    pub dest: Option<String>,
    /// Alt text from the tags, never invented; may be empty.
    pub alt: String,
}

/// What the scanned-page stage found on a page (achado 017, [`crate::scanned`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanNote {
    /// Not a scan: an empty page is only blank (or holds drawings).
    NotScanned,
    /// Page-sized image(s), no text layer; the page was rendered to this image link
    /// (None when it could not be rendered or written).
    Scanned { image: Option<String> },
    /// The text comes from an invisible OCR layer under the page image.
    OcrLayer,
}

/// The Markdown text and the warnings for stderr.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub markdown: String,
    pub warnings: Vec<String>,
    /// Which heading source was used (for debugging and tests).
    pub heading_source: Option<HeadingSource>,
    /// The emitted headings in order: level, plain text (not escaped), 1-based page.
    /// `pdfsift toc` lists them when the PDF has no outline.
    pub headings: Vec<(u8, String, usize)>,
}

// ---------------------------------------------------------------- tolerances

/// A block whose size is at least this multiple of the body size is heading-sized.
/// Corpus: H3 is 1.17× (Chrome 14/12) or 1.0× (LaTeX, Typst: same size, bold); the
/// largest non-heading text above body size was none (captions and footnotes are
/// smaller). Below this only "bold, short, isolated" can make a heading.
const HEADING_SIZE_RATIO: f32 = 1.15;
/// Headings have at most this many lines (the longest corpus heading, "Tabela sem bordas
/// junto de texto justificado", wraps to 1 line; real papers wrap titles to 2–3).
const MAX_HEADING_LINES: usize = 3;
/// The title may wrap more: LibreOffice two-columns puts the 28 pt title in the first
/// column, 4 lines.
const MAX_TITLE_LINES: usize = 5;
/// And at most this many characters.
const MAX_HEADING_CHARS: usize = 200;
/// The title must be at least this fraction of the largest heading's size (Chrome's
/// title and H1 are both 24 pt, achado 001).
const TITLE_VS_HEADING: f32 = 0.95;
/// A footnote between a paragraph and its continuation is smaller than this fraction
/// of the paragraph's size (corpus footnotes: 0.8×).
const FOOTNOTE_RATIO: f32 = 0.95;

// ---------------------------------------------------------------- classification

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Paragraph,
    Heading(u8),
    /// The list marker is the first word of the first line.
    ListItem,
    Code,
    /// Text drawn inside a figure: (page number, form object).
    Figure((usize, u32)),
    /// A block quote of this depth (achado 025).
    Quote(u8),
    /// A further paragraph of the list item above.
    ListPara,
}

/// The figure (form object) every word of the block is drawn in.
fn figure_of(b: &Block) -> Option<u32> {
    let mut words = b.lines.iter().flat_map(|l| &l.words);
    let first = words.next()?.figure?;
    words
        .all(|w| w.figure.is_some_and(|f| f.object == first.object))
        .then_some(first.object)
}

/// Index of a block: (page index in `pages`, block index in `Page::blocks`).
type BlockId = (usize, usize);

fn block_text(b: &Block) -> String {
    b.lines
        .iter()
        .map(|l| l.text())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lowercased letters and digits only: outline titles and block texts differ in
/// spacing, punctuation and line breaks.
fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// `norm` without a leading section number (`1.2 Motivação` → `motivação`).
fn norm_unnumbered(s: &str) -> String {
    let t = s.trim_start();
    let rest = t.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    if rest.len() < t.len() && rest.starts_with(char::is_whitespace) {
        norm(rest)
    } else {
        norm(t)
    }
}

/// See [`lists::starts_with_marker`]: an em dash opens a quote's attribution or a
/// dialogue line, not an item (achado 025).
fn starts_with_list_marker(b: &Block) -> bool {
    lists::starts_with_marker(b)
}

/// Dominant size of the body text: the size covering most characters.
pub(crate) fn body_size(pages: &[Page]) -> f32 {
    let mut sizes: Vec<(f32, usize)> = Vec::new();
    for w in pages
        .iter()
        .flat_map(|p| &p.blocks)
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.words)
    {
        match sizes
            .iter_mut()
            .find(|(s, _)| (s - w.size).abs() <= SIZE_TOL * s.max(w.size))
        {
            Some((_, n)) => *n += w.len,
            None => sizes.push((w.size, w.len)),
        }
    }
    sizes
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.total_cmp(&a.0)))
        .map_or(0.0, |(s, _)| s)
}

/// Heading level from `H1`..`H6` tags: more than half of the block's chars under the
/// same heading element.
fn tag_level(page: &Page, b: &Block) -> Option<u8> {
    let mut counts = [0usize; 7];
    let mut total = 0;
    for w in b.lines.iter().flat_map(|l| &l.words) {
        for c in page.chars.get(w.chars.clone()).unwrap_or(&[]) {
            if c.ch.is_whitespace() {
                continue;
            }
            total += 1;
            if let Some(l) = c.source.struct_heading {
                counts[usize::from(l.min(6))] += 1;
            }
        }
    }
    let (level, n) = counts
        .iter()
        .enumerate()
        .skip(1)
        .max_by_key(|(i, n)| (**n, std::cmp::Reverse(*i)))?;
    (*n * 2 > total).then(|| u8::try_from(level).unwrap_or(6))
}

/// A block that starts with a list marker (`1.`, `•`) and is neither bold nor larger
/// than the body text. An outline entry or a heading tag on it does not make it a
/// heading: Google Docs gives numbered list items the heading style and tags them
/// `H1` and bookmarks them (finding 049), while the page shows them as body-size
/// regular text. A numbered heading that is typographically a heading (bold or
/// bigger) keeps the source's verdict.
fn plain_list_item(b: &Block, body: f32) -> bool {
    starts_with_list_marker(b) && !b.style.bold && b.size <= body * (1.0 + SIZE_TOL)
}

/// Short, not a sentence, not a list item or code.
fn heading_shaped(b: &Block, max_lines: usize) -> bool {
    let text = block_text(b);
    let ends_like_sentence = text.trim_end().ends_with(['.', ',', ';', ':']);
    !b.style.mono
        && b.lines.len() <= max_lines
        && text.chars().count() <= MAX_HEADING_CHARS
        && text.chars().any(char::is_alphabetic)
        && !ends_like_sentence
        && !starts_with_list_marker(b)
}

/// No other block of the same region shares its vertical extent (rules out table
/// cells: bold header cells sit side by side, achado 006).
fn isolated(page: &Page, i: usize) -> bool {
    let b = &page.blocks[i];
    page.blocks.iter().enumerate().all(|(j, o)| {
        j == i || o.region != b.region || o.bbox.bottom <= b.bbox.top || o.bbox.top >= b.bbox.bottom
    })
}

/// A typographic heading candidate.
#[derive(Clone, Copy, Debug)]
struct TypoCand {
    id: BlockId,
    /// Heading-sized: its size; None for "bold at body size".
    size: Option<f32>,
    lines: usize,
}

/// Typographic heading candidates, in reading order. Up to [`MAX_TITLE_LINES`] lines
/// here: only the title may keep more than [`MAX_HEADING_LINES`] ([`typo_levels`]).
fn typo_candidates(pages: &[Page], body: f32) -> Vec<TypoCand> {
    let mut out = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        for (bi, b) in p.blocks.iter().enumerate() {
            if !heading_shaped(b, MAX_TITLE_LINES) || !isolated(p, bi) {
                continue;
            }
            let lines = b.lines.len();
            if b.size >= HEADING_SIZE_RATIO * body {
                out.push(TypoCand {
                    id: (pi, bi),
                    size: Some(b.size),
                    lines,
                });
            } else if b.style.bold && lines == 1 && (b.size - body).abs() <= SIZE_TOL * body {
                out.push(TypoCand {
                    id: (pi, bi),
                    size: None,
                    lines,
                });
            }
        }
    }
    out
}

/// Index of `s` among the size classes (`None` = bold at body size, its own class).
fn size_class(classes: &mut Vec<Option<f32>>, s: Option<f32>) -> usize {
    let same = |x: &Option<f32>| match (x, s) {
        (Some(x), Some(s)) => (x - s).abs() <= SIZE_TOL * x.max(s),
        (None, None) => true,
        _ => false,
    };
    match classes.iter().position(same) {
        Some(i) => i,
        None => {
            classes.push(s);
            classes.len() - 1
        }
    }
}

/// Levels from typography. Front matter first: on page 1, the candidates before the
/// first one whose size class occurs again are the title (the largest, level 1) and
/// one-off lines that are not headings (LaTeX's 12 pt author line, the `Resumo` label).
/// Then heading sizes ranked from the largest (level 1, as the title: Chrome's title and
/// H1 share 24 pt); bold at body size comes after every size.
fn typo_levels(cands: &[TypoCand]) -> Vec<(BlockId, u8)> {
    let mut classes: Vec<Option<f32>> = Vec::new();
    let class: Vec<usize> = cands
        .iter()
        .map(|c| size_class(&mut classes, c.size))
        .collect();
    let mut counts = vec![0usize; classes.len()];
    for &k in &class {
        counts[k] += 1;
    }
    let first_repeated = class
        .iter()
        .position(|&k| counts[k] >= 2)
        .unwrap_or(cands.len());
    let front: Vec<usize> = (0..first_repeated)
        .filter(|&i| cands[i].id.0 == 0)
        .collect();
    let title = front
        .iter()
        .copied()
        .filter(|&i| cands[i].size.is_some())
        .max_by(|&a, &b| {
            let (sa, sb) = (cands[a].size.unwrap_or(0.0), cands[b].size.unwrap_or(0.0));
            sa.total_cmp(&sb).then(b.cmp(&a))
        });
    let kept: Vec<usize> = (0..cands.len())
        .filter(|i| !front.contains(i) && cands[*i].lines <= MAX_HEADING_LINES)
        .collect();
    let mut sizes: Vec<f32> = kept.iter().filter_map(|&i| cands[i].size).collect();
    sizes.sort_by(|a, b| b.total_cmp(a));
    sizes.dedup_by(|a, b| (*a - *b).abs() <= SIZE_TOL * a.max(*b));
    let mut out: Vec<(BlockId, u8)> = title.map(|t| (cands[t].id, 1)).into_iter().collect();
    for i in kept {
        let rank = match cands[i].size {
            Some(s) => sizes
                .iter()
                .position(|x| (x - s).abs() <= SIZE_TOL * x.max(s))
                .unwrap_or(0),
            None => sizes.len(),
        };
        out.push((cands[i].id, u8::try_from(rank + 1).unwrap_or(6).min(6)));
    }
    out
}

/// Matches outline titles to blocks on their target page, then the next and the previous
/// one (destinations that point just before or after the heading: arXiv 2509.23299's
/// `References` points to p. 5, the heading is at the end of p. 4).
fn outline_levels(pages: &[Page], outline: &[OutlineEntry], body: f32) -> Vec<(BlockId, u8)> {
    let mut taken: BTreeSet<BlockId> = BTreeSet::new();
    let mut out = Vec::new();
    for e in outline {
        let want = norm(&e.title);
        if want.is_empty() {
            continue;
        }
        let want_unnumbered = norm_unnumbered(&e.title);
        let found = [e.page, e.page + 1, e.page.saturating_sub(1)]
            .into_iter()
            .find_map(|n| {
                let pi = n.checked_sub(1)?;
                let p = pages.get(pi)?;
                p.blocks.iter().enumerate().find_map(|(bi, b)| {
                    // Smaller text is a figure label repeating the title (arXiv 2509.23299:
                    // `SSL Encoder` inside Fig. 1, 7.3 pt, before the 10 pt heading).
                    if taken.contains(&(pi, bi))
                        || b.lines.len() > MAX_HEADING_LINES
                        || b.size < FOOTNOTE_RATIO * body
                    {
                        return None;
                    }
                    let t = block_text(b);
                    let hit = norm(&t) == want || norm_unnumbered(&t) == want_unnumbered;
                    hit.then_some((pi, bi))
                })
            });
        if let Some(id) = found {
            taken.insert(id);
            out.push((id, u8::try_from(e.level.clamp(1, 6)).unwrap_or(6)));
        }
    }
    out
}

/// The document title: on page 1, before the first heading, heading-sized and at
/// least as large as the headings. Neither the outline nor (Typst) the tags have it.
fn title(pages: &[Page], body: f32, headings: &[(BlockId, u8)]) -> Option<BlockId> {
    let p = pages.first()?;
    let first_heading = headings
        .iter()
        .filter(|((pi, _), _)| *pi == 0)
        .map(|((_, bi), _)| *bi)
        .min()
        .unwrap_or(p.blocks.len());
    let max_heading = headings
        .iter()
        .filter_map(|((pi, bi), _)| pages.get(*pi)?.blocks.get(*bi).map(|b| b.size))
        .fold(0.0f32, f32::max);
    let min = (HEADING_SIZE_RATIO * body).max(TITLE_VS_HEADING * max_heading);
    p.blocks[..first_heading]
        .iter()
        .enumerate()
        .filter(|(_, b)| b.size >= min && heading_shaped(b, MAX_TITLE_LINES))
        .max_by(|a, b| a.1.size.total_cmp(&b.1.size).then(b.0.cmp(&a.0)))
        .map(|(bi, _)| (0, bi))
}

/// Heading levels for every block, from the best available source.
fn headings(
    pages: &[Page],
    outline: &[OutlineEntry],
    body: f32,
    source: HeadingSource,
) -> (Vec<(BlockId, u8)>, HeadingSource) {
    let use_outline = |found: &[(BlockId, u8)]| {
        // An outline that matches less than half of its entries is about something
        // else (or the titles were rewritten): do not trust it.
        !found.is_empty() && found.len() * 2 >= outline.len()
    };
    // The outline and the tags can both be wrong about a list item (finding 049).
    let not_list_item = |hs: Vec<(BlockId, u8)>| -> Vec<(BlockId, u8)> {
        hs.into_iter()
            .filter(|&((pi, bi), _)| {
                !pages
                    .get(pi)
                    .and_then(|p| p.blocks.get(bi))
                    .is_some_and(|b| plain_list_item(b, body))
            })
            .collect()
    };
    let tagged = || -> Vec<(BlockId, u8)> {
        pages
            .iter()
            .enumerate()
            .flat_map(|(pi, p)| {
                p.blocks
                    .iter()
                    .enumerate()
                    .filter_map(move |(bi, b)| tag_level(p, b).map(|l| ((pi, bi), l)))
            })
            .collect()
    };
    let with_title = |mut hs: Vec<(BlockId, u8)>| {
        if let Some(t) = title(pages, body, &hs) {
            hs.push((t, 1));
        }
        hs
    };
    match source {
        HeadingSource::Outline => (
            with_title(not_list_item(outline_levels(pages, outline, body))),
            HeadingSource::Outline,
        ),
        HeadingSource::Tags => (with_title(not_list_item(tagged())), HeadingSource::Tags),
        HeadingSource::Typography => (
            typo_levels(&typo_candidates(pages, body)),
            HeadingSource::Typography,
        ),
        HeadingSource::Auto => {
            let o = outline_levels(pages, outline, body);
            if use_outline(&o) {
                return (with_title(not_list_item(o)), HeadingSource::Outline);
            }
            let t = not_list_item(tagged());
            if !t.is_empty() {
                return (with_title(t), HeadingSource::Tags);
            }
            (
                typo_levels(&typo_candidates(pages, body)),
                HeadingSource::Typography,
            )
        }
    }
}

// ---------------------------------------------------------------- text

/// Words of one line as emitted (a list item's first line drops its marker).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seg<'a> {
    pub(crate) page: &'a Page,
    pub(crate) words: &'a [Word],
}

/// How two consecutive lines are joined.
#[derive(Debug, PartialEq)]
enum Join {
    Space,
    /// Drop the line-final hyphen (or soft hyphen) and glue.
    DropHyphen,
    /// Keep the hyphen and glue (`segunda-` + `feira`).
    Glue,
}

fn line_join(prev: &Seg, next: &Seg, ev: &DocEvidence) -> Join {
    let (Some(w), Some(n)) = (prev.words.last(), next.words.first()) else {
        return Join::Space;
    };
    let chars = &prev.page.chars;
    if w.text.ends_with('\u{AD}') {
        return Join::DropHyphen;
    }
    let Some(last) = w.chars.end.checked_sub(1).and_then(|i| chars.get(i)) else {
        return Join::Space;
    };
    let before_hyphen = w.text.strip_suffix('-').unwrap_or("");
    // A lone `-` ending the line prefixes the next word (LibreOffice two-columns:
    // `e -` / `chuva`, the source's `-chuva`).
    if w.text == "-" {
        return Join::Glue;
    }
    if last.kind != CharKind::LineEndHyphen || w.text.chars().count() < 2 {
        // `10-` + `20`: PDFium flags no hyphen after a digit; it is never a typesetter
        // hyphen (achado 003), so keep it and glue.
        if before_hyphen.ends_with(|c: char| c.is_ascii_digit()) {
            return Join::Glue;
        }
        // A URL cut at the line end (achado 026).
        if hyphen::url_continues(&w.text, &n.text) {
            return Join::Glue;
        }
        return Join::Space;
    }
    let own_object = (|| {
        let prev_char = chars.get(w.chars.end.checked_sub(2)?)?;
        let (po, ho) = (prev_char.source.object?, last.source.object?);
        if po == ho {
            return Some(false);
        }
        let run = chars.iter().filter(|c| c.source.object == Some(po)).count();
        (run >= 2).then_some(true)
    })();
    let next_first = next.page.chars.get(n.chars.start);
    let cand = Candidate {
        before: before_hyphen
            .trim_start_matches(|c: char| !c.is_alphanumeric())
            .to_string(),
        after: n
            .text
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .to_string(),
        signals: HyphenSignals {
            actual_text: last.source.actual_text.clone(),
            struct_actual_text: last.source.struct_actual_text.clone(),
            hidden_before: last.source.hidden_text_before.clone(),
            next_hidden_before: next_first.and_then(|c| c.source.hidden_text_before.clone()),
            own_object,
        },
    };
    match hyphen::decide(&cand, ev).0 {
        Decision::Join => Join::DropHyphen,
        Decision::Keep => Join::Glue,
    }
}

/// The text of a run of lines, de-hyphenated (achado 003: after reading order and
/// furniture removal, which is where this runs).
pub(crate) fn join_lines(segs: &[Seg], ev: &DocEvidence) -> String {
    join_rich(segs, ev, &[])
        .into_iter()
        .map(|(c, _)| c)
        .collect()
}

/// [`join_lines`] rendered as inline Markdown: emphasis, code spans and the URI links
/// of `links` ([`crate::inline`], achado 022). Escaped, block-start escaping aside.
fn rich_text(segs: &[Seg], ev: &DocEvidence, links: &[Link], ctx: Context) -> String {
    inline::render(&join_rich(segs, ev, links), ctx)
}

/// [`join_lines`] with the inline attributes of every char (`None` for the spaces the
/// joining inserts). The chars are exactly [`join_lines`]'s.
fn join_rich<'a>(segs: &[Seg], ev: &DocEvidence, links: &'a [Link]) -> Vec<RichChar<'a>> {
    let mut out: Vec<RichChar> = Vec::new();
    for (i, s) in segs.iter().enumerate() {
        if i > 0 {
            match line_join(&segs[i - 1], s, ev) {
                Join::Space => out.push((' ', None)),
                Join::DropHyphen => {
                    out.pop();
                }
                Join::Glue => {}
            }
        }
        let leader = leader_words(s.words);
        let mut first = true;
        for (w, _) in s.words.iter().zip(&leader).filter(|(_, l)| !**l) {
            if !first && !w.glued {
                out.push((' ', None));
            }
            first = false;
            let attrs = word_attrs(w, s.page, links);
            out.extend(
                unleadered(&w.text)
                    .chars()
                    .zip(attrs)
                    .map(|(c, a)| (c, Some(a))),
            );
        }
    }
    // Soft hyphens that do not end a line are invisible (Typst leaves them in the text).
    out.retain(|(c, _)| *c != '\u{AD}');
    out
}

/// A char is under a link when its x-centre is inside the annotation's rect and so is a
/// point this many em above its baseline (the middle of a lowercase letter). Link rects
/// on kitchen-sink are 12.5–14.8 pt tall around 10–12 pt text, and that point sits
/// 2.3–5.5 pt inside them. Loose char boxes (1.4 em tall) cannot be compared by area.
const LINK_MID: f32 = 0.3;

/// TeX math fonts: the descriptor flags them italic (`CMMI10`, even `CMSY10`), but
/// their letters are math variables, not emphasis (2509.23299: 90 `CMMI10` objects).
fn math_font(font: &str) -> bool {
    const MATH: &[&str] = &[
        "cmmi",
        "cmsy",
        "cmex",
        "cmbsy",
        "msam",
        "msbm",
        "eufm",
        "eusm",
        "rsfs",
        "txsys",
        "txmi",
        "pxsys",
        "pxmi",
        "lmmath",
        "stixmath",
        "cambriamath",
        "symbol",
    ];
    let f = font.to_ascii_lowercase();
    MATH.iter().any(|m| f.contains(m))
}

/// The URI of the first link of page `page` whose rect holds (x, y).
fn link_at(links: &[Link], page: usize, x: f32, y: f32) -> Option<&str> {
    links
        .iter()
        .find(|l| {
            l.page == page
                && x >= l.rect.left
                && x <= l.rect.right
                && y >= l.rect.top
                && y <= l.rect.bottom
        })
        .map(|l| l.uri.as_str())
}

/// Inline attributes of the chars of a word: its style, and per char the link whose
/// rect holds the char (by the char's box when the word's text lines up with its chars,
/// else by the word's box: superscripts rewritten as `¹`).
fn word_attrs<'a>(w: &Word, page: &Page, links: &'a [Link]) -> Vec<Attr<'a>> {
    let code = w.style.mono;
    let math = math_font(&w.font);
    let base = Attr {
        bold: w.style.bold && !code && !math,
        italic: w.style.italic && !code && !math,
        code,
        link: None,
    };
    let n = w.text.chars().count();
    if !links.iter().any(|l| l.page == page.number) {
        return vec![base; n];
    }
    let at = |x: f32, baseline: f32, size: f32| {
        link_at(links, page.number, x, baseline - LINK_MID * size)
    };
    match word_char_indices(w, &page.chars) {
        Some(idx) => idx
            .iter()
            .map(|&i| Attr {
                link: page
                    .chars
                    .get(i)
                    .and_then(|c| at(c.bbox.center_x(), c.baseline, c.size)),
                ..base
            })
            .collect(),
        None => vec![
            Attr {
                link: at(w.bbox.center_x(), w.baseline, w.size),
                ..base
            };
            n
        ],
    }
}

// ---------------------------------------------------------------- superscripts

/// A smaller glyph is a superscript when its baseline is at least this many em (of the
/// line's size) above the line's baseline. Footnote marks on kitchen-sink: LaTeX 0.36
/// (call, 7/10 pt) and 0.36 (footnote, 6/8 pt), LibreOffice 0.39 (7/12 pt), Chrome 0.42
/// (10/12 pt). [`BASELINE_TOL`] (0.15) is what the same baseline tolerates; subscripts
/// sit below the baseline and never qualify.
const SCRIPT_RAISE: f32 = 0.2;
/// A digit at body size and on the body baseline is still a superscript when its ink
/// starts at least this many em above the baseline: Typst draws footnote marks as the
/// font's superscript glyphs (`frase.1`, `1Notas`, achado 011), ink bottom 0.36 em above
/// the baseline in both places. Ordinary digits sit on the baseline, old-style ones go
/// below it.
const INK_RAISE: f32 = 0.25;
/// …and its ink is at most this many em tall (Typst superscript `1`: 0.34 em; lining
/// digits 0.62–0.70 em), so a digit with an odd ink box alone never qualifies.
const INK_MAX_HEIGHT: f32 = 0.5;

/// Unicode superscript form of a char that has one. `,` stays as it is, so affiliation
/// lists read `²,¹`. Letters are left out on purpose: a raised run with a letter
/// (`−(1−γ)`, an exponent) is not converted at all, rather than half-converted.
fn superscript_char(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' | '−' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        ',' => ',',
        _ => return None,
    })
}

/// A smaller, raised glyph: the script rule of line grouping ([`SCRIPT_MAX_RATIO`]) plus
/// [`SCRIPT_RAISE`]. Code (mono) is never touched.
fn is_raised(c: &Char, base: f32, size: f32) -> bool {
    !c.style.mono
        && size > 0.0
        && c.size <= SCRIPT_MAX_RATIO * size
        && base - c.baseline >= SCRIPT_RAISE * size
}

/// A digit at the line's size and baseline drawn as a superscript glyph, seen only in
/// its ink (Typst, [`INK_RAISE`]).
fn has_raised_ink(c: &Char, base: f32, size: f32) -> bool {
    c.ch.is_ascii_digit()
        && !c.style.mono
        && size > 0.0
        && (c.baseline - base).abs() <= BASELINE_TOL * size
        && c.ink.is_some_and(|ink| {
            let h = ink.bottom - ink.top;
            h > 0.0 && h <= INK_MAX_HEIGHT * c.size && base - ink.bottom >= INK_RAISE * c.size
        })
}

/// Indices into `chars` of the word's text chars, one per char of `w.text` (the chars
/// `group::words` did not skip). None when they do not line up (a vector bullet).
fn word_char_indices(w: &Word, chars: &[Char]) -> Option<Vec<usize>> {
    let idx: Vec<usize> = w
        .chars
        .clone()
        .filter(|&i| {
            chars.get(i).is_some_and(|c| {
                !(c.ch.is_whitespace() || c.ch.is_control() || c.ch == '\u{FFFE}')
                    && c.size > 0.0
                    && c.bbox.width() >= 0.0
            })
        })
        .collect();
    let same = idx.len() == w.text.chars().count()
        && idx
            .iter()
            .zip(w.text.chars())
            .all(|(&i, t)| chars.get(i).is_some_and(|c| c.ch == t));
    (same && !idx.is_empty()).then_some(idx)
}

/// Writes superscript footnote marks and exponents as Unicode superscripts, so the text
/// never reads `frase.1`, `frase. 1` or `1Notas` (achado 011). Only on the pages' blocks;
/// the chars, and so de-hyphenation, are untouched.
fn mark_superscripts(page: &mut Page) {
    let Page { blocks, chars, .. } = page;
    for line in blocks.iter_mut().flat_map(|b| b.lines.iter_mut()) {
        superscript_line(line, chars);
    }
}

/// - A run of adjacent raised words ([`is_raised`]) is converted when every char has a
///   superscript form and one is a digit (`1`, `2,1`, `−3`); otherwise it is left as is.
/// - Digits with raised ink ([`has_raised_ink`]) are converted inside their word
///   (Typst: `frase.1` is one word).
/// - A converted mark touching the previous word (gap ≤ [`WORD_GAP`]) is glued to it
///   (`frase.¹`), and so is punctuation right after it (`Tan¹,`).
/// - A line that starts with a mark glued to a letter gets a space (`¹ Notas`).
///
/// Baseline digits, non-digit scripts (`º`, `ª`, `*`, `†`) and subscripts stay.
fn superscript_line(line: &mut Line, chars: &[Char]) {
    let (base, size) = (line.baseline, line.size);
    let words = std::mem::take(&mut line.words);
    let n = words.len();
    let idx: Vec<Option<Vec<usize>>> = words.iter().map(|w| word_char_indices(w, chars)).collect();
    let flags = |k: usize, f: &dyn Fn(&Char) -> bool| -> Vec<bool> {
        idx[k].as_ref().map_or_else(Vec::new, |v| {
            v.iter().map(|&i| chars.get(i).is_some_and(f)).collect()
        })
    };
    let raised: Vec<bool> = (0..n)
        .map(|k| {
            let f = flags(k, &|c| is_raised(c, base, size));
            !f.is_empty() && f.iter().all(|&x| x)
        })
        .collect();
    let adjacent: Vec<bool> = (0..n)
        .map(|k| k > 0 && words[k].bbox.left - words[k - 1].bbox.right <= WORD_GAP * size)
        .collect();

    // Per word, which of its chars become superscripts.
    let mut convert: Vec<Vec<bool>> = (0..n)
        .map(|k| flags(k, &|c| has_raised_ink(c, base, size)))
        .collect();
    let mut k = 0;
    while k < n {
        if !raised[k] {
            k += 1;
            continue;
        }
        let mut end = k + 1;
        while end < n && raised[end] && adjacent[end] {
            end += 1;
        }
        let text: String = words[k..end].iter().map(|w| w.text.as_str()).collect();
        if text.chars().any(|c| c.is_ascii_digit())
            && text.chars().all(|c| superscript_char(c).is_some())
        {
            for c in &mut convert[k..end] {
                c.iter_mut().for_each(|x| *x = true);
            }
        }
        k = end;
    }

    let mut out: Vec<Word> = Vec::with_capacity(n);
    for (k, mut w) in words.into_iter().enumerate() {
        let conv = &convert[k];
        if !conv.contains(&true) {
            let after_mark = k > 0 && convert[k - 1].last() == Some(&true);
            if after_mark && adjacent[k] && w.text.starts_with([',', '.', ';', ':', ')', ']']) {
                w.glued = true;
            }
            out.push(w);
            continue;
        }
        let text: Vec<char> = w.text.chars().collect();
        w.text = text
            .iter()
            .zip(conv)
            .map(|(&t, &f)| {
                if f {
                    superscript_char(t).unwrap_or(t)
                } else {
                    t
                }
            })
            .collect();
        if conv[0] && adjacent[k] {
            w.glued = true;
        }
        // `1Notas` at the start of a line: split the mark from the text.
        let lead = conv.iter().take_while(|&&f| f).count();
        let split = (k == 0 && lead < text.len() && text[lead].is_alphabetic())
            .then(|| idx[k].as_ref().and_then(|v| v.get(lead).copied()))
            .flatten();
        let Some(at) = split else {
            out.push(w);
            continue;
        };
        let cut = chars.get(at).map_or(w.bbox.left, |c| c.bbox.left);
        let mut mark = w.clone();
        mark.text = w.text.chars().take(lead).collect();
        mark.len = lead;
        mark.chars = w.chars.start..at;
        mark.bbox.right = cut;
        let mut rest = w;
        rest.text = rest.text.chars().skip(lead).collect();
        rest.len = text.len() - lead;
        rest.chars = at..rest.chars.end;
        rest.bbox.left = cut;
        rest.glued = false;
        out.push(mark);
        out.push(rest);
    }
    line.words = out;
}

// ---------------------------------------------------------------- escaping

/// Escapes characters that Markdown would read as inline structure.
fn escape_inline(s: &str) -> String {
    escape_text(s, false)
}

/// [`escape_inline`] for an image's alt text: an unmatched `[` or `]` would end (or
/// break) the `![…]` (achado 018), so those are escaped too; balanced pairs such as
/// USGS's `[USGS]` are valid inside it and stay.
fn escape_alt(s: &str) -> String {
    escape_text(s, true)
}

fn escape_text(s: &str, alt: bool) -> String {
    let chars: Vec<char> = s.chars().collect();
    let flags = escape_flags(&chars, alt);
    let mut out = String::with_capacity(s.len());
    for (&c, f) in chars.iter().zip(flags) {
        if f {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Which chars of `chars` [`escape_text`] escapes (shared with [`crate::inline`], which
/// escapes the plain text around its markers with the same context).
pub(crate) fn escape_flags(chars: &[char], alt: bool) -> Vec<bool> {
    let mut unmatched = vec![false; chars.len()];
    if alt {
        let mut open = Vec::new();
        for (i, &c) in chars.iter().enumerate() {
            match c {
                '[' => open.push(i),
                ']' if open.pop().is_none() => unmatched[i] = true,
                _ => {}
            }
        }
        for i in open {
            unmatched[i] = true;
        }
    }
    chars
        .iter()
        .enumerate()
        .map(|(i, &c)| match c {
            '\\' | '*' | '`' => true,
            '[' | ']' if unmatched[i] => true,
            // A bracket pair is a link only when `]` is followed by `(`, `[` or `:` (our
            // output has no reference definitions), so citations like `[14]` stay
            // unescaped: that saves tokens on every reference of a paper.
            '[' => false,
            ']' => chars
                .get(i + 1)
                .is_some_and(|n| matches!(*n, '(' | '[' | ':' | footnotes::CALL_OPEN)),
            // Only a `<` that could open an HTML tag or an autolink.
            '<' => chars
                .get(i + 1)
                .is_some_and(|n| n.is_ascii_alphabetic() || matches!(n, '/' | '!' | '?')),
            // `snake_case` cannot open emphasis; only a word-boundary `_` can.
            '_' => {
                let prev = i.checked_sub(1).and_then(|j| chars.get(j));
                let next = chars.get(i + 1);
                !(prev.is_some_and(|c| c.is_alphanumeric())
                    && next.is_some_and(|c| c.is_alphanumeric()))
            }
            _ => false,
        })
        .collect()
}

/// Escapes what would start a block at the beginning of a line: `#`, `>`, `-`, `+`,
/// `=`, `~`, `|`, and `1.` / `1)`.
#[cfg(test)]
fn escape_block_start(s: &str) -> String {
    block_start(escape_inline(s))
}

/// [`escape_block_start`] for text already escaped inline (and maybe with inline
/// markers, which never start a block: `**`, `` ` ``, `[`).
fn block_start(t: String) -> String {
    if t.starts_with(['#', '>', '-', '+', '=', '~', '|']) {
        return format!("\\{t}");
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 9 {
        let rest = &t[digits..];
        if let Some(r) = rest.strip_prefix(['.', ')'])
            && (r.is_empty() || r.starts_with(' '))
        {
            let (n, d) = t.split_at(digits);
            return format!("{n}\\{d}");
        }
    }
    t
}

/// HTML comments must not contain `--`.
fn comment_safe(s: &str) -> String {
    let mut out = s.replace("--", "- -");
    while out.contains("--") {
        out = out.replace("--", "- -");
    }
    out
}

// ---------------------------------------------------------------- emission

/// One element of the output in reading order, before text emission: the single source
/// that both the Markdown ([`render`]) and the JSON ([`crate::json`]) are written from.
pub(crate) enum Item<'a> {
    /// Start of a page. Always present; the Markdown drops it with `--no-page-markers`.
    PageMarker(usize),
    /// Destination (None: alt text only), alt text (the caption, else the `/Alt`), the
    /// `/Alt` when it describes more than the caption (achado 018), and whether it is a
    /// figure rendered as one picture (achado 020).
    Image(Option<String>, String, Option<String>, bool),
    NoText(usize),
    /// Blank page (classified, not a scan).
    Blank(usize),
    /// Scanned page and the link to its rendered image (achado 017).
    Scanned(usize, Option<String>),
    /// The page's text comes from an invisible OCR layer.
    OcrLayer(usize),
    /// Level, lines, and (page, baseline of the last line, size) to rejoin a heading
    /// cut in two on one line.
    Heading(u8, Vec<Seg<'a>>, (usize, f32, f32)),
    Paragraph {
        segs: Vec<Seg<'a>>,
        size: f32,
        /// The last line reaches the block's right edge (see [`full_last_line`]).
        full_last: bool,
        /// Block quote depth (0: not quoted; achado 025).
        quote: u8,
    },
    /// Marker text, marker left x and size (for nesting), the item's lines, and the x of
    /// the item's text (a later paragraph there belongs to the item).
    List {
        marker: String,
        x: f32,
        size: f32,
        segs: Vec<Seg<'a>>,
        text_x: f32,
    },
    /// A further paragraph of the list item above it, indented like its text (achado 025).
    /// `x` and `text_x` are the item's.
    ListPara {
        segs: Vec<Seg<'a>>,
        size: f32,
        marker: String,
        x: f32,
        text_x: f32,
    },
    Code(String),
    /// A table (achado 013): a grid, or rows laid out by x when the grid is uncertain.
    Table(TableItem<'a>),
    /// Labels drawn inside one figure (form XObject, achado 012), in reading order.
    FigureText((usize, u32), Vec<String>),
    /// A footnote or endnote definition (decision 0005, achado 024): label, page and its
    /// lines (the mark left out).
    Footnote {
        label: String,
        page: usize,
        segs: Vec<Seg<'a>>,
    },
}

/// A paragraph may continue in the next column or page: it does not end a sentence.
fn open_ended(segs: &[Seg]) -> bool {
    let Some(w) = segs.last().and_then(|s| s.words.last()) else {
        return false;
    };
    let t = w
        .text
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']', '*']);
    !t.ends_with(['.', '!', '?', ';', '…'])
}

fn ends_with_colon(segs: &[Seg]) -> bool {
    segs.last()
        .and_then(|s| s.words.last())
        .is_some_and(|w| w.text.ends_with(':'))
}

/// A justified line ends at the block's right edge within 0.05 pt (finding 002);
/// a ragged one can fall short by several em, so 1 em only accepts lines that are
/// visibly full. One-line blocks give no reference edge.
const FULL_LINE_TOL: f32 = 1.0;

fn full_last_line(b: &Block) -> bool {
    full_last(&b.lines, b.size)
}

fn full_last(lines: &[Line], size: f32) -> bool {
    let right = lines
        .iter()
        .map(|l| l.bbox.right)
        .fold(f32::NEG_INFINITY, f32::max);
    lines.len() >= 2
        && lines
            .last()
            .is_some_and(|l| l.bbox.right >= right - FULL_LINE_TOL * size)
}

fn starts_lowercase(b: &Block) -> bool {
    b.lines
        .first()
        .and_then(|l| l.words.first())
        .and_then(|w| w.text.chars().next())
        .is_some_and(char::is_lowercase)
}

/// Code block lines with the source indentation: each word at its column, using the
/// monospace advance of the block.
fn code_text(b: &Block) -> String {
    let words = || b.lines.iter().flat_map(|l| &l.words);
    let mut adv: Vec<f32> = words()
        .filter(|w| w.len > 0)
        .map(|w| w.bbox.width() / w.len as f32)
        .filter(|a| *a > 0.0)
        .collect();
    adv.sort_by(f32::total_cmp);
    let Some(&cw) = adv.get(adv.len() / 2) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for l in &b.lines {
        let mut s = String::new();
        let mut col = 0usize;
        for (i, w) in l.words.iter().enumerate() {
            let at = ((w.bbox.left - b.bbox.left) / cw).round().max(0.0) as usize;
            let at = at.min(col + 200);
            if i > 0 && !w.glued && at <= col {
                s.push(' ');
                col += 1;
            }
            while col < at {
                s.push(' ');
                col += 1;
            }
            s.push_str(&w.text);
            col += w.text.chars().count();
        }
        lines.push(s.trim_end().to_string());
    }
    lines.join("\n")
}

pub(crate) fn list_number(marker: &str) -> Option<u64> {
    let body = marker.strip_suffix(['.', ')'])?;
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    body.parse().ok()
}

/// Language of the text for the de-hyphenation cues (achado 026): the catalog's `/Lang`
/// when it names Portuguese or English, else the count of common words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Language {
    Portuguese,
    English,
    Other,
}

fn language(pages: &[Page], lang: Option<&str>) -> Language {
    let primary = lang
        .map(|l| {
            l.split(['-', '_'])
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
        })
        .unwrap_or_default();
    match primary.as_str() {
        "pt" => return Language::Portuguese,
        "en" => return Language::English,
        "" => {}
        _ => return Language::Other,
    }
    let (pt, en) = common_words(pages);
    if pt > en {
        Language::Portuguese
    } else if en > pt {
        Language::English
    } else {
        Language::Other
    }
}

fn common_words(pages: &[Page]) -> (usize, usize) {
    const PT: &[&str] = &[
        "de", "que", "não", "uma", "com", "para", "os", "as", "da", "do", "em", "é", "um",
    ];
    const EN: &[&str] = &[
        "the", "of", "and", "to", "is", "in", "that", "with", "for", "a",
    ];
    let (mut pt, mut en) = (0usize, 0usize);
    for w in pages
        .iter()
        .flat_map(|p| &p.blocks)
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.words)
    {
        let t = w.text.to_lowercase();
        pt += usize::from(PT.contains(&t.as_str()));
        en += usize::from(EN.contains(&t.as_str()));
    }
    (pt, en)
}

/// What [`build`] produces: the items in reading order and what emitting their text
/// needs.
pub(crate) struct Built<'a> {
    pub(crate) items: Vec<Item<'a>>,
    pub(crate) ev: DocEvidence,
    pub(crate) warnings: Vec<String>,
    pub(crate) heading_source: HeadingSource,
    /// 1-based numbers of the emitted pages, and the document's page count.
    pub(crate) shown: Vec<usize>,
    pub(crate) total: usize,
}

/// The pages as [`build`] wants them: superscripts marked, then footnote calls and
/// marks rewritten ([`footnotes::apply`]).
pub(crate) fn prepare(pages: &[Page]) -> (Vec<Page>, Notes) {
    let mut pages = pages.to_vec();
    pages.iter_mut().for_each(mark_superscripts);
    let mut last = crate::lists::Enumerator::default();
    for p in &mut pages {
        crate::lists::split_glued_enumerators(p, &mut last);
    }
    let body = body_size(&pages);
    let notes = footnotes::apply(&mut pages, body);
    (pages, notes)
}

/// Converts analysed pages into Markdown.
pub fn render(pages: &[Page], outline: &[OutlineEntry], opts: &Options) -> Output {
    let (pages, notes) = prepare(pages);
    let built = build(&pages, &notes, outline, opts);
    let markdown = markdown_text(&built, opts);
    let headings = built
        .items
        .iter()
        .filter_map(|it| match it {
            Item::Heading(l, segs, (page, _, _)) => {
                Some((*l, footnotes::strip(&join_lines(segs, &built.ev)), *page))
            }
            _ => None,
        })
        .collect();
    Output {
        markdown,
        warnings: built.warnings,
        heading_source: Some(built.heading_source),
        headings,
    }
}

/// Classifies the blocks of [`prepare`]d pages into [`Item`]s: every structural decision
/// of the conversion (headings, paragraphs joined across breaks, lists, tables, images
/// and captions, page notes) is taken here, once, for every output format.
pub(crate) fn build<'a>(
    pages: &'a [Page],
    notes: &Notes,
    outline: &[OutlineEntry],
    opts: &Options,
) -> Built<'a> {
    let body = body_size(pages);
    let (heads, used) = headings(pages, outline, body, opts.heading_source);
    let level_of = |id: BlockId| heads.iter().find(|(h, _)| *h == id).map(|(_, l)| *l);
    let chars: Vec<Vec<crate::layout::Char>> = pages.iter().map(|p| p.chars.clone()).collect();
    let lang = language(pages, opts.lang.as_deref());
    let mut ev = DocEvidence::from_pages(&chars, lang == Language::Portuguese);
    ev.english = lang == Language::English;
    let selected = |n: usize| opts.pages.as_ref().is_none_or(|s| s.contains(&n));
    // Scanned pages, warned about once per kind at the end (a scanned book is one
    // warning, not hundreds).
    let mut no_layer: Vec<(usize, Option<String>)> = Vec::new();
    let mut ocr: Vec<usize> = Vec::new();

    // Tables of every page first (achado 013), so a table cut by a page break is joined
    // with its continuation (achado 027). Headings, figure text and footnotes never take
    // part; a code block only as a cell inside a table (achado 022).
    let page_tables: Vec<Vec<table::Table>> = pages
        .iter()
        .enumerate()
        .map(|(pi, p)| {
            let labels = figure_labels(opts, p.number);
            let ok = |bi: usize| {
                let b = &p.blocks[bi];
                !notes.is_def(pi, bi)
                    && figure_of(b).is_none()
                    && !labels.contains(&bi)
                    && level_of((pi, bi)).is_none()
            };
            // Bold lines between the rows of a table are its group labels (NOAA
            // KLM guide p. 4); only the heading stage took them, the table stage decides by
            // geometry whether they lie inside one.
            let label = |bi: usize| {
                let b = &p.blocks[bi];
                !notes.is_def(pi, bi)
                    && figure_of(b).is_none()
                    && !labels.contains(&bi)
                    && level_of((pi, bi)).is_some()
            };
            table::detect_labeled(
                p,
                |bi| ok(bi) && !p.blocks[bi].style.mono,
                |bi| ok(bi) && p.blocks[bi].style.mono,
                label,
            )
        })
        .collect();
    // Table captions (achado 031, decision 0009), before the chains: a caption that
    // only says the table continues may sit above the next page's part.
    let page_caps: Vec<Vec<Option<captions::TableCaption>>> = pages
        .iter()
        .enumerate()
        .map(|(pi, p)| {
            let labels = figure_labels(opts, p.number);
            let parts: Vec<&[usize]> = page_tables[pi]
                .iter()
                .map(|t| t.blocks.as_slice())
                .collect();
            let eligible = |bi: usize| {
                let b = &p.blocks[bi];
                !notes.is_def(pi, bi)
                    && figure_of(b).is_none()
                    && !labels.contains(&bi)
                    && level_of((pi, bi)).is_none()
                    && !b.style.mono
                    && !starts_with_list_marker(b)
            };
            captions::find_tables(p, &parts, &eligible)
        })
        .collect();
    let chains = table_chains(pages, &page_tables, &page_caps, notes, opts);

    let mut items: Vec<Item> = Vec::new();
    // A quote the previous page ended in (achado 025).
    let mut quote_open: Option<quotes::Open> = None;
    for (pi, p) in pages.iter().enumerate() {
        if !selected(p.number) {
            continue;
        }
        items.push(Item::PageMarker(p.number));
        // Images of the page, by the block they come before (achado 016).
        let mut page_images: Vec<&Image> =
            opts.images.iter().filter(|i| i.page == p.number).collect();
        page_images.sort_by(|a, b| {
            a.rect
                .top
                .total_cmp(&b.rect.top)
                .then(a.rect.left.total_cmp(&b.rect.left))
        });
        let rects: Vec<Rect> = page_images.iter().map(|i| i.rect).collect();
        let slots = place_images(p, &rects);
        let mut order: Vec<(usize, &Image)> = slots.into_iter().zip(page_images).collect();
        // Stable: same slot keeps the top-to-bottom order.
        order.sort_by_key(|(s, _)| *s);
        // Labels of figures found by `figures` (achado 020) leave the text flow.
        let labels = figure_labels(opts, p.number);
        // Tables first: their blocks are replaced by one item (achado 013).
        let tables = &page_tables[pi];
        let mut in_table = vec![None; p.blocks.len()];
        for (ti, t) in tables.iter().enumerate() {
            for &bi in &t.blocks {
                if let Some(x) = in_table.get_mut(bi) {
                    *x = Some(ti);
                }
            }
        }
        // Captions (achado 018): the caption becomes the image's alt text and is not
        // emitted again; the `/Alt` stays only when it says more than the caption.
        let mut is_caption = vec![false; p.blocks.len()];
        // Table captions leave the text flow: each comes back once, right before its
        // table (decision 0009), or not at all on a continuation part (achado 027).
        for c in page_caps[pi].iter().flatten() {
            for &bi in &c.blocks {
                if let Some(x) = is_caption.get_mut(bi) {
                    *x = true;
                }
            }
        }
        let alts: Vec<(String, Option<String>)> = {
            let rects: Vec<Rect> = order.iter().map(|(_, i)| i.rect).collect();
            let tag_alts: Vec<&str> = order.iter().map(|(_, i)| i.alt.as_str()).collect();
            let eligible = |bi: usize| {
                let b = &p.blocks[bi];
                in_table[bi].is_none()
                    && !is_caption[bi]
                    && !notes.is_def(pi, bi)
                    && figure_of(b).is_none()
                    && !labels.contains(&bi)
                    && level_of((pi, bi)).is_none()
                    && !b.style.mono
                    && !starts_with_list_marker(b)
            };
            let caps = captions::find(p, &rects, &tag_alts, &eligible);
            order
                .iter()
                .zip(caps)
                .map(|((_, img), cap)| {
                    let Some(cap) = cap else {
                        return (img.alt.clone(), None);
                    };
                    let mut segs = Vec::new();
                    for &bi in &cap.blocks {
                        is_caption[bi] = true;
                        segs.extend(p.blocks[bi].lines.iter().map(|l| Seg {
                            page: p,
                            words: &l.words,
                        }));
                    }
                    let text = join_lines(&segs, &ev);
                    let desc = (!captions::redundant(&img.alt, &text)).then(|| img.alt.clone());
                    (text, desc)
                })
                .collect()
        };
        // Block quotes and list paragraphs (achado 025): body text only.
        let body_block = |bi: usize| {
            let b = &p.blocks[bi];
            !is_caption[bi]
                && in_table[bi].is_none()
                && figure_of(b).is_none()
                && !labels.contains(&bi)
                && level_of((pi, bi)).is_none()
                && !b.style.mono
        };
        let list_para = list_paragraphs(p, &body_block, open_item(&items));
        // Front matter (page 1 up to the first heading after the title): authors and
        // abstracts are indented like quotes (LibreOffice two-columns), so only tags
        // make a quote there.
        let front_end = if pi == 0 {
            let hs: Vec<usize> = (0..p.blocks.len())
                .filter(|&bi| level_of((pi, bi)).is_some())
                .collect();
            match hs.as_slice() {
                [] => p.blocks.len(),
                [0, rest @ ..] => rest.first().copied().unwrap_or(p.blocks.len()),
                [h, ..] => *h,
            }
        } else {
            0
        };
        let quote_text = |bi: usize| {
            let b = &p.blocks[bi];
            body_block(bi) && !list_para[bi] && !starts_with_list_marker(b)
        };
        let quoted = quotes::detect(
            p,
            &quotes::Context {
                eligible: &quote_text,
                geometric: &|bi| bi >= front_end,
                body,
            },
            quote_open.as_ref(),
        );
        quote_open = quoted.open.clone();
        let mut next_image = 0;
        let mut push_images = |items: &mut Vec<Item<'_>>, upto: usize| {
            while let Some((s, img)) = order.get(next_image)
                && *s <= upto
            {
                let (alt, desc) = alts[next_image].clone();
                let figure = opts
                    .figures
                    .iter()
                    .find(|f| f.page == img.page && f.rect == img.rect);
                items.push(Item::Image(img.dest.clone(), alt, desc, figure.is_some()));
                // Labels of a figure without a picture (achado 020).
                if let Some(f) = figure.filter(|f| !f.rendered && !f.blocks.is_empty()) {
                    let texts = f
                        .blocks
                        .iter()
                        .filter_map(|&bi| p.blocks.get(bi))
                        .map(block_text)
                        .collect();
                    items.push(Item::FigureText((p.number, u32::MAX), texts));
                }
                next_image += 1;
            }
        };
        match opts.scans.get(&p.number) {
            Some(ScanNote::Scanned { image }) => {
                items.push(Item::Scanned(p.number, image.clone()));
                no_layer.push((p.number, image.clone()));
            }
            Some(ScanNote::OcrLayer) if !p.blocks.is_empty() => {
                items.push(Item::OcrLayer(p.number));
                ocr.push(p.number);
            }
            Some(_) if p.blocks.is_empty() => items.push(Item::Blank(p.number)),
            None if p.blocks.is_empty() => {
                items.push(Item::NoText(p.number));
                no_layer.push((p.number, None));
            }
            _ => {}
        }
        if p.blocks.is_empty() {
            push_images(&mut items, usize::MAX);
            continue;
        }
        let mut emitted = vec![false; tables.len()];
        // Footnote definitions go after the page's last block (decision 0005).
        let mut page_notes: Vec<Item> = Vec::new();
        for (bi, b) in p.blocks.iter().enumerate() {
            push_images(&mut items, bi);
            if is_caption[bi] {
                continue;
            }
            if let Some(defs) = notes.defs.get(&(pi, bi)) {
                for d in defs {
                    let segs = b
                        .lines
                        .get(d.lines.clone())
                        .unwrap_or(&[])
                        .iter()
                        .enumerate()
                        .map(|(k, l)| Seg {
                            page: p,
                            words: if k == 0 {
                                l.words.get(1..).unwrap_or(&[])
                            } else {
                                &l.words
                            },
                        })
                        .chain(d.more.iter().flat_map(|&(mp, mb)| {
                            let page = &pages[mp];
                            page.blocks[mb].lines.iter().map(move |l| Seg {
                                page,
                                words: &l.words,
                            })
                        }))
                        .collect();
                    let it = Item::Footnote {
                        label: d.label.clone(),
                        page: p.number,
                        segs,
                    };
                    if d.endnote {
                        items.push(it);
                    } else {
                        page_notes.push(it);
                    }
                }
                continue;
            }
            // The rest of a note: emitted with it, unless its page is not shown.
            if notes
                .cont
                .get(&(pi, bi))
                .is_some_and(|&dp| selected(pages[dp].number))
            {
                continue;
            }
            if let Some(ti) = in_table[bi] {
                if !emitted[ti] {
                    emitted[ti] = true;
                    if let Some(t) = table_item(pages, &page_tables, &page_caps, &chains, (pi, ti))
                    {
                        items.push(Item::Table(t));
                    }
                }
                continue;
            }
            let range_segs = |r: std::ops::Range<usize>, skip: bool| -> Vec<Seg> {
                b.lines
                    .get(r)
                    .unwrap_or(&[])
                    .iter()
                    .enumerate()
                    .map(|(k, l)| Seg {
                        page: p,
                        words: if skip && k == 0 {
                            l.words.get(1..).unwrap_or(&[])
                        } else {
                            &l.words
                        },
                    })
                    .collect()
            };
            let segs = |skip: bool| range_segs(0..b.lines.len(), skip);
            let kind = match (figure_of(b), level_of((pi, bi))) {
                _ if labels.contains(&bi) => continue,
                (Some(f), _) => Kind::Figure((p.number, f)),
                (None, Some(l)) => Kind::Heading(l),
                (None, None) if b.style.mono => Kind::Code,
                (None, None) if list_para[bi] => Kind::ListPara,
                (None, None) if quoted.depth[bi] > 0 => Kind::Quote(quoted.depth[bi]),
                (None, None) if starts_with_list_marker(b) => Kind::ListItem,
                (None, None) => Kind::Paragraph,
            };
            match kind {
                Kind::Heading(l) => {
                    let base = b.lines.first().map_or(0.0, |l| l.baseline);
                    let end = b.lines.last().map_or(0.0, |l| l.baseline);
                    // `4.` and `CONCLUSIONS` are two blocks when the number sits far
                    // from the text (arXiv 2509.09931, a gap wider than LINE_SPLIT_GAP).
                    if let Some(Item::Heading(pl, ps, (pp, pb, psize))) = items.last_mut()
                        && *pl == l
                        && *pp == p.number
                        && (base - *pb).abs() <= BASELINE_TOL * psize.max(b.size)
                    {
                        ps.extend(segs(false));
                        *pb = end;
                        continue;
                    }
                    items.push(Item::Heading(l, segs(false), (p.number, end, b.size)));
                }
                Kind::Code => items.push(Item::Code(code_text(b))),
                Kind::Figure(f) => {
                    let t = block_text(b);
                    match items.last_mut() {
                        Some(Item::FigureText(g, texts)) if *g == f => texts.push(t),
                        _ => items.push(Item::FigureText(f, vec![t])),
                    }
                }
                Kind::ListItem | Kind::ListPara => {
                    // A block may hold more items (glued enumerators), the paragraph
                    // after the list, and, when it does not open with a marker, more
                    // text of the item open before it (achado 025).
                    let open = if kind == Kind::ListPara {
                        open_item(&items).map(|(o, _)| o)
                    } else {
                        None
                    };
                    for part in crate::lists::split(b, open.as_ref()) {
                        let lines = b.lines.get(part.lines.clone()).unwrap_or(&[]);
                        match part.kind {
                            PartKind::Item => {
                                let Some(l) = lines.first() else { continue };
                                let Some(m) = l.words.first() else { continue };
                                let text_x = l.words.get(1).map_or(m.bbox.right, |w| w.bbox.left);
                                items.push(Item::List {
                                    marker: m.text.clone(),
                                    x: m.bbox.left,
                                    size: b.size,
                                    segs: range_segs(part.lines, true),
                                    text_x,
                                });
                            }
                            PartKind::Paragraph => items.push(Item::Paragraph {
                                full_last: full_last(lines, b.size),
                                segs: range_segs(part.lines, false),
                                size: b.size,
                                quote: 0,
                            }),
                            PartKind::Text => {
                                let Some(o) = open.as_ref() else { continue };
                                // The item's text goes on in the next page or column
                                // (rich-text LaTeX and LibreOffice: `pela so-` /
                                // `breposição`), or right below at the line pitch
                                // (a wrapped line cut off by its indent: LibreOffice
                                // `tex-` / `to.`). Set off by paragraph spacing inside
                                // a region, it is a paragraph of the item.
                                let new_region = bi == 0 || p.blocks[bi - 1].region != b.region;
                                let tight = bi > 0
                                    && quotes::step(&p.blocks[bi - 1], b)
                                        .is_some_and(|s| s < quotes::MIN_STEP);
                                if (new_region || tight)
                                    && starts_lowercase(b)
                                    && let Some(
                                        Item::List { segs: s, .. } | Item::ListPara { segs: s, .. },
                                    ) = items.iter_mut().rev().find(|it| {
                                        matches!(it, Item::List { .. } | Item::ListPara { .. })
                                    })
                                    && open_ended(s)
                                {
                                    s.extend(range_segs(part.lines, false));
                                    continue;
                                }
                                items.push(Item::ListPara {
                                    segs: range_segs(part.lines, false),
                                    size: b.size,
                                    marker: o.marker.clone(),
                                    x: o.x,
                                    text_x: o.text_x,
                                });
                            }
                        }
                    }
                }
                Kind::Paragraph | Kind::Quote(_) => {
                    let quote = match kind {
                        Kind::Quote(d) => d,
                        _ => 0,
                    };
                    // First block of a column or page: maybe the continuation of the
                    // last paragraph (achado 005: paragraphs cross column and page breaks).
                    let new_region = bi == 0 || p.blocks[bi - 1].region != b.region;
                    if continue_paragraph(&items, b, new_region, quote) {
                        if let Some(Item::Paragraph {
                            segs: s, full_last, ..
                        }) = items
                            .iter_mut()
                            .rev()
                            .find(|it| is_target(it, b.size, quote))
                        {
                            s.extend(segs(false));
                            *full_last = full_last_line(b);
                        }
                        continue;
                    }
                    items.push(Item::Paragraph {
                        segs: segs(false),
                        size: b.size,
                        full_last: full_last_line(b),
                        quote,
                    });
                }
            }
        }
        push_images(&mut items, usize::MAX);
        items.append(&mut page_notes);
    }
    let items = defer_notes(items);
    Built {
        items,
        ev,
        warnings: scan_warnings(&no_layer, &ocr),
        heading_source: used,
        shown: pages
            .iter()
            .map(|p| p.number)
            .filter(|&n| selected(n))
            .collect(),
        total: pages.len(),
    }
}

/// List nesting by marker x: the marker x and the content indent of each open level.
#[derive(Default)]
pub(crate) struct Nesting(Vec<(f32, usize)>);

impl Nesting {
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// The content indent (columns) of the innermost open item.
    pub(crate) fn content(&self) -> usize {
        self.0.last().map_or(0, |(_, i)| *i)
    }

    /// Opens an item whose marker is at `x` and whose prefix is `width` columns wide;
    /// returns its indent (columns) and its depth (0 = top level).
    pub(crate) fn open(&mut self, x: f32, size: f32, width: usize) -> (usize, usize) {
        let tol = ALIGN_TOL * size;
        while self.0.last().is_some_and(|(sx, _)| x < sx - tol) {
            self.0.pop();
        }
        if self.0.last().is_some_and(|(sx, _)| (x - sx).abs() <= tol) {
            self.0.pop();
        }
        let indent = self.0.last().map_or(0, |(_, i)| *i);
        let depth = self.0.len();
        self.0.push((x, indent + width));
        (indent, depth)
    }
}

/// The Markdown prefix of a list item: `3. ` (the source's number), `- `, or `- a) `
/// (an enumerator other than a number keeps its label after a plain bullet).
pub(crate) fn list_prefix(marker: &str) -> String {
    match list_number(marker) {
        Some(n) => format!("{n}. "),
        None if group_bullet(marker) => "- ".to_string(),
        None => format!("- {} ", escape_inline(marker)),
    }
}

/// Columns a list prefix takes (it is ASCII except for an unusual enumerator).
pub(crate) fn prefix_width(prefix: &str) -> usize {
    prefix.chars().count().min(prefix.len())
}

/// The Markdown text of [`build`]'s items.
fn markdown_text(built: &Built, opts: &Options) -> String {
    let ev = &built.ev;
    let (shown, total) = (&built.shown, built.total);
    let mut out = String::new();
    let images = opts
        .images_dir
        .as_deref()
        .map(|d| format!(" images={}", comment_safe(d)))
        .unwrap_or_default();
    out.push_str(&format!(
        "<!-- pdfsift: source={} pages={}/{total}{images} -->\n",
        comment_safe(&opts.source_name),
        page_ranges(shown)
    ));
    let mut stack = Nesting::default();
    let mut prev_list = false;
    // Depth of the previous item when it is a quote paragraph.
    let mut prev_quote = 0u8;
    let mut prev_note = false;
    // The metadata comment, like a page marker, is followed directly by the next item.
    let mut prev_marker = true;
    for (idx, it) in built.items.iter().enumerate() {
        if matches!(it, Item::PageMarker(_)) && !opts.page_markers {
            continue;
        }
        if leader_only(it) {
            continue;
        }
        let is_item = matches!(it, Item::List { .. });
        let is_list = is_item || matches!(it, Item::ListPara { .. });
        let is_note = matches!(it, Item::Footnote { .. });
        let is_marker = matches!(it, Item::PageMarker(_));
        let quote = match it {
            Item::Paragraph { quote, .. } => *quote,
            _ => 0,
        };
        if !is_list && !is_marker && !is_note {
            stack.clear();
        }
        // A page marker inside a list or a quote that goes on after it: no blank line,
        // so the two parts read as one.
        let inside = is_marker
            && (prev_list || prev_quote > 0)
            && built.items[idx + 1..]
                .iter()
                .find(|n| !matches!(n, Item::PageMarker(_)))
                .is_some_and(|n| match n {
                    Item::List { .. } => prev_list,
                    Item::Paragraph { quote, .. } => prev_quote > 0 && *quote > 0,
                    _ => false,
                });
        // Separator: none after a comment, a newline between items of one list (already
        // there), a `>` line between paragraphs of one quote, a blank line otherwise.
        if prev_quote > 0 && quote > 0 && !prev_marker {
            out.push_str(&vec![">"; usize::from(prev_quote.min(quote))].join(" "));
            out.push('\n');
        } else if !(prev_marker || is_item && prev_list || is_note && prev_note || inside) {
            out.push('\n');
        }
        match it {
            Item::PageMarker(n) => out.push_str(&format!("<!-- page: {n} -->\n")),
            Item::Image(dest, alt, desc, _) => {
                out.push_str(&image_text(dest.as_deref(), alt, desc.as_deref()))
            }
            Item::NoText(n) => out.push_str(&page_note(PageNote::NoTextLayer, *n)),
            Item::Blank(n) => out.push_str(&page_note(PageNote::Blank, *n)),
            Item::Scanned(n, image) => {
                out.push_str(&page_note(PageNote::Scanned, *n));
                if let Some(path) = image {
                    out.push_str(&format!(
                        "![page {n} (scanned)]({})\n",
                        crate::assets::md_destination(path)
                    ));
                }
            }
            Item::OcrLayer(n) => out.push_str(&page_note(PageNote::OcrLayer, *n)),
            Item::Heading(l, segs, _) => {
                let mut t = rich_text(segs, ev, &opts.links, Context::Heading);
                if t.ends_with('#') {
                    t.insert(t.len() - 1, '\\');
                }
                out.push_str(&"#".repeat(usize::from(*l)));
                out.push(' ');
                out.push_str(&t);
                out.push('\n');
            }
            Item::Paragraph { segs, quote, .. } => {
                out.push_str(&"> ".repeat(usize::from(*quote)));
                out.push_str(&block_start(rich_text(
                    segs,
                    ev,
                    &opts.links,
                    Context::Body,
                )));
                out.push('\n');
            }
            Item::ListPara { segs, .. } => {
                out.push_str(&" ".repeat(stack.content()));
                out.push_str(&block_start(rich_text(
                    segs,
                    ev,
                    &opts.links,
                    Context::Body,
                )));
                out.push('\n');
            }
            // Diagram labels and map legends are not prose: one comment keeps them for
            // the reader without breaking the paragraphs around the figure.
            Item::FigureText(_, texts) => {
                let t = comment_safe(&texts.join(" | "));
                out.push_str(&format!("<!-- figure text: {t} -->\n"));
            }
            Item::Table(t) => {
                // The caption as its own paragraph right before the table (decision 0009).
                if !t.caption.is_empty() {
                    out.push_str(&block_start(rich_text(
                        &t.caption,
                        ev,
                        &opts.links,
                        Context::Body,
                    )));
                    out.push_str(
                        "

",
                    );
                }
                for cell in &t.above {
                    out.push_str(&block_start(lifted_text(t, cell, ev, &opts.links)));
                    out.push_str("\n\n");
                }
                out.push_str(&table_text(t, ev, &opts.links));
                for cell in &t.below {
                    out.push('\n');
                    out.push_str(&block_start(lifted_text(t, cell, ev, &opts.links)));
                    out.push('\n');
                }
            }
            Item::Footnote { label, segs, .. } => {
                out.push_str(&format!(
                    "[^{label}]: {}\n",
                    rich_text(segs, ev, &opts.links, Context::Body)
                ));
            }
            Item::Code(t) => {
                let fence = if t.contains("```") { "````" } else { "```" };
                out.push_str(&format!("{fence}\n{t}\n{fence}\n"));
            }
            Item::List {
                marker,
                x,
                size,
                segs,
                ..
            } => {
                let prefix = list_prefix(marker);
                let (indent, _) = stack.open(*x, *size, prefix_width(&prefix));
                out.push_str(&" ".repeat(indent));
                out.push_str(&prefix);
                out.push_str(&block_start(rich_text(
                    segs,
                    ev,
                    &opts.links,
                    Context::Body,
                )));
                out.push('\n');
            }
        }
        if !is_marker {
            prev_list = is_list;
            prev_quote = quote;
        }
        prev_note = is_note;
        prev_marker = is_marker
            || matches!(
                it,
                Item::NoText(_) | Item::Blank(_) | Item::OcrLayer(_) | Item::Scanned(_, None)
            );
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    // Calls become `[^label]` only now: escaping must not touch their brackets.
    footnotes::resolve(&out)
}

/// The comments that mark a page without ordinary text in the Markdown.
#[derive(Clone, Copy)]
pub(crate) enum PageNote {
    NoTextLayer,
    Blank,
    Scanned,
    OcrLayer,
}

pub(crate) fn page_note(note: PageNote, n: usize) -> String {
    match note {
        PageNote::NoTextLayer => format!("<!-- pdfsift: page {n} has no text layer -->\n"),
        PageNote::Blank => format!("<!-- pdfsift: page {n} has no text -->\n"),
        PageNote::Scanned => format!(
            "<!-- pdfsift: page {n} has no text layer (scanned); run OCR if its text is \
             needed -->\n"
        ),
        PageNote::OcrLayer => {
            format!("<!-- pdfsift: page {n} is a scan; its text comes from an OCR layer -->\n")
        }
    }
}

/// One warning for the pages without a text layer and one for the OCR pages, each
/// listing its pages as ranges and ending with what to do.
pub(crate) fn scan_warnings(no_layer: &[(usize, Option<String>)], ocr: &[usize]) -> Vec<String> {
    let mut out = Vec::new();
    match no_layer {
        [] => {}
        [(n, Some(path))] => out.push(format!(
            "page {n} has no text layer (scanned?): saved to {path}; run OCR if its text \
             is needed"
        )),
        [(n, None)] => out.push(format!(
            "page {n} has no text layer (scanned?); run OCR if its text is needed"
        )),
        _ => {
            let pages: Vec<usize> = no_layer.iter().map(|(n, _)| *n).collect();
            let saved: Vec<&str> = no_layer.iter().filter_map(|(_, p)| p.as_deref()).collect();
            let saved = match saved.as_slice() {
                [] => String::new(),
                [one] => format!(": saved to {one}"),
                [first, .., last] => format!(": saved to {first} … {last}"),
            };
            out.push(format!(
                "pages {} have no text layer (scanned?){saved}; run OCR if their text is \
                 needed",
                page_ranges(&pages)
            ));
        }
    }
    match ocr {
        [] => {}
        [n] => out.push(format!(
            "page {n} is a scan: its text comes from an OCR layer and may contain \
             recognition errors; check names and numbers against the PDF"
        )),
        _ => out.push(format!(
            "pages {} are scans: their text comes from an OCR layer and may contain \
             recognition errors; check names and numbers against the PDF",
            page_ranges(ocr)
        )),
    }
    out
}

/// Block indices of the labels of figures found by `figures` (achado 020) on a page.
fn figure_labels(opts: &Options, page: usize) -> BTreeSet<usize> {
    opts.figures
        .iter()
        .filter(|f| f.page == page)
        .flat_map(|f| f.blocks.iter().copied())
        .collect()
}

/// A table cut by page breaks: its parts as (page index, table index), one per page in
/// page order, and the joined table.
struct Chain {
    parts: Vec<(usize, usize)>,
    joined: table::Joined,
}

fn part_refs<'p>(
    pages: &'p [Page],
    tables: &'p [Vec<table::Table>],
    parts: &[(usize, usize)],
) -> Vec<(&'p Page, &'p table::Table)> {
    parts
        .iter()
        .map(|&(p, t)| (&pages[p], &tables[p][t]))
        .collect()
}

/// Tables that continue on the next page (achado 027). A part must be the last content
/// of its page (after it only footnotes, and no image placed after it) and the next part
/// the first content of the next page (no image before it); [`table::join`] checks the
/// columns and the repeated header. A table can run over several pages.
fn table_chains(
    pages: &[Page],
    tables: &[Vec<table::Table>],
    caps: &[Vec<Option<captions::TableCaption>>],
    notes: &Notes,
    opts: &Options,
) -> Vec<Chain> {
    let slots = |p: &Page| {
        let rects: Vec<Rect> = opts
            .images
            .iter()
            .filter(|i| i.page == p.number)
            .map(|i| i.rect)
            .collect();
        place_images(p, &rects)
    };
    // The table that ends page `pi`, and the one that opens it.
    let ends = |pi: usize| {
        let p = &pages[pi];
        let (ti, t) = tables[pi]
            .iter()
            .enumerate()
            .max_by_key(|(_, t)| t.blocks.last().copied())?;
        let last = *t.blocks.last()?;
        let after_ok = (last + 1..p.blocks.len()).all(|bi| notes.is_def(pi, bi))
            && slots(p).iter().all(|&s| s <= last);
        after_ok.then_some(ti)
    };
    let opens = |pi: usize| {
        let p = &pages[pi];
        let (ti, t) = tables[pi]
            .iter()
            .enumerate()
            .min_by_key(|(_, t)| t.blocks.first().copied())?;
        let first = *t.blocks.first()?;
        // A repeated caption (`Tabela 3 (continuação)`) may open the page (achado 031).
        let continued = caps[pi]
            .get(ti)
            .and_then(Option::as_ref)
            .filter(|c| c.continued && !c.below)
            .map_or(&[][..], |c| c.blocks.as_slice());
        let before_ok = (0..first).all(|bi| notes.is_def(pi, bi) || continued.contains(&bi))
            && slots(p).iter().all(|&s| s > first);
        before_ok.then_some(ti)
    };
    let mut out: Vec<Chain> = Vec::new();
    let mut cur: Option<Chain> = None;
    for pi in 1..pages.len() {
        let (Some(a), Some(b)) = (ends(pi - 1), opens(pi)) else {
            out.extend(cur.take());
            continue;
        };
        let mut parts = match cur.take() {
            Some(c) if c.parts.last() == Some(&(pi - 1, a)) => c.parts,
            other => {
                out.extend(other);
                vec![(pi - 1, a)]
            }
        };
        parts.push((pi, b));
        match table::join(&part_refs(pages, tables, &parts)) {
            Some(joined) => cur = Some(Chain { parts, joined }),
            None => {
                // The chain so far (if any) stays as it was.
                parts.pop();
                if parts.len() >= 2
                    && let Some(joined) = table::join(&part_refs(pages, tables, &parts))
                {
                    out.push(Chain { parts, joined });
                }
            }
        }
    }
    out.extend(cur);
    out
}

/// The item for table `ti` of page `pi`, or None when an earlier part of its chain is
/// shown (it was emitted there, whole). A table belongs to the page where it starts;
/// when that page is not selected, the first selected part is emitted with the parts
/// after it.
fn table_item<'a>(
    pages: &'a [Page],
    tables: &[Vec<table::Table>],
    caps: &[Vec<Option<captions::TableCaption>>],
    chains: &[Chain],
    at: (usize, usize),
) -> Option<TableItem<'a>> {
    // The caption of the first part shown: one caption for a joined table.
    let caption: Vec<Seg<'a>> = {
        let p = &pages[at.0];
        caps.get(at.0)
            .and_then(|c| c.get(at.1))
            .and_then(Option::as_ref)
            .map(|c| {
                c.blocks
                    .iter()
                    .filter_map(|&bi| p.blocks.get(bi))
                    .flat_map(|b| &b.lines)
                    .map(|l| Seg {
                        page: p,
                        words: &l.words,
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let single = || {
        let mut t = TableItem::single(&pages[at.0], tables[at.0][at.1].body.clone());
        t.caption = caption.clone();
        Some(t.lifted())
    };
    let Some((chain, j)) = chains
        .iter()
        .find_map(|ch| ch.parts.iter().position(|&x| x == at).map(|j| (ch, j)))
    else {
        return single();
    };
    // The table was analysed whole, but every row is emitted on its own page (NOAA KLM
    // guide p. 12-13: channels 10-20 sit on p. 13, after its `<!-- page: 13 -->`, and a
    // hit on them must cite p. 13). A page marker cannot sit inside a GFM table, so each
    // page gets its own table, the header repeated on the continuations.
    let whole = TableItem {
        pages: chain.parts.iter().map(|&(p, _)| &pages[p]).collect(),
        shifts: chain.joined.shifts.clone(),
        body: chain.joined.body.clone(),
        caption: caption.clone(),
        above: Vec::new(),
        below: Vec::new(),
        part: 0,
        layout_rows: None,
    }
    .lifted();
    let last = chain.parts.len() - 1;
    let Some(mut piece) = whole.split_part(j) else {
        // A layout block whose rows are all on the other pages (a repeated header);
        // a grid part without body rows is shown as it is.
        return if matches!(whole.body, Body::Layout { .. }) {
            None
        } else {
            single()
        };
    };
    if j > 0 {
        piece.caption.clear();
        piece.above.clear();
    }
    if j < last {
        piece.below.clear();
    }
    Some(piece)
}

/// A table on its page, or joined across page breaks (achado 027): the parts' pages in
/// order and how their rows were moved to follow each other.
#[derive(Clone, Debug)]
pub(crate) struct TableItem<'a> {
    pub(crate) pages: Vec<&'a Page>,
    pub(crate) shifts: Vec<table::Shift>,
    pub(crate) body: Body,
    /// The table's caption (achado 031), emitted right before it; empty when none.
    pub(crate) caption: Vec<Seg<'a>>,
    /// Full-width rows taken off the top of the header and the foot of the body
    /// ([`table::lift_full_width`], achado 050): each a paragraph, before the table
    /// (after the caption) and after it.
    pub(crate) above: Vec<table::Cell>,
    pub(crate) below: Vec<table::Cell>,
    /// Which of [`Self::pages`] this piece of a joined table is emitted on (0 when the
    /// table is on one page).
    pub(crate) part: usize,
    /// For a piece of a layout block cut by a page break: the rows of the whole block
    /// that this piece shows. The columns are laid out on the whole block, so the pieces
    /// line up with each other (achado 056).
    pub(crate) layout_rows: Option<std::ops::Range<usize>>,
}

impl<'a> TableItem<'a> {
    fn single(page: &'a Page, body: Body) -> Self {
        TableItem {
            pages: vec![page],
            shifts: Vec::new(),
            body,
            caption: Vec::new(),
            above: Vec::new(),
            below: Vec::new(),
            part: 0,
            layout_rows: None,
        }
    }

    /// The rows of a joined grid that come from page part `k`, as a table of their own
    /// (the header rows repeated on a continuation when the source repeated them); `None` when the part has no body row. A
    /// layout block stays whole in part 0 and gives nothing for the others.
    fn split_part(&self, k: usize) -> Option<TableItem<'a>> {
        let mut piece = self.clone();
        piece.part = k;
        if self.shifts.is_empty() {
            return Some(piece);
        }
        match &self.body {
            Body::Grid {
                align,
                rows,
                header,
            } => {
                let head = (*header).min(rows.len());
                // The continuation opens with the header only when the source repeated
                // it. Otherwise its first row is the header row of the piece (a GFM table
                // needs one), as when the page is converted alone, and `find` knows it
                // (it takes the earlier table's caption and header); copying the real
                // header or a data row would invent text (Zenodo trees p. 7).
                let repeated = k == 0 || self.shifts.get(k - 1).is_some_and(|s| s.repeats_header);
                let mut keep: Vec<Vec<table::Cell>> = if repeated {
                    rows[..head].to_vec()
                } else {
                    Vec::new()
                };
                let mut part = 0;
                let mut any = false;
                for row in &rows[head..] {
                    let word = row.iter().flatten().flatten().next();
                    if let Some(w) = word {
                        part = table::locate(&self.shifts, w).0;
                    }
                    if part == k {
                        keep.push(row.clone());
                        any = true;
                    }
                }
                any.then(|| {
                    piece.body = Body::Grid {
                        align: align.clone(),
                        rows: keep,
                        header: if repeated { *header } else { 1 },
                    };
                    piece
                })
            }
            // Rows of a layout block have no header to repeat. A row alone under
            // another page's marker would lose its columns (LaTeX hard-tables: the
            // `18,4` row of `Margem`), so the columns are laid out on the whole block
            // and the piece is a range of its lines (achado 056).
            Body::Layout { rows } => {
                let mut part = 0;
                let mut mine: Option<std::ops::Range<usize>> = None;
                for (i, row) in rows.iter().enumerate() {
                    // A row without words follows the row above it.
                    if let Some(w) = row.first() {
                        part = table::locate(&self.shifts, w).0;
                    }
                    if part == k {
                        mine = Some(mine.map_or(i..i + 1, |m| m.start..i + 1));
                    }
                }
                piece.layout_rows = mine;
                piece.layout_rows.is_some().then_some(piece)
            }
        }
    }

    /// Takes the full-width rows out of the grid into [`Self::above`] and
    /// [`Self::below`].
    fn lifted(mut self) -> Self {
        table::drop_leader_columns(&mut self.body);
        let (above, below) = table::lift_full_width(&mut self.body);
        self.above = above;
        self.below = below;
        self
    }

    /// The page the table starts on.
    pub(crate) fn page(&self) -> &'a Page {
        self.pages[self.part] // invariant: `part` indexes `pages`
    }

    /// A cell's lines, each with its page and its words back in page coordinates (the
    /// chars and links are looked up on that page).
    pub(crate) fn cell_lines(&self, cell: &table::Cell) -> Vec<(&'a Page, Vec<Word>)> {
        cell.iter()
            .map(|l| {
                let mut part = 0;
                let words = l
                    .iter()
                    .map(|w| {
                        let (k, w) = table::locate(&self.shifts, w);
                        part = k;
                        w
                    })
                    .collect();
                (*self.pages.get(part).unwrap_or(&self.page()), words)
            })
            .collect()
    }

    pub(crate) fn segs<'b>(lines: &'b [(&'b Page, Vec<Word>)]) -> Vec<Seg<'b>> {
        lines
            .iter()
            .map(|(page, words)| Seg {
                page,
                words: words.as_slice(),
            })
            .collect()
    }
}

/// A full-width row taken out of a table ([`TableItem::above`], [`TableItem::below`])
/// as paragraph text.
fn lifted_text(t: &TableItem, cell: &table::Cell, ev: &DocEvidence, links: &[Link]) -> String {
    let lines = t.cell_lines(cell);
    rich_text(&TableItem::segs(&lines), ev, links, Context::Body)
}

/// A table as Markdown: a GFM pipe table for a grid (header = first row, cell lines
/// joined and de-hyphenated like a paragraph, `|` escaped, empty cells empty), or a
/// fenced block with the words at their x position for an uncertain grid.
fn table_text(t: &TableItem, ev: &DocEvidence, links: &[Link]) -> String {
    match &t.body {
        Body::Grid {
            align,
            rows,
            header,
        } => {
            let rich: Vec<Vec<Vec<RichChar>>> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| {
                            let lines = t.cell_lines(cell);
                            join_rich(&TableItem::segs(&lines), ev, links)
                        })
                        .collect()
                })
                .collect();
            // Whole-row emphasis (a bold header) is the row's style (achado 022). A header
            // level of numbers alone (`2023` under `1º semestre`) has no letters to tell:
            // it takes the style of the whole header, which is one emitted row (achado
            // 029).
            let levels = (*header).clamp(1, rich.len().max(1));
            let head_cells: Vec<Vec<RichChar>> =
                rich.iter().take(levels).flatten().cloned().collect();
            let head_style = inline::row_style(&head_cells);
            let has_letters =
                |cells: &[Vec<RichChar>]| cells.iter().flatten().any(|(c, _)| c.is_alphabetic());
            let rendered: Vec<Vec<String>> = rich
                .iter()
                .enumerate()
                .map(|(ri, cells)| {
                    let (bold, italic) = if ri < levels && !has_letters(cells) {
                        head_style
                    } else {
                        inline::row_style(cells)
                    };
                    cells
                        .iter()
                        .map(|cell| {
                            let ctx = Context::Cell { bold, italic };
                            inline::render(cell, ctx).replace('|', "\\|")
                        })
                        .collect()
                })
                .collect();
            let (head, body) = header_and_body(&rendered, *header, align.len());
            let line = |out: &mut String, cells: &[String]| {
                out.push('|');
                for c in cells {
                    out.push(' ');
                    out.push_str(c);
                    out.push_str(if c.is_empty() { "|" } else { " |" });
                }
                out.push('\n');
            };
            let mut out = String::new();
            line(&mut out, &head);
            out.push('|');
            for a in align {
                out.push_str(match a {
                    Align::Left => "---|",
                    Align::Right => "---:|",
                    Align::Center => ":---:|",
                });
            }
            out.push('\n');
            for row in body {
                line(&mut out, row);
            }
            out
        }
        Body::Layout { rows } => {
            let t = layout_piece_text(rows, t.layout_rows.as_ref());
            let fence = if t.contains("```") { "````" } else { "```" };
            format!("{fence}\n{t}\n{fence}\n")
        }
    }
}

/// A grid's rendered rows split into the header row and the body: the first `head`
/// rows (at least one) are header levels, joined per column by [`table::header_text`]
/// (ADR 0006: `1º semestre / 2023`).
pub(crate) fn header_and_body(
    rows: &[Vec<String>],
    head: usize,
    ncols: usize,
) -> (Vec<String>, &[Vec<String>]) {
    let head = head.clamp(1, rows.len().max(1)).min(rows.len());
    let (levels, body) = rows.split_at(head);
    let header = (0..ncols)
        .map(|c| {
            let col: Vec<&str> = levels
                .iter()
                .map(|r| r.get(c).map_or("", String::as_str))
                .collect();
            table::header_text(&col)
        })
        .collect();
    (header, body)
}

/// Which words of one line are a dot leader (`INTRODUCTION . . . . . . 1`, `Atlanta,
/// GA . . . . . 88,378`): a run of [`DOT_LEADER`] words made only of dots or more, or
/// one such word of that many dots. They lead the eye to the next column and cost a
/// token per dot (Census P60-279 carried 18,574 characters of them), so the text drops
/// them; the layout stages keep them, as evidence of a row. `...` and a stray `.` stay.
pub(crate) fn leader_words(words: &[Word]) -> Vec<bool> {
    let dots =
        |w: &Word| !w.text.is_empty() && w.text.chars().all(|c| matches!(c, '.' | '·' | '…' | '‥'));
    let mut out = vec![false; words.len()];
    let mut i = 0;
    while i < words.len() {
        if !dots(&words[i]) {
            i += 1;
            continue;
        }
        let j = (i..words.len())
            .find(|&k| !dots(&words[k]))
            .unwrap_or(words.len());
        if j - i >= DOT_LEADER
            || words[i..j]
                .iter()
                .any(|w| w.text.chars().count() >= DOT_LEADER)
        {
            out[i..j].iter_mut().for_each(|x| *x = true);
        }
        i = j;
    }
    out
}

/// A paragraph made only of a dot leader (the leader of a row whose label and value
/// became blocks of their own, 1040-ES p. 2): nothing is left to print.
pub(crate) fn leader_only(it: &Item) -> bool {
    matches!(it, Item::Paragraph { segs, .. }
        if !segs.is_empty() && segs.iter().all(|s| !s.words.is_empty() && leader_words(s.words).iter().all(|l| *l)))
}

/// A word's text without a leader glued to its end (`Satellites.........`, NOAA-N
/// booklet contents): [`DOT_LEADER`] dots or more after something else.
pub(crate) fn unleadered(text: &str) -> &str {
    let t = text.trim_end_matches(['.', '·', '…', '‥']);
    let dots = text[t.len()..].chars().count();
    if t.is_empty() || dots < DOT_LEADER {
        text
    } else {
        t
    }
}

/// Shortest dot leader dropped from the text: words, or dots in one word.
pub(crate) const DOT_LEADER: usize = 4;

/// Rows of words as pre-formatted text, like `pdftotext -layout`: a run of words closer
/// than a cell gap (`LINE_SPLIT_GAP`) keeps single spaces, and each run starts at the
/// column of its x position (median character advance), at least two spaces after the
/// previous run so columns stay apart.
pub(crate) fn layout_text(rows: &[Vec<Word>]) -> String {
    let words = || rows.iter().flatten().filter(|w| w.len > 0);
    let mut adv: Vec<f32> = words()
        .map(|w| w.bbox.width() / w.len as f32)
        .filter(|a| *a > 0.0)
        .collect();
    adv.sort_by(f32::total_cmp);
    let (Some(&cw), Some(left)) = (
        adv.get(adv.len() / 2),
        words().map(|w| w.bbox.left).reduce(f32::min),
    ) else {
        return String::new();
    };
    let mut lines = Vec::new();
    for row in rows {
        let mut s = String::new();
        let mut col = 0usize;
        let mut prev: Option<&Word> = None;
        let leader = leader_words(row);
        for (w, _) in row.iter().zip(&leader).filter(|(_, l)| !**l) {
            let at = (((w.bbox.left - left) / cw).round().max(0.0) as usize).min(col + 200);
            match prev {
                None => {}
                Some(p) if w.bbox.left - p.bbox.right <= LINE_SPLIT_GAP * w.size.max(p.size) => {
                    if !w.glued {
                        s.push(' ');
                        col += 1;
                    }
                }
                Some(_) => {
                    let to = at.max(col + 2);
                    s.push_str(&" ".repeat(to - col));
                    col = to;
                }
            }
            if prev.is_none() {
                s.push_str(&" ".repeat(at));
                col = at;
            }
            let t = unleadered(&w.text);
            s.push_str(t);
            col += t.chars().count();
            prev = Some(w);
        }
        lines.push(s.trim_end().to_string());
    }
    lines.join("\n")
}

/// [`layout_text`] of a layout block, or of the lines in `range` (a piece of a block cut
/// by a page break) with the columns of the whole block.
pub(crate) fn layout_piece_text(
    rows: &[Vec<Word>],
    range: Option<&std::ops::Range<usize>>,
) -> String {
    let whole = layout_text(rows);
    let Some(r) = range else {
        return whole;
    };
    // `layout_text` gives one line per row.
    whole
        .split('\n')
        .skip(r.start)
        .take(r.len())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A bullet glyph (as opposed to an enumerator like `a)`).
pub(crate) fn group_bullet(marker: &str) -> bool {
    !marker.ends_with(['.', ')'])
}

/// The paragraph a continuation block may join: the last paragraph, with only page
/// markers and smaller paragraphs (footnotes at the bottom of the page) after it.
fn is_target(it: &Item, size: f32, quote: u8) -> bool {
    matches!(it, Item::Paragraph { size: s, quote: q, .. }
        if *q == quote && (s - size).abs() <= SIZE_TOL * s.max(size))
}

/// Whether block `b` continues the last paragraph, which must not end a sentence:
/// - `b` starts in lowercase (a colon does not end the sentence then: LibreOffice
///   two-columns p. 3 → 4, `…de parágrafo:` / `um extrator…`). Inside one region too:
///   Typst's run-in `Resumo` label cuts the abstract's first line into its own block;
/// - or `b` opens a column or page and the paragraph's last line is full (a paragraph's
///   last line is short; Chrome two-columns p. 2 → 3 continues with `Markdown final…`).
fn continue_paragraph(items: &[Item], b: &Block, new_region: bool, quote: u8) -> bool {
    for it in items.iter().rev() {
        match it {
            // An image between a paragraph and its continuation (top of the next column)
            // stays after the joined paragraph; so do the labels of a figure without a
            // picture (achado 020), which follow its placeholder.
            Item::PageMarker(_)
            | Item::Image(..)
            | Item::FigureText((_, u32::MAX), _)
            | Item::Footnote { .. } => {}
            // A captioned table is a float too (ICASSP 2509.23299 p. 4: two tables at the
            // top of the page, then `vantage…` continues the paragraph cut at `ad-` on
            // p. 3); only a lowercase start is trusted across it (achado 031).
            Item::Table(t) if !t.caption.is_empty() && starts_lowercase(b) => {}
            Item::Paragraph {
                segs,
                size,
                full_last,
                ..
            } => {
                if is_target(it, b.size, quote) {
                    return open_ended(segs)
                        && (starts_lowercase(b)
                            || new_region && *full_last && !ends_with_colon(segs));
                }
                // Footnotes are skipped only at a column or page break.
                if !new_region || *size >= FOOTNOTE_RATIO * b.size {
                    return false;
                }
            }
            _ => return false,
        }
    }
    false
}

/// Items a list or a quote may continue across: page markers, and the notes at the bottom
/// of a page (paragraphs smaller than [`FOOTNOTE_RATIO`] × the list's size).
fn crossable(it: &Item, size: f32) -> bool {
    match it {
        Item::PageMarker(_) | Item::Footnote { .. } => true,
        Item::Paragraph { size: s, quote, .. } => *quote == 0 && *s < FOOTNOTE_RATIO * size,
        _ => false,
    }
}

/// The list item a paragraph may still belong to: the last list item or list paragraph,
/// with only page markers and page-bottom notes after it. The item and its size.
fn open_item(items: &[Item]) -> Option<(lists::Open, f32)> {
    let mut seen: Vec<&Item> = Vec::new();
    for it in items.iter().rev() {
        let found = match it {
            Item::List {
                marker,
                x,
                text_x,
                size,
                ..
            }
            | Item::ListPara {
                marker,
                x,
                text_x,
                size,
                ..
            } => Some((
                lists::Open {
                    marker: marker.clone(),
                    x: *x,
                    text_x: *text_x,
                },
                *size,
            )),
            _ => None,
        };
        if let Some(f) = found {
            return seen.iter().all(|s| crossable(s, f.1)).then_some(f);
        }
        if !matches!(
            it,
            Item::PageMarker(_) | Item::Paragraph { .. } | Item::Footnote { .. }
        ) {
            return None;
        }
        seen.push(it);
    }
    None
}

/// Blocks that hold more text of the list item above them (achado 025): their first
/// lines sit at the item's text x (rich-text: `E um segundo parágrafo, recuado como o
/// item`, 4 producers), which is right of the marker. Page-bottom notes between them are
/// skipped; anything else closes the item. `open`: the item open at the page's start.
fn list_paragraphs(
    p: &Page,
    body: &dyn Fn(usize) -> bool,
    open: Option<(lists::Open, f32)>,
) -> Vec<bool> {
    let mut out = vec![false; p.blocks.len()];
    let mut state = open;
    for (bi, b) in p.blocks.iter().enumerate() {
        if !body(bi) {
            state = None;
            continue;
        }
        if starts_with_list_marker(b) {
            let parts = lists::split(b, None);
            state = lists::open_after(b, &parts, None).map(|o| (o, b.size));
            continue;
        }
        let Some((o, size)) = state.take() else {
            continue;
        };
        let tol = ALIGN_TOL * size;
        let same_size = (b.size - size).abs() <= SIZE_TOL * size.max(b.size);
        let parts = lists::split(b, Some(&o));
        // The lines of the item's text, before any new item or paragraph.
        let text = parts
            .first()
            .filter(|pt| pt.kind == PartKind::Text)
            .and_then(|pt| b.lines.get(pt.lines.clone()))
            .unwrap_or(&[]);
        let at_text =
            !text.is_empty() && text.iter().all(|l| (l.bbox.left - o.text_x).abs() <= tol);
        if same_size && at_text && o.text_x - o.x > tol {
            out[bi] = true;
            state = lists::open_after(b, &parts, Some(&o)).map(|n| (n, size));
        } else if b.size < FOOTNOTE_RATIO * size {
            state = Some((o, size));
        }
    }
    out
}

/// Which structure an item continues across a page break: lists (items and their
/// paragraphs) and quotes, with the item's size.
fn run_of(it: &Item) -> Option<(bool, f32)> {
    match it {
        Item::List { size, .. } | Item::ListPara { size, .. } => Some((true, *size)),
        Item::Paragraph { size, quote, .. } if *quote > 0 => Some((false, *size)),
        _ => None,
    }
}

/// A list or quote that goes on after a page break keeps page-bottom text that is not a
/// recognised note out of the way: small paragraphs between the two parts move after the
/// continued part, so the list reads as one (achado 011 known failure, achado 025).
/// Footnote definitions stay at the end of their page (decision 0005); the list's nesting
/// survives them at emission.
fn defer_notes(mut items: Vec<Item<'_>>) -> Vec<Item<'_>> {
    let mut i = 0;
    while i < items.len() {
        let Some((kind, size)) = run_of(&items[i]) else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < items.len() && crossable(&items[j], size) {
            j += 1;
        }
        let between = &items[i + 1..j];
        let continues = run_of(items.get(j).unwrap_or(&Item::Code(String::new())))
            .is_some_and(|(k, s)| k == kind && (s - size).abs() <= SIZE_TOL * s.max(size));
        let has_break = between.iter().any(|it| matches!(it, Item::PageMarker(_)));
        let has_note = between
            .iter()
            .any(|it| matches!(it, Item::Paragraph { .. }));
        if !(continues && has_break && has_note) {
            i += 1;
            continue;
        }
        // End of the continued part: its last item of the same kind.
        let mut end = j;
        let mut k = j;
        while k < items.len() {
            match run_of(&items[k]) {
                Some((kk, _)) if kk == kind => end = k + 1,
                _ if matches!(items[k], Item::PageMarker(_)) => {}
                _ => break,
            }
            k += 1;
        }
        let tail: Vec<Item> = items.drain(i + 1..end).collect();
        let mut notes = Vec::new();
        let mut rest = Vec::new();
        for (n, it) in tail.into_iter().enumerate() {
            if n < j - i - 1 && matches!(it, Item::Paragraph { .. }) {
                notes.push(it);
            } else {
                rest.push(it);
            }
        }
        let moved = rest.len();
        let at = i + 1;
        items.splice(at..at, rest.into_iter().chain(notes));
        // Go on from the last item of the continued part (it may go on again).
        i = at + moved - 1;
    }
    items
}

/// `![alt](dest)`, or `![alt](dest "description")` when the `/Alt` describes more than
/// the caption that became the alt (achado 018). Without a destination (`--no-images`)
/// only the text, as `\[image: alt\]` (`\[image: alt — description\]`), or nothing at
/// all when there is none.
fn image_text(dest: Option<&str>, alt: &str, desc: Option<&str>) -> String {
    let collapse = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let alt = escape_alt(&collapse(alt));
    let desc = desc.map(collapse).filter(|d| !d.is_empty());
    match (dest, desc) {
        (Some(d), None) => format!("![{alt}]({})\n", crate::assets::md_destination(d)),
        (Some(d), Some(t)) => {
            let t = t.replace('\\', "\\\\").replace('"', "\\\"");
            format!("![{alt}]({} \"{t}\")\n", crate::assets::md_destination(d))
        }
        (None, _) if alt.is_empty() => String::new(),
        (None, None) => format!("\\[image: {alt}\\]\n"),
        (None, Some(t)) => format!("\\[image: {alt} — {}\\]\n", escape_alt(&t)),
    }
}

/// Where each image goes in the page's reading order: the index of the block it comes
/// before (`blocks.len()` = end of the page). Pure; `rects` top-origin. Rules, by the
/// image centre (achado 016):
/// 1. a region that overlaps the image horizontally and contains the centre's y: before
///    the first block of that region whose centre is below the image's centre;
/// 2. otherwise, of the horizontally overlapping regions, the nearest one above (after
///    the last block of the overlapping regions of its band) or below (before its first
///    block);
/// 3. otherwise by y alone: before the first block, in reading order, whose top is
///    below the centre.
pub fn place_images(page: &Page, rects: &[Rect]) -> Vec<usize> {
    let n = page.blocks.len();
    let first_of = |r: usize| page.blocks.iter().position(|b| b.region == r);
    let last_of = |r: usize| page.blocks.iter().rposition(|b| b.region == r);
    rects
        .iter()
        .map(|img| {
            let cy = (img.top + img.bottom) / 2.0;
            let overlapping = || {
                page.regions
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| r.rect.h_overlap(img) > 0.0)
            };
            if let Some((ri, _)) =
                overlapping().find(|(_, r)| r.rect.top <= cy && cy <= r.rect.bottom)
            {
                if let Some(bi) = page
                    .blocks
                    .iter()
                    .position(|b| b.region == ri && (b.bbox.top + b.bbox.bottom) / 2.0 > cy)
                {
                    return bi;
                }
                if let Some(bi) = last_of(ri) {
                    return bi + 1;
                }
            }
            // Above: after the whole band of the nearest region (an image wider than one
            // column comes after every column it spans).
            let above = overlapping()
                .filter(|(_, r)| r.rect.bottom < cy)
                .filter_map(|(ri, r)| Some((cy - r.rect.bottom, r.band, last_of(ri)?)))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(d, band, last)| {
                    let end = overlapping()
                        .filter(|(_, r)| r.band == band && r.rect.bottom < cy)
                        .filter_map(|(ri, _)| last_of(ri))
                        .fold(last, usize::max);
                    (d, end + 1)
                });
            let below = overlapping()
                .filter(|(_, r)| r.rect.top > cy)
                .filter_map(|(ri, r)| Some((r.rect.top - cy, first_of(ri)?)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            match (above, below) {
                (Some(a), Some(b)) => {
                    if a.0 <= b.0 {
                        a.1
                    } else {
                        b.1
                    }
                }
                (Some(a), None) => a.1,
                (None, Some(b)) => b.1,
                (None, None) => page
                    .blocks
                    .iter()
                    .position(|b| b.bbox.top > cy)
                    .unwrap_or(n),
            }
        })
        .collect()
}

/// `1-3,5` from sorted page numbers.
pub fn page_ranges(ns: &[usize]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < ns.len() {
        let mut j = i;
        while j + 1 < ns.len() && ns[j + 1] == ns[j] + 1 {
            j += 1;
        }
        parts.push(if i == j {
            ns[i].to_string()
        } else {
            format!("{}-{}", ns[i], ns[j])
        });
        i = j + 1;
    }
    if parts.is_empty() {
        "none".into()
    } else {
        parts.join(",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::group::{PagePrimitives, layout_document};
    use crate::layout::{Char, Rect, Style};

    const R: Style = Style {
        bold: false,
        italic: false,
        mono: false,
    };
    const BOLD: Style = Style {
        bold: true,
        italic: false,
        mono: false,
    };

    /// One line of text: every glyph advances 0.5 em, a space is a generated zero-width
    /// char plus a 0.25 em gap. A trailing `-` after a letter is PDFium's line-end hyphen.
    fn line(text: &str, x: f32, base: f32, size: f32, style: Style) -> Vec<Char> {
        let font = if style.bold { "Serif-Bold" } else { "Serif" };
        let n = text.chars().count();
        let mut out = Vec::new();
        let mut x = x;
        for (i, ch) in text.chars().enumerate() {
            let space = ch == ' ';
            let w = if space { 0.0 } else { 0.5 * size };
            let hyphen = ch == '-' && i + 1 == n && i > 0;
            out.push(Char {
                ch,
                bbox: if space {
                    Rect::new(x, base, x, base)
                } else {
                    Rect::new(x, base - 0.9 * size, x + w, base + 0.25 * size)
                },
                ink: None,
                baseline: base,
                size,
                font: font.into(),
                style,
                generated: space,
                kind: if hyphen {
                    CharKind::LineEndHyphen
                } else {
                    CharKind::Text
                },
                source: Default::default(),
                direction: Default::default(),
            });
            x += if space { 0.25 * size } else { w };
        }
        out
    }

    type L<'a> = (&'a str, f32, Style, f32);

    /// Pages from `(text, size, style, gap before in pt)` lines at x = 50.
    fn doc(pages: &[&[L]]) -> Vec<Page> {
        let prims = pages
            .iter()
            .map(|lines| {
                let mut chars = Vec::new();
                let mut base = 50.0;
                for (t, size, style, gap) in lines.iter() {
                    base += gap;
                    chars.extend(line(t, 50.0, base, *size, *style));
                }
                PagePrimitives {
                    width: 600.0,
                    height: 800.0,
                    chars,
                    path_marks: Vec::new(),
                    rules: Vec::new(),
                    tag_cells: Vec::new(),
                    frame: None,
                }
            })
            .collect();
        layout_document(prims)
    }

    fn opts(pages: Option<BTreeSet<usize>>, page_markers: bool) -> Options {
        Options {
            source_name: "x.pdf".into(),
            pages,
            page_markers,
            heading_source: HeadingSource::Auto,
            ..Options::default()
        }
    }

    fn md(pages: &[Page], outline: &[OutlineEntry]) -> String {
        render(pages, outline, &opts(None, true)).markdown
    }

    /// A page with only geometry: regions and blocks (no text), for image placement.
    fn geo_page(regions: &[(Rect, usize, usize)], blocks: &[(Rect, usize)]) -> Page {
        Page {
            number: 1,
            width: 600.0,
            height: 800.0,
            regions: regions
                .iter()
                .map(|&(rect, band, column)| crate::layout::Region {
                    rect,
                    band,
                    column,
                    columns: 1,
                })
                .collect(),
            blocks: blocks
                .iter()
                .map(|&(bbox, region)| Block {
                    lines: Vec::new(),
                    bbox,
                    size: 10.0,
                    style: R,
                    region,
                })
                .collect(),
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: crate::layout::frame::Frame::upright(600.0, 800.0),
        }
    }

    #[test]
    fn images_are_placed_by_region_then_by_position() {
        // Band 0: title. Band 1: two columns, the left one longer. Band 2: full width.
        let page = geo_page(
            &[
                (Rect::new(50.0, 50.0, 550.0, 80.0), 0, 0),
                (Rect::new(50.0, 100.0, 290.0, 600.0), 1, 0),
                (Rect::new(310.0, 100.0, 550.0, 400.0), 1, 1),
                (Rect::new(50.0, 650.0, 550.0, 750.0), 2, 0),
            ],
            &[
                (Rect::new(50.0, 50.0, 550.0, 80.0), 0),
                (Rect::new(50.0, 100.0, 290.0, 300.0), 1),
                (Rect::new(50.0, 310.0, 290.0, 600.0), 1),
                (Rect::new(310.0, 100.0, 550.0, 200.0), 2),
                (Rect::new(310.0, 300.0, 550.0, 400.0), 2),
                (Rect::new(50.0, 650.0, 550.0, 750.0), 3),
            ],
        );
        let slots = place_images(
            &page,
            &[
                // Inside the right column, between its two blocks.
                Rect::new(320.0, 210.0, 540.0, 290.0),
                // Right column, below its text (the left column goes on).
                Rect::new(320.0, 420.0, 540.0, 580.0),
                // Full width between the columns and the last band.
                Rect::new(60.0, 605.0, 540.0, 645.0),
                // Above everything, and below everything.
                Rect::new(60.0, 5.0, 540.0, 45.0),
                Rect::new(60.0, 760.0, 540.0, 790.0),
            ],
        );
        assert_eq!(slots, vec![4, 5, 5, 0, 6]);
        // No text at all: the end of the page.
        assert_eq!(
            place_images(&geo_page(&[], &[]), &[Rect::new(0.0, 0.0, 9.0, 9.0)]),
            vec![0]
        );
    }

    #[test]
    fn images_are_emitted_in_place_and_keep_paragraphs_whole() {
        let pages = doc(&[&[
            ("Primeiro parágrafo que termina aqui.", 10.0, R, 0.0),
            ("Segundo parágrafo.", 10.0, R, 100.0),
        ]]);
        let mut o = opts(None, false);
        o.images = vec![Image {
            page: 1,
            rect: Rect::new(50.0, 70.0, 200.0, 130.0),
            dest: Some("a b/p001-01.png".into()),
            alt: "Um  *gráfico*".into(),
        }];
        o.images_dir = Some("a b/".into());
        let out = render(&pages, &[], &o).markdown;
        assert!(out.starts_with("<!-- pdfsift: source=x.pdf pages=1/1 images=a b/ -->\n"));
        assert_eq!(
            body(&out),
            vec![
                "Primeiro parágrafo que termina aqui.",
                r"![Um \*gráfico\*](<a b/p001-01.png>)",
                "Segundo parágrafo.",
            ]
        );
        // --no-images: the alt text only, or nothing.
        o.images[0].dest = None;
        assert!(
            render(&pages, &[], &o)
                .markdown
                .contains("\n\\[image: Um \\*gráfico\\*\\]\n")
        );
        o.images[0].alt.clear();
        assert_eq!(body(&render(&pages, &[], &o).markdown).len(), 2);
    }

    #[test]
    fn image_text_with_caption_and_description() {
        assert_eq!(
            image_text(Some("p.png"), "Figura 1: a ]b [c] [d", Some("Um \"x\"\n y")),
            "![Figura 1: a \\]b [c] \\[d](p.png \"Um \\\"x\\\" y\")\n"
        );
        assert_eq!(
            image_text(None, "Figura 1: a", Some("desc")),
            "\\[image: Figura 1: a — desc\\]\n"
        );
        assert_eq!(image_text(None, "", None), "");
    }

    /// The blocks of the output, without the metadata comment and page markers.
    fn body(s: &str) -> Vec<String> {
        s.split("\n\n")
            .filter_map(|b| {
                let lines: Vec<&str> = b.lines().filter(|l| !l.starts_with("<!--")).collect();
                (!lines.is_empty()).then(|| lines.join("\n"))
            })
            .collect()
    }

    #[test]
    fn paragraph_lines_are_joined_and_dehyphenated() {
        let pages = doc(&[&[
            (
                "Uma palavra longa que se quebra no fim da li-",
                10.0,
                R,
                0.0,
            ),
            (
                "nha mas segunda-feira continua com o hífen e",
                10.0,
                R,
                12.0,
            ),
            ("depois vem outra segunda-", 10.0, R, 12.0),
            ("feira no texto.", 10.0, R, 12.0),
        ]]);
        assert_eq!(
            body(&md(&pages, &[])),
            [
                "Uma palavra longa que se quebra no fim da linha mas segunda-feira continua com o \
              hífen e depois vem outra segunda-feira no texto."
            ]
        );
    }

    #[test]
    fn outline_headings_and_title() {
        let pages = doc(&[&[
            ("Um Título", 20.0, BOLD, 0.0),
            ("Introdução", 14.0, BOLD, 40.0),
            ("Texto do corpo, uma frase.", 10.0, R, 25.0),
            ("Detalhe", 12.0, BOLD, 25.0),
            ("Mais texto.", 10.0, R, 25.0),
        ]]);
        let outline = [
            OutlineEntry {
                title: "Introdução".into(),
                level: 1,
                page: 1,
            },
            OutlineEntry {
                title: " Detalhe".into(),
                level: 2,
                page: 1,
            },
        ];
        assert_eq!(
            body(&md(&pages, &outline)),
            [
                "# Um Título",
                "# Introdução",
                "Texto do corpo, uma frase.",
                "## Detalhe",
                "Mais texto."
            ]
        );
    }

    #[test]
    fn typography_ranks_sizes_and_skips_front_matter() {
        let pages = doc(&[&[
            ("Um Título", 20.0, BOLD, 0.0),
            ("Autor Fulano", 12.0, R, 30.0),
            ("Primeira", 14.0, BOLD, 30.0),
            ("Texto do corpo, uma frase.", 10.0, R, 25.0),
            ("Subseção", 10.0, BOLD, 25.0),
            ("Texto do corpo, outra frase.", 10.0, R, 25.0),
            ("Segunda", 14.0, BOLD, 25.0),
            ("Texto final do corpo.", 10.0, R, 25.0),
            ("Outra subseção", 10.0, BOLD, 25.0),
            ("Mais texto do corpo.", 10.0, R, 25.0),
        ]]);
        assert_eq!(
            body(&md(&pages, &[])),
            [
                "# Um Título",
                "Autor Fulano",
                "# Primeira",
                "Texto do corpo, uma frase.",
                "## Subseção",
                "Texto do corpo, outra frase.",
                "# Segunda",
                "Texto final do corpo.",
                "## Outra subseção",
                "Mais texto do corpo."
            ]
        );
    }

    #[test]
    fn a_bold_sentence_is_not_a_heading() {
        let pages = doc(&[&[
            ("Texto do corpo, uma frase.", 10.0, R, 0.0),
            ("Atenção: isto é importante.", 10.0, BOLD, 25.0),
            ("Mais texto.", 10.0, R, 25.0),
        ]]);
        assert!(!md(&pages, &[]).contains('#'));
    }

    #[test]
    fn lists_with_markers_and_numbers() {
        let pages = doc(&[&[
            ("Uma lista:", 10.0, R, 0.0),
            ("• primeiro item", 10.0, R, 25.0),
            ("• segundo item", 10.0, R, 12.0),
            ("1. passo um", 10.0, R, 25.0),
            ("2. passo dois", 10.0, R, 12.0),
        ]]);
        assert_eq!(
            body(&md(&pages, &[])),
            [
                "Uma lista:",
                "- primeiro item\n- segundo item\n1. passo um\n2. passo dois"
            ]
        );
    }

    #[test]
    fn continuation_across_a_page_break() {
        let pages = doc(&[
            &[("Um parágrafo que não termina na página", 10.0, R, 0.0)],
            &[
                ("e continua aqui.", 10.0, R, 0.0),
                ("Outro.", 10.0, R, 25.0),
            ],
        ]);
        assert_eq!(
            md(&pages, &[]),
            "<!-- pdfsift: source=x.pdf pages=1-2/2 -->\n<!-- page: 1 -->\n\
             Um parágrafo que não termina na página e continua aqui.\n\n\
             <!-- page: 2 -->\nOutro.\n"
        );
        // A sentence end stops the merge.
        let pages = doc(&[
            &[("Um parágrafo que termina.", 10.0, R, 0.0)],
            &[("e outro.", 10.0, R, 0.0)],
        ]);
        assert_eq!(body(&md(&pages, &[])).len(), 2);
    }

    #[test]
    fn escaping() {
        assert_eq!(
            escape_inline("a*b* [c](d) [14] <d> a < b `e` x_y _z_"),
            "a\\*b\\* [c\\](d) [14] \\<d> a < b \\`e\\` x_y \\_z\\_"
        );
        assert_eq!(escape_block_start("# não é título"), "\\# não é título");
        assert_eq!(escape_block_start("- não é lista"), "\\- não é lista");
        assert_eq!(escape_block_start("1. não é lista"), "1\\. não é lista");
        assert_eq!(escape_block_start("1990 foi um ano"), "1990 foi um ano");
        assert_eq!(comment_safe("a--b---c"), "a- -b- - -c");
    }

    #[test]
    fn scan_warnings_are_consolidated() {
        let img = |n: usize| Some(format!("a/p{n:03}-page.png"));
        assert_eq!(
            scan_warnings(&[(3, img(3))], &[]),
            [
                "page 3 has no text layer (scanned?): saved to a/p003-page.png; run OCR if \
              its text is needed"
            ]
        );
        assert_eq!(
            scan_warnings(
                &[(3, img(3)), (4, img(4)), (5, img(5)), (9, img(9))],
                &[7, 8]
            ),
            [
                "pages 3-5,9 have no text layer (scanned?): saved to a/p003-page.png … \
                 a/p009-page.png; run OCR if their text is needed",
                "pages 7-8 are scans: their text comes from an OCR layer and may contain \
                 recognition errors; check names and numbers against the PDF"
            ]
        );
        assert_eq!(
            scan_warnings(&[(1, None), (2, None)], &[]),
            ["pages 1-2 have no text layer (scanned?); run OCR if their text is needed"]
        );
        assert!(scan_warnings(&[], &[]).is_empty());
    }

    #[test]
    fn page_ranges_and_selection() {
        assert_eq!(page_ranges(&[1, 2, 3, 5, 7, 8]), "1-3,5,7-8");
        assert_eq!(page_ranges(&[]), "none");
        let pages = doc(&[&[("Um.", 10.0, R, 0.0)], &[("Dois.", 10.0, R, 0.0)]]);
        assert_eq!(
            render(&pages, &[], &opts(Some([2].into_iter().collect()), false)).markdown,
            "<!-- pdfsift: source=x.pdf pages=2/2 -->\nDois.\n"
        );
    }

    #[test]
    fn empty_page_is_reported_and_output_is_deterministic() {
        let pages = doc(&[&[], &[("Texto.", 10.0, R, 0.0)]]);
        let o = opts(None, true);
        let a = render(&pages, &[], &o);
        assert_eq!(a, render(&pages, &[], &o));
        assert!(
            a.markdown
                .contains("<!-- pdfsift: page 1 has no text layer -->")
        );
        assert_eq!(a.warnings.len(), 1);
        assert!(a.markdown.ends_with("Texto.\n"));
        let none = render(&[], &[], &o);
        assert_eq!(
            none.markdown,
            "<!-- pdfsift: source=x.pdf pages=none/0 -->\n"
        );
    }

    fn word(t: &str, x: f32, base: f32) -> Word {
        Word {
            text: t.into(),
            bbox: crate::layout::Rect::new(
                x,
                base - 9.0,
                x + 5.0 * t.chars().count() as f32,
                base + 2.5,
            ),
            baseline: base,
            size: 10.0,
            font: "Serif".into(),
            style: R,
            glued: false,
            len: t.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// NOAA KLM guide p. 12-13: a table joined across a page break is emitted one piece
    /// per page, so every row follows its own page marker; the continuation repeats the
    /// header when the source did (a page marker cannot sit inside a GFM table).
    #[test]
    fn a_joined_table_is_split_back_into_one_piece_per_page() {
        let pages = doc(&[&[("a", 10.0, R, 0.0)], &[("b", 10.0, R, 0.0)]]);
        let ev = DocEvidence::from_pages(&[], true);
        // Part 1 was moved 500 pt down to follow part 0 (`Shift`).
        let cell = |t: &str, y: f32| vec![vec![word(t, 0.0, y)]];
        let row = |a: &str, b: &str, y: f32| vec![cell(a, y), cell(b, y)];
        let whole = TableItem {
            pages: pages.iter().collect(),
            shifts: vec![table::Shift {
                from: 400.0,
                offset: 500.0,
                repeats_header: true,
            }],
            body: Body::Grid {
                align: vec![Align::Left, Align::Right],
                header: 1,
                rows: vec![
                    row("Ch", "Wave", 100.0),
                    row("1", "669", 112.0),
                    row("10", "802", 600.0),
                    row("11", "1365", 612.0),
                ],
            },
            caption: Vec::new(),
            above: Vec::new(),
            below: Vec::new(),
            part: 0,
            layout_rows: None,
        };
        let first = whole.split_part(0).expect("part 0");
        let second = whole.split_part(1).expect("part 1");
        assert_eq!(
            table_text(&first, &ev, &[]),
            "| Ch | Wave |
|---|---:|
| 1 | 669 |
"
        );
        assert_eq!(
            table_text(&second, &ev, &[]),
            "| Ch | Wave |
|---|---:|
| 10 | 802 |
| 11 | 1365 |
"
        );
        // The source did not repeat the header: the piece opens with its first row (as
        // when the page is converted alone), and nothing is copied.
        let mut bare = whole.clone();
        bare.shifts[0].repeats_header = false;
        assert_eq!(
            table_text(&bare.split_part(1).expect("part 1"), &ev, &[]),
            "| 10 | 802 |
|---|---:|
| 11 | 1365 |
"
        );
        assert_eq!(second.page().number, pages[1].number);
        assert_eq!(first.page().number, pages[0].number);
    }

    /// A layout block joined across a page break is emitted one piece per page, with the
    /// columns of the whole block (the lone row of page 2 keeps its indentation).
    #[test]
    fn a_joined_layout_block_is_split_into_pieces_that_line_up() {
        let pages = doc(&[&[("a", 10.0, R, 0.0)], &[("b", 10.0, R, 0.0)]]);
        let ev = DocEvidence::from_pages(&[], true);
        let whole = TableItem {
            pages: pages.iter().collect(),
            shifts: vec![table::Shift {
                from: 400.0,
                offset: 500.0,
                repeats_header: false,
            }],
            body: Body::Layout {
                rows: vec![
                    vec![word("Ano", 50.0, 100.0), word("Total", 150.0, 100.0)],
                    vec![word("2023", 50.0, 112.0), word("12", 160.0, 112.0)],
                    vec![word("9", 160.0, 600.0)],
                ],
            },
            caption: Vec::new(),
            above: Vec::new(),
            below: Vec::new(),
            part: 0,
            layout_rows: None,
        };
        let first = whole.split_part(0).expect("part 0");
        let second = whole.split_part(1).expect("part 1");
        assert_eq!(
            table_text(&first, &ev, &[]),
            "```
Ano                 Total
2023                  12
```
"
        );
        assert_eq!(
            table_text(&second, &ev, &[]),
            "```
                      9
```
"
        );
        assert_eq!(second.page().number, pages[1].number);
        assert!(whole.split_part(2).is_none());
    }

    #[test]
    fn tables_as_pipe_tables_and_layout_blocks() {
        let p = &doc(&[&[("x", 10.0, R, 0.0)]])[0];
        let ev = DocEvidence::from_pages(&[], true);
        let cell = |t: &str| vec![vec![word(t, 0.0, 0.0)]];
        let grid = Body::Grid {
            align: vec![Align::Left, Align::Right],
            header: 1,
            rows: vec![
                vec![cell("Nome"), cell("Valor")],
                vec![cell("a|b"), Vec::new()],
                vec![
                    vec![
                        vec![word("dois", 0.0, 0.0)],
                        vec![word("linhas", 0.0, 12.0)],
                    ],
                    cell("*3*"),
                ],
            ],
        };
        assert_eq!(
            table_text(&TableItem::single(p, grid.clone()), &ev, &[]),
            r"| Nome | Valor |
|---|---:|
| a\|b | |
| dois linhas | \*3\* |
"
        );
        let layout = Body::Layout {
            rows: vec![
                vec![word("Ano", 50.0, 100.0), word("Total", 150.0, 100.0)],
                vec![word("2023", 50.0, 112.0), word("12", 160.0, 112.0)],
            ],
        };
        assert_eq!(
            table_text(&TableItem::single(p, layout.clone()), &ev, &[]),
            "```
Ano                 Total
2023                  12
```
"
        );
    }

    /// A run of glyphs: (text, size, raise in pt above the line baseline, superscript
    /// glyph drawn at full size, mono). Glyphs advance 0.5 em; a space is a generated
    /// zero-width char plus a 0.25 em gap. Ink: lining digits 0.66 em tall on the
    /// baseline; a superscript glyph's ink is 0.34 em tall, 0.36 em above it (Typst).
    type Run<'a> = (&'a str, f32, f32, bool, bool);

    fn runs(spec: &[Run], base: f32) -> Vec<Char> {
        let mut out = Vec::new();
        let mut x = 50.0;
        for &(text, size, raise, sups, mono) in spec {
            let b = base - raise;
            let style = Style {
                mono,
                ..Style::default()
            };
            let font = if mono { "Mono" } else { "Serif" };
            for ch in text.chars() {
                let space = ch == ' ';
                let w = if space { 0.0 } else { 0.5 * size };
                let ink = if space {
                    None
                } else if sups {
                    Some(Rect::new(x, b - 0.7 * size, x + w, b - 0.36 * size))
                } else {
                    Some(Rect::new(x, b - 0.66 * size, x + w, b))
                };
                out.push(Char {
                    ch,
                    bbox: Rect::new(x, b - 0.9 * size, x + w, b + 0.25 * size),
                    ink,
                    baseline: b,
                    size,
                    font: font.into(),
                    style,
                    generated: space,
                    kind: CharKind::Text,
                    source: Default::default(),
                    direction: Default::default(),
                });
                x += if space { 0.25 * size } else { w };
            }
        }
        out
    }

    /// One block per spec line (lines 60 pt apart), rendered.
    fn sup_blocks(lines: &[&[Run]]) -> Vec<String> {
        let chars = lines
            .iter()
            .enumerate()
            .flat_map(|(i, l)| runs(l, 100.0 + 60.0 * i as f32))
            .collect();
        let pages = layout_document(vec![PagePrimitives {
            width: 600.0,
            height: 800.0,
            chars,
            path_marks: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: None,
        }]);
        body(&md(&pages, &[]))
    }

    #[test]
    fn superscript_marks_become_unicode() {
        let got = sup_blocks(&[
            // LaTeX/LibreOffice/Chrome call: 7 pt, 3.6 pt above a 10 pt baseline.
            &[
                ("Há uma nota ao final desta frase.", 10.0, 0.0, false, false),
                ("1", 7.0, 3.6, false, false),
            ],
            // LaTeX footnote: 6 pt mark, 2.9 pt above an 8 pt baseline, then a space.
            &[
                ("1", 6.0, 2.9, false, false),
                (" Notas de rodapé no fim.", 8.0, 0.0, false, false),
            ],
            // Typst: superscript glyphs at body size on the baseline, inside the word.
            &[
                ("Há uma nota ao final desta frase.", 11.0, 0.0, false, false),
                ("1", 11.0, 0.0, true, false),
            ],
            &[
                ("1", 9.4, 0.0, true, false),
                ("Notas de rodapé no fim.", 9.4, 0.0, false, false),
            ],
            // Affiliations (arXiv): `Tan¹,`, `Kang²,¹`.
            &[
                ("Ee-Leng Tan", 10.0, 0.0, false, false),
                ("1", 7.0, 3.6, false, false),
                (", Boyi Kang", 10.0, 0.0, false, false),
                ("2,1", 7.0, 3.6, false, false),
            ],
            // An exponent with a sign: `10⁻³`.
            &[
                ("Uma taxa de 1 × 10", 10.0, 0.0, false, false),
                ("−3", 7.0, 3.6, false, false),
                (" por época.", 10.0, 0.0, false, false),
            ],
        ]);
        assert_eq!(
            got,
            [
                "Há uma nota ao final desta frase.¹",
                "¹ Notas de rodapé no fim.",
                "Há uma nota ao final desta frase.¹",
                "¹ Notas de rodapé no fim.",
                "Ee-Leng Tan¹, Boyi Kang²,¹",
                "Uma taxa de 1 × 10⁻³ por época.",
            ]
        );
    }

    #[test]
    fn baseline_digits_and_other_scripts_stay() {
        let got = sup_blocks(&[
            // Baseline digits, full-size lining ink.
            &[("Em 2024 foram 3 casos.", 10.0, 0.0, false, false)],
            // Ordinal: the raised `º` has no digit, the `1` is on the baseline.
            &[
                ("o 1", 10.0, 0.0, false, false),
                ("º", 7.0, 3.6, false, false),
                (" lugar", 10.0, 0.0, false, false),
            ],
            // A raised run with a letter is not half-converted.
            &[
                ("w = c", 10.0, 0.0, false, false),
                ("−(1−γ)", 7.0, 3.6, false, false),
            ],
            // Subscript (below the baseline) and code.
            &[
                ("H", 10.0, 0.0, false, false),
                ("2", 7.0, -2.0, false, false),
                ("O e", 10.0, 0.0, false, false),
            ],
            &[
                ("x = y", 10.0, 0.0, false, true),
                ("2", 7.0, 3.6, false, true),
            ],
        ]);
        assert!(
            got.iter().all(|b| !b.contains(['¹', '²', '³', '⁻'])),
            "{got:?}"
        );
        assert_eq!(got[0], "Em 2024 foram 3 casos.");
        assert!(got[1].contains("1º") || got[1].contains("1 º"), "{got:?}");
        assert!(got[2].contains("(1−γ)"), "{got:?}");
    }

    /// `(text, x, size, gap before in pt)` lines, one slice per page.
    type X<'a> = (&'a str, f32, f32, f32);

    fn doc_x(pages: &[&[X]]) -> Vec<Page> {
        let prims = pages
            .iter()
            .map(|lines| {
                let mut chars = Vec::new();
                let mut base = 50.0;
                for (t, x, size, gap) in lines.iter() {
                    base += gap;
                    chars.extend(line(t, *x, base, *size, R));
                }
                PagePrimitives {
                    width: 600.0,
                    height: 800.0,
                    chars,
                    path_marks: Vec::new(),
                    rules: Vec::new(),
                    tag_cells: Vec::new(),
                    frame: None,
                }
            })
            .collect();
        layout_document(prims)
    }

    const WIDE: &str = "texto do corpo que ocupa a linha inteira da coluna de ponta a ponta";

    #[test]
    fn indented_blocks_become_quotes() {
        // Page 2 (page 1 is front matter): body, a two-paragraph quote indented 3 em on
        // the left and 2.6 em on the right and body after it.
        let pages = doc_x(&[
            &[("Primeira página.", 50.0, 10.0, 0.0)],
            &[
                (WIDE, 50.0, 10.0, 0.0),
                (WIDE, 50.0, 10.0, 12.0),
                (
                    "citação recuada dos dois lados que ocupa duas linhas",
                    80.0,
                    10.0,
                    20.0,
                ),
                (
                    "e termina antes da margem direita do texto.",
                    80.0,
                    10.0,
                    12.0,
                ),
                (
                    "Segundo parágrafo da mesma citação recuada",
                    80.0,
                    10.0,
                    20.0,
                ),
                ("e que também ocupa duas linhas inteiras", 80.0, 10.0, 12.0),
                (WIDE, 50.0, 10.0, 20.0),
                ("Fim.", 50.0, 10.0, 12.0),
            ],
        ]);
        let got = body(&md(&pages, &[]));
        assert_eq!(
            got[2],
            "> citação recuada dos dois lados que ocupa duas linhas e termina antes da \
             margem direita do texto.\n>\n> Segundo parágrafo da mesma citação recuada e \
             que também ocupa duas linhas inteiras",
            "{got:?}"
        );
        assert!(!got[3].starts_with('>'), "{got:?}");
        // JSON: one quote node with two paragraphs.
        let doc = crate::json::document(&pages, &[], &opts(None, true));
        let quotes: Vec<_> = doc
            .items
            .iter()
            .filter(|n| matches!(n, crate::json::Node::Quote { .. }))
            .collect();
        assert_eq!(quotes.len(), 1);
        if let crate::json::Node::Quote { paragraphs, .. } = quotes[0] {
            assert_eq!(paragraphs.len(), 2);
            assert_eq!(paragraphs[0].depth, 1);
        }
    }

    #[test]
    fn a_list_goes_on_after_a_page_break_and_its_notes() {
        let pages = doc_x(&[
            &[
                ("Uma lista:", 50.0, 10.0, 0.0),
                ("• primeiro item", 60.0, 10.0, 20.0),
                ("• subitem", 75.0, 10.0, 12.0),
                ("1 Uma nota de rodapé no pé da página.", 50.0, 8.0, 300.0),
            ],
            &[
                ("• outro subitem", 75.0, 10.0, 0.0),
                ("• segundo item", 60.0, 10.0, 12.0),
            ],
        ]);
        assert_eq!(
            md(&pages, &[]),
            "<!-- pdfsift: source=x.pdf pages=1-2/2 -->\n<!-- page: 1 -->\nUma lista:\n\n\
             - primeiro item\n  - subitem\n<!-- page: 2 -->\n  - outro subitem\n\
             - segundo item\n\n1 Uma nota de rodapé no pé da página.\n"
        );
    }

    #[test]
    fn an_item_ends_where_the_paragraph_starts_and_keeps_its_paragraphs() {
        let pages = doc_x(&[&[
            ("Lista:", 50.0, 10.0, 0.0),
            ("1. um item com dois parágrafos", 50.0, 10.0, 20.0),
            ("o segundo parágrafo do item fica recuado", 60.0, 10.0, 20.0),
            ("2. item curto", 50.0, 10.0, 20.0),
            (WIDE, 50.0, 10.0, 12.0),
            (WIDE, 50.0, 10.0, 12.0),
        ]]);
        assert_eq!(
            body(&md(&pages, &[])),
            [
                "Lista:",
                "1. um item com dois parágrafos",
                "   o segundo parágrafo do item fica recuado\n2. item curto",
                &format!("{WIDE} {WIDE}"),
            ]
        );
    }
}
