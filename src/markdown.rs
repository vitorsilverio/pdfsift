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

use std::collections::BTreeSet;

use crate::layout::group::{ALIGN_TOL, SIZE_TOL, is_marker};
use crate::layout::hyphen::{self, Candidate, Decision, DocEvidence, HyphenSignals};
use crate::layout::{Block, CharKind, Page, Word};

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
}

/// The Markdown text and the warnings for stderr.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub markdown: String,
    pub warnings: Vec<String>,
    /// Which heading source was used (for debugging and tests).
    pub heading_source: Option<HeadingSource>,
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

fn starts_with_list_marker(b: &Block) -> bool {
    b.lines
        .first()
        .is_some_and(|l| l.words.len() >= 2 && l.words.first().is_some_and(|w| is_marker(&w.text)))
}

/// Dominant size of the body text: the size covering most characters.
fn body_size(pages: &[Page]) -> f32 {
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

/// Typographic heading candidates: (block, size or None for "bold at body size").
fn typo_candidates(pages: &[Page], body: f32) -> Vec<(BlockId, Option<f32>)> {
    let mut out = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        for (bi, b) in p.blocks.iter().enumerate() {
            if !heading_shaped(b, MAX_HEADING_LINES) || !isolated(p, bi) {
                continue;
            }
            if b.size >= HEADING_SIZE_RATIO * body {
                out.push(((pi, bi), Some(b.size)));
            } else if b.style.bold && b.lines.len() == 1 && (b.size - body).abs() <= SIZE_TOL * body
            {
                out.push(((pi, bi), None));
            }
        }
    }
    out
}

/// Levels from typography: heading sizes ranked from the largest (level 1); bold at
/// body size comes after every size.
fn typo_levels(cands: &[(BlockId, Option<f32>)]) -> Vec<(BlockId, u8)> {
    let mut sizes: Vec<f32> = Vec::new();
    for s in cands.iter().filter_map(|c| c.1) {
        if !sizes.iter().any(|x| (x - s).abs() <= SIZE_TOL * x.max(s)) {
            sizes.push(s);
        }
    }
    sizes.sort_by(|a, b| b.total_cmp(a));
    cands
        .iter()
        .map(|(id, s)| {
            let rank = match s {
                Some(s) => sizes
                    .iter()
                    .position(|x| (x - s).abs() <= SIZE_TOL * x.max(*s))
                    .unwrap_or(0),
                None => sizes.len(),
            };
            (*id, u8::try_from(rank + 1).unwrap_or(6).min(6))
        })
        .collect()
}

/// Matches outline titles to blocks on their target page (then the next one, for
/// destinations that point just before the heading).
fn outline_levels(pages: &[Page], outline: &[OutlineEntry]) -> Vec<(BlockId, u8)> {
    let mut taken: BTreeSet<BlockId> = BTreeSet::new();
    let mut out = Vec::new();
    for e in outline {
        let want = norm(&e.title);
        if want.is_empty() {
            continue;
        }
        let want_unnumbered = norm_unnumbered(&e.title);
        let found = [e.page, e.page + 1].into_iter().find_map(|n| {
            let pi = n.checked_sub(1)?;
            let p = pages.get(pi)?;
            p.blocks.iter().enumerate().find_map(|(bi, b)| {
                if taken.contains(&(pi, bi)) || b.lines.len() > MAX_HEADING_LINES {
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
            with_title(outline_levels(pages, outline)),
            HeadingSource::Outline,
        ),
        HeadingSource::Tags => (tagged(), HeadingSource::Tags),
        HeadingSource::Typography => (
            typo_levels(&typo_candidates(pages, body)),
            HeadingSource::Typography,
        ),
        HeadingSource::Auto => {
            let o = outline_levels(pages, outline);
            if use_outline(&o) {
                return (with_title(o), HeadingSource::Outline);
            }
            let t = tagged();
            if !t.is_empty() {
                return (t, HeadingSource::Tags);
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
#[derive(Clone, Copy)]
struct Seg<'a> {
    page: &'a Page,
    words: &'a [Word],
}

fn words_text(ws: &[Word]) -> String {
    let mut s = String::new();
    for (i, w) in ws.iter().enumerate() {
        if i > 0 && !w.glued {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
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
fn join_lines(segs: &[Seg], ev: &DocEvidence) -> String {
    let mut out = String::new();
    for (i, s) in segs.iter().enumerate() {
        let t = words_text(s.words);
        if i > 0 {
            match line_join(&segs[i - 1], s, ev) {
                Join::Space => out.push(' '),
                Join::DropHyphen => {
                    out.pop();
                }
                Join::Glue => {}
            }
        }
        out.push_str(&t);
    }
    // Soft hyphens that do not end a line are invisible (Typst leaves them in the text).
    out.retain(|c| c != '\u{AD}');
    out
}

// ---------------------------------------------------------------- escaping

/// Escapes characters that Markdown would read as inline structure.
fn escape_inline(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        let escape = match c {
            '\\' | '*' | '`' | '[' | ']' | '<' => true,
            // `snake_case` cannot open emphasis; only a word-boundary `_` can.
            '_' => {
                let prev = i.checked_sub(1).and_then(|j| chars.get(j));
                let next = chars.get(i + 1);
                !(prev.is_some_and(|c| c.is_alphanumeric())
                    && next.is_some_and(|c| c.is_alphanumeric()))
            }
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Escapes what would start a block at the beginning of a line: `#`, `>`, `-`, `+`,
/// `=`, `~`, `|`, and `1.` / `1)`.
fn escape_block_start(s: &str) -> String {
    let t = escape_inline(s);
    if t.starts_with(['#', '>', '-', '+', '=', '~', '|']) {
        return format!("\\{t}");
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits <= 9 {
        let rest = &t[digits..];
        if let Some(r) = rest.strip_prefix(['.', ')']) {
            if r.is_empty() || r.starts_with(' ') {
                let (n, d) = t.split_at(digits);
                return format!("{n}\\{d}");
            }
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

enum Item<'a> {
    PageMarker(usize),
    NoText(usize),
    Heading(u8, Vec<Seg<'a>>),
    Paragraph {
        segs: Vec<Seg<'a>>,
        size: f32,
        /// The last line reaches the block's right edge (see [`full_last_line`]).
        full_last: bool,
    },
    /// Marker text, marker left x and size (for nesting), the item's lines.
    List {
        marker: String,
        x: f32,
        size: f32,
        segs: Vec<Seg<'a>>,
    },
    Code(String),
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
    b.lines.len() >= 2
        && b.lines
            .last()
            .is_some_and(|l| l.bbox.right >= b.bbox.right - FULL_LINE_TOL * b.size)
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

fn list_number(marker: &str) -> Option<u64> {
    let body = marker.strip_suffix(['.', ')'])?;
    if body.is_empty() || !body.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    body.parse().ok()
}

fn is_portuguese(pages: &[Page]) -> bool {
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
    pt > en
}

/// Converts analysed pages into Markdown.
pub fn render(pages: &[Page], outline: &[OutlineEntry], opts: &Options) -> Output {
    let body = body_size(pages);
    let (heads, used) = headings(pages, outline, body, opts.heading_source);
    let level_of = |id: BlockId| heads.iter().find(|(h, _)| *h == id).map(|(_, l)| *l);
    let chars: Vec<Vec<crate::layout::Char>> = pages.iter().map(|p| p.chars.clone()).collect();
    let ev = DocEvidence::from_pages(&chars, is_portuguese(pages));
    let selected = |n: usize| opts.pages.as_ref().is_none_or(|s| s.contains(&n));
    let mut warnings = Vec::new();

    let mut items: Vec<Item> = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        if !selected(p.number) {
            continue;
        }
        if opts.page_markers {
            items.push(Item::PageMarker(p.number));
        }
        if p.blocks.is_empty() {
            items.push(Item::NoText(p.number));
            warnings.push(format!(
                "page {} has no text layer (scanned?); run OCR if its text is needed",
                p.number
            ));
            continue;
        }
        for (bi, b) in p.blocks.iter().enumerate() {
            let segs = |skip: bool| -> Vec<Seg> {
                b.lines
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
            let kind = match level_of((pi, bi)) {
                Some(l) => Kind::Heading(l),
                None if b.style.mono => Kind::Code,
                None if starts_with_list_marker(b) => Kind::ListItem,
                None => Kind::Paragraph,
            };
            match kind {
                Kind::Heading(l) => items.push(Item::Heading(l, segs(false))),
                Kind::Code => items.push(Item::Code(code_text(b))),
                Kind::ListItem => {
                    let m = &b.lines[0].words[0];
                    items.push(Item::List {
                        marker: m.text.clone(),
                        x: m.bbox.left,
                        size: b.size,
                        segs: segs(true),
                    });
                }
                Kind::Paragraph => {
                    // First block of a column or page: maybe the continuation of the
                    // last paragraph (achado 005: paragraphs cross column and page breaks).
                    let new_region = bi == 0 || p.blocks[bi - 1].region != b.region;
                    if continue_paragraph(&items, b, new_region) {
                        if let Some(Item::Paragraph {
                            segs: s, full_last, ..
                        }) = items.iter_mut().rev().find(|it| is_target(it, b.size))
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
                    });
                }
            }
        }
    }

    let mut out = String::new();
    let total = pages.len();
    let shown: Vec<usize> = pages
        .iter()
        .map(|p| p.number)
        .filter(|&n| selected(n))
        .collect();
    out.push_str(&format!(
        "<!-- pdfsift: source={} pages={}/{total} -->\n",
        comment_safe(&opts.source_name),
        ranges(&shown)
    ));
    // List nesting: marker x of each open level and the content indent of each.
    let mut stack: Vec<(f32, usize)> = Vec::new();
    let mut prev_list = false;
    // The metadata comment, like a page marker, is followed directly by the next item.
    let mut prev_marker = true;
    for it in &items {
        let is_list = matches!(it, Item::List { .. });
        let is_marker = matches!(it, Item::PageMarker(_));
        if !is_list && !is_marker {
            stack.clear();
        }
        // Separator: none after a comment, a newline between items of one list (already
        // there), a blank line otherwise.
        if !(prev_marker || is_list && prev_list) {
            out.push('\n');
        }
        match it {
            Item::PageMarker(n) => out.push_str(&format!("<!-- page: {n} -->\n")),
            Item::NoText(n) => {
                out.push_str(&format!("<!-- pdfsift: page {n} has no text layer -->\n"))
            }
            Item::Heading(l, segs) => {
                let mut t = escape_inline(&join_lines(segs, &ev));
                if t.ends_with('#') {
                    t.insert(t.len() - 1, '\\');
                }
                out.push_str(&"#".repeat(usize::from(*l)));
                out.push(' ');
                out.push_str(&t);
                out.push('\n');
            }
            Item::Paragraph { segs, .. } => {
                out.push_str(&escape_block_start(&join_lines(segs, &ev)));
                out.push('\n');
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
            } => {
                let tol = ALIGN_TOL * size;
                while stack.last().is_some_and(|(sx, _)| *x < sx - tol) {
                    stack.pop();
                }
                let same = stack.last().is_some_and(|(sx, _)| (x - sx).abs() <= tol);
                if same {
                    stack.pop();
                }
                let indent = stack.last().map_or(0, |(_, i)| *i);
                let prefix = match list_number(marker) {
                    Some(n) => format!("{n}. "),
                    None if group_bullet(marker) => "- ".to_string(),
                    // `a)`, `(iv)`: keep the source label after a plain bullet.
                    None => format!("- {} ", escape_inline(marker)),
                };
                let content_indent = indent + prefix.chars().count().min(prefix.len());
                stack.push((*x, content_indent));
                out.push_str(&" ".repeat(indent));
                out.push_str(&prefix);
                out.push_str(&escape_block_start(&join_lines(segs, &ev)));
                out.push('\n');
            }
        }
        prev_list = is_list;
        prev_marker = is_marker || matches!(it, Item::NoText(_));
    }
    if !out.ends_with('\n') {
        out.push('\n');
    }
    Output {
        markdown: out,
        warnings,
        heading_source: Some(used),
    }
}

/// A bullet glyph (as opposed to an enumerator like `a)`).
fn group_bullet(marker: &str) -> bool {
    !marker.ends_with(['.', ')'])
}

/// The paragraph a continuation block may join: the last paragraph, with only page
/// markers and smaller paragraphs (footnotes at the bottom of the page) after it.
fn is_target(it: &Item, size: f32) -> bool {
    matches!(it, Item::Paragraph { size: s, .. } if (s - size).abs() <= SIZE_TOL * s.max(size))
}

/// Whether block `b` continues the last paragraph, which must not end a sentence:
/// - `b` starts in lowercase (a colon does not end the sentence then: LibreOffice
///   two-columns p. 3 → 4, `…de parágrafo:` / `um extrator…`). Inside one region too:
///   Typst's run-in `Resumo` label cuts the abstract's first line into its own block;
/// - or `b` opens a column or page and the paragraph's last line is full (a paragraph's
///   last line is short; Chrome two-columns p. 2 → 3 continues with `Markdown final…`).
fn continue_paragraph(items: &[Item], b: &Block, new_region: bool) -> bool {
    for it in items.iter().rev() {
        match it {
            Item::PageMarker(_) => {}
            Item::Paragraph {
                segs,
                size,
                full_last,
            } => {
                if is_target(it, b.size) {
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

/// `1-3,5` from sorted page numbers.
fn ranges(ns: &[usize]) -> String {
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
