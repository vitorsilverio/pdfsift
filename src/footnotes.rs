//! Footnotes and endnotes (decision 0005, achado 024): the call in the text becomes
//! `[^n]` and the note becomes a definition `[^n]: text`, at the end of its page for a
//! footnote and where it is for an endnote.
//!
//! Pure: runs on grouped pages after `markdown::mark_superscripts` (calls are Unicode
//! superscript digits by then) and before classification. It rewrites the words in
//! place (calls become [`CALL_OPEN`] label [`CALL_CLOSE`], marks are split from the note
//! text, Chrome's `↩︎` back-links are dropped) and returns which blocks are notes.
//!
//! Conservative (decision 0005): a note is only taken when a call with its number is
//! found, and a superscript is only a call when a note with its number is found. Anything
//! else (exponents, affiliation marks, notes without a call) stays as it was.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::layout::{Block, Page};

/// Starts a call's label in the words' text. Unicode noncharacters: they survive
/// Markdown escaping unchanged and never stand for text, so the outputs turn them into
/// `[^` and `]` after escaping ([`resolve`]). Any already in the PDF's text are replaced
/// by U+FFFD first.
pub(crate) const CALL_OPEN: char = '\u{FDD0}';
/// Ends a call's label.
pub(crate) const CALL_CLOSE: char = '\u{FDD1}';

/// A footnote is smaller than the body: at most this fraction of the body size.
/// Kitchen-sink: LaTeX 8/10 (0.80), LibreOffice 10/12 (0.83), Typst 9.4/11 (0.85);
/// ICASSP (arXiv 2509.23299) 8/10. Same value as `markdown::FOOTNOTE_RATIO`.
const NOTE_RATIO: f32 = 0.95;
/// Largest note number taken (three digits): a longer digit run is not a note mark.
const MAX_MARK_DIGITS: usize = 3;

/// One note definition inside a block: `lines` of the block, whose first line starts
/// with the note's mark (its first word, dropped from the text), then the whole of the
/// `more` blocks.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Def {
    pub(crate) label: String,
    pub(crate) lines: Range<usize>,
    /// Blocks (page index, block index) that continue the note: the rest of a note cut
    /// into its own block (the next line, a second paragraph, the next page), or the
    /// paragraphs of a Chrome endnote after its first.
    pub(crate) more: Vec<(usize, usize)>,
    /// An endnote (stays where it is) rather than a footnote (end of its page).
    pub(crate) endnote: bool,
}

/// What [`apply`] found.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    /// (page index, block index) → the notes the block holds, in order.
    pub(crate) defs: BTreeMap<(usize, usize), Vec<Def>>,
    /// Continuation blocks ([`Def::more`]) → page index of their note.
    pub(crate) cont: BTreeMap<(usize, usize), usize>,
}

impl Notes {
    /// The block is (part of) a note: it is not emitted on its own.
    pub(crate) fn is_def(&self, page: usize, block: usize) -> bool {
        self.defs.contains_key(&(page, block)) || self.cont.contains_key(&(page, block))
    }
}

/// `[^label]` for every call in `s`.
pub(crate) fn resolve(s: &str) -> String {
    if !s.contains(CALL_OPEN) {
        return s.to_string();
    }
    s.replace(CALL_OPEN, "[^").replace(CALL_CLOSE, "]")
}

/// `s` without its calls (for heading titles in a table of contents).
pub(crate) fn strip(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside = false;
    for c in s.chars() {
        match c {
            CALL_OPEN => inside = true,
            CALL_CLOSE => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Value of a Unicode superscript digit.
fn sup_digit(c: char) -> Option<u32> {
    Some(match c {
        '⁰' => 0,
        '¹' => 1,
        '²' => 2,
        '³' => 3,
        '⁴' => 4,
        '⁵' => 5,
        '⁶' => 6,
        '⁷' => 7,
        '⁸' => 8,
        '⁹' => 9,
        _ => return None,
    })
}

/// Superscript signs: a digit run next to one is part of a formula (`10⁻³`).
fn sup_sign(c: char) -> bool {
    matches!(c, '⁺' | '⁻' | '⁼' | '⁽' | '⁾')
}

/// A char after which a superscript is an exponent, not a call: Greek letters (`δ²`)
/// and mathematical operators (`∥u∥²`, ICASSP p. 3, where footnote 2 is on the same
/// page).
fn math_char(c: char) -> bool {
    matches!(c, '\u{0370}'..='\u{03FF}' | '\u{2200}'..='\u{22FF}' | '\u{27C0}'..='\u{27EF}' | '\u{2980}'..='\u{2AFF}' | '^')
}

/// The mark that opens a note: a run of superscript digits (`¹`, LaTeX, Typst, ICASSP),
/// or a word of plain digits (`1`, LibreOffice). Returns the value and the mark's byte
/// length in `text` (a superscript mark may be glued to the note's first word).
fn note_mark(text: &str) -> Option<(u32, usize)> {
    if !text.is_empty() && text.len() <= MAX_MARK_DIGITS && text.bytes().all(|b| b.is_ascii_digit())
    {
        return Some((text.parse().ok()?, text.len()));
    }
    let mut value = 0u32;
    let mut len = 0;
    let mut n = 0;
    for c in text.chars() {
        let Some(d) = sup_digit(c) else { break };
        value = value * 10 + d;
        len += c.len_utf8();
        n += 1;
        if n > MAX_MARK_DIGITS {
            return None;
        }
    }
    let rest = text.get(len..)?;
    (n > 0 && !rest.starts_with(|c: char| sup_sign(c) || c == ',')).then_some((value, len))
}

/// The number of an ordered-list item `1.` (Chrome's endnotes are pandoc's `<ol>`).
fn item_number(b: &Block) -> Option<u32> {
    let first = b.lines.first()?.words.first()?;
    let num = first.text.strip_suffix('.')?;
    if num.is_empty() || num.len() > MAX_MARK_DIGITS || !num.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    num.parse().ok()
}

/// The block ends with pandoc's `↩︎` back-link (U+21A9, optionally U+FE0E).
fn ends_with_backlink(b: &Block) -> bool {
    b.lines
        .last()
        .and_then(|l| l.words.last())
        .is_some_and(|w| w.text.trim_end_matches('\u{FE0E}').ends_with('\u{21A9}'))
}

/// A Chrome endnote spans at most this many blocks (one per paragraph); the rich-text
/// corpus has a two-paragraph note.
const MAX_ENDNOTE_BLOCKS: usize = 5;

/// Chrome (pandoc HTML) endnotes of a page: (blocks, number). A note is an ordered-list
/// item `n.` whose last paragraph ends with the `↩︎` back-link; a note with several
/// paragraphs is several blocks, the back-link only on the last.
fn endnotes(page: &Page) -> Vec<(Vec<usize>, u32)> {
    let mut out = Vec::new();
    for (bi, b) in page.blocks.iter().enumerate() {
        if !ends_with_backlink(b) {
            continue;
        }
        let mut s = bi;
        loop {
            if let Some(v) = item_number(&page.blocks[s]) {
                if page.blocks[s..=bi]
                    .iter()
                    .map(|b| b.lines.iter().map(|l| l.words.len()).sum::<usize>())
                    .sum::<usize>()
                    >= 2
                {
                    out.push(((s..=bi).collect(), v));
                }
                break;
            }
            if s == 0 || bi - s + 1 >= MAX_ENDNOTE_BLOCKS || ends_with_backlink(&page.blocks[s - 1])
            {
                break;
            }
            s -= 1;
        }
    }
    out
}

/// Notes of a footnote block: (number, first line).
type BlockNotes = Vec<(u32, usize)>;

/// The notes of a footnote block: (value, first line). The first line opens with a mark;
/// another line opens a new note only when its mark is the next number (ICASSP: `¹ url`
/// / `² url` in one block), so a continuation line starting with a number does not.
fn block_notes(b: &Block) -> Option<BlockNotes> {
    let mark = |li: usize| {
        b.lines
            .get(li)
            .and_then(|l| l.words.first())
            .and_then(|w| note_mark(&w.text))
            .map(|(v, _)| v)
    };
    let mut out = vec![(mark(0)?, 0)];
    for li in 1..b.lines.len() {
        if let Some(v) = mark(li)
            && out.last().is_some_and(|(p, _)| v == p + 1)
        {
            out.push((v, li));
        }
    }
    Some(out)
}

fn has_figure(b: &Block) -> bool {
    b.lines
        .iter()
        .flat_map(|l| &l.words)
        .any(|w| w.figure.is_some())
}

/// Every char of the block's words is inside a `Note` / `FENote` element.
fn tagged_note(page: &Page, b: &Block) -> bool {
    let mut any = false;
    for w in b.lines.iter().flat_map(|l| &l.words) {
        for i in w.chars.clone() {
            match page.chars.get(i) {
                Some(c) if c.source.struct_note => any = true,
                Some(c) if c.ch.is_whitespace() || c.generated => {}
                _ => return false,
            }
        }
    }
    any
}

/// Note-sized: smaller than the body ([`NOTE_RATIO`]) or tagged `Note`.
fn note_sized(page: &Page, b: &Block, body: f32) -> bool {
    b.size <= NOTE_RATIO * body || tagged_note(page, b)
}

/// In the note area, per block of the page: a note-sized block (not figure text or code)
/// with no body-sized block below it in its x-range. The note area is the bottom of the
/// page or of its column (ICASSP's notes close column 2). Computed once per page: asking
/// block by block re-measured every other block, which took 9 s on a fuzzed page of
/// 16 000 blocks (achado 035).
fn note_area(page: &Page, body: f32) -> Vec<bool> {
    let blocks = &page.blocks;
    let figure: Vec<bool> = blocks.iter().map(has_figure).collect();
    let sized: Vec<bool> = blocks.iter().map(|b| note_sized(page, b, body)).collect();
    let blockers: Vec<usize> = (0..blocks.len())
        .filter(|&i| !figure[i] && !sized[i])
        .collect();
    blocks
        .iter()
        .enumerate()
        .map(|(bi, b)| {
            if figure[bi] || b.style.mono || !sized[bi] {
                return false;
            }
            !blockers.iter().any(|&oi| {
                let o = &blocks[oi];
                oi != bi && o.bbox.top > b.bbox.top && o.bbox.h_overlap(&b.bbox) > 0.0
            })
        })
        .collect()
}

/// Footnote candidates of a page: blocks in the note area (`area`, from [`note_area`])
/// opening with a mark.
fn footnote_blocks(page: &Page, area: &[bool]) -> Vec<(usize, BlockNotes)> {
    (0..page.blocks.len())
        .filter(|&bi| area.get(bi).copied().unwrap_or(false))
        .filter_map(|bi| block_notes(&page.blocks[bi]).map(|n| (bi, n)))
        .collect()
}

/// The text does not end a sentence: the note goes on in the next block.
fn open_ended(b: &Block) -> bool {
    b.lines
        .last()
        .and_then(|l| l.words.last())
        .is_some_and(|w| {
            !w.text
                .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']'])
                .ends_with(['.', '!', '?', '…'])
        })
}

/// A superscript digit run in a word that may be a call.
#[derive(Debug)]
struct Call {
    page: usize,
    block: usize,
    line: usize,
    word: usize,
    bytes: Range<usize>,
    value: u32,
}

/// Superscript digit runs of the page's prose (not notes, figures or code) that are not
/// exponents or affiliation lists.
fn calls_of(pi: usize, page: &Page, skip: &BTreeSet<usize>, out: &mut Vec<Call>) {
    for (bi, b) in page.blocks.iter().enumerate() {
        if skip.contains(&bi) || has_figure(b) || b.style.mono {
            continue;
        }
        for (li, l) in b.lines.iter().enumerate() {
            for (wi, w) in l.words.iter().enumerate() {
                if w.style.mono {
                    continue;
                }
                let before_word = (wi > 0 && w.glued)
                    .then(|| l.words[wi - 1].text.chars().last())
                    .flatten();
                let chars: Vec<(usize, char)> = w.text.char_indices().collect();
                let mut k = 0;
                while k < chars.len() {
                    if sup_digit(chars[k].1).is_none() {
                        k += 1;
                        continue;
                    }
                    let start = k;
                    let mut value = 0u32;
                    while k < chars.len()
                        && let Some(d) = sup_digit(chars[k].1)
                    {
                        value = value.saturating_mul(10).saturating_add(d);
                        k += 1;
                    }
                    let at = |j: Option<usize>| j.and_then(|j| chars.get(j)).map(|(_, c)| *c);
                    let prev = if start > 0 {
                        at(Some(start - 1))
                    } else {
                        before_word
                    };
                    let prev2 = start.checked_sub(2).and_then(|j| at(Some(j)));
                    let next = at(Some(k));
                    let next2 = at(Some(k + 1));
                    let is_sup = |c: Option<char>| c.is_some_and(|c| sup_digit(c).is_some());
                    let formula = prev.is_some_and(|c| math_char(c) || sup_sign(c))
                        || next.is_some_and(sup_sign);
                    // `²,¹` (affiliations): a list of marks, never a note call.
                    let list =
                        prev == Some(',') && is_sup(prev2) || next == Some(',') && is_sup(next2);
                    if formula || list || k - start > MAX_MARK_DIGITS {
                        continue;
                    }
                    let end = chars.get(k).map_or(w.text.len(), |(b, _)| *b);
                    out.push(Call {
                        page: pi,
                        block: bi,
                        line: li,
                        word: wi,
                        bytes: chars[start].0..end,
                        value,
                    });
                }
            }
        }
    }
}

/// Finds footnotes and endnotes and rewrites `pages` for them; `body` is the document's
/// body size.
pub(crate) fn apply(pages: &mut [Page], body: f32) -> Notes {
    // Our sentinels must not come from the PDF.
    for w in pages
        .iter_mut()
        .flat_map(|p| p.blocks.iter_mut())
        .flat_map(|b| b.lines.iter_mut())
        .flat_map(|l| l.words.iter_mut())
    {
        if w.text.contains([CALL_OPEN, CALL_CLOSE]) {
            w.text = w.text.replace([CALL_OPEN, CALL_CLOSE], "\u{FFFD}");
        }
    }

    // Candidates.
    let area: Vec<Vec<bool>> = pages.iter().map(|p| note_area(p, body)).collect();
    let foot: Vec<Vec<(usize, BlockNotes)>> = pages
        .iter()
        .zip(&area)
        .map(|(p, a)| footnote_blocks(p, a))
        .collect();
    let end: Vec<Vec<(Vec<usize>, u32)>> = pages.iter().map(endnotes).collect();
    let mut calls = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        let skip: BTreeSet<usize> = foot[pi]
            .iter()
            .map(|(bi, _)| *bi)
            .chain(end[pi].iter().flat_map(|(bs, _)| bs.iter().copied()))
            .collect();
        calls_of(pi, p, &skip, &mut calls);
    }

    // Footnotes: a block is taken when a call on its page has one of its numbers; the
    // first block of the page with a number wins.
    // (page, value) → (block, line range) of the accepted footnotes.
    let mut foot_defs: BTreeMap<(usize, u32), (usize, Range<usize>)> = BTreeMap::new();
    for (pi, cands) in foot.iter().enumerate() {
        let on_page: BTreeSet<u32> = calls
            .iter()
            .filter(|c| c.page == pi)
            .map(|c| c.value)
            .collect();
        for (bi, notes) in cands {
            let fresh = notes
                .iter()
                .all(|(v, _)| !foot_defs.contains_key(&(pi, *v)));
            if !fresh || !notes.iter().any(|(v, _)| on_page.contains(v)) {
                continue;
            }
            let n = pages[pi].blocks[*bi].lines.len();
            for (k, (v, li)) in notes.iter().enumerate() {
                let to = notes.get(k + 1).map_or(n, |(_, l)| *l);
                foot_defs.insert((pi, *v), (*bi, *li..to));
            }
        }
    }
    // Endnotes: taken when a call anywhere has the number and is not a footnote's.
    let foot_call = |c: &Call| foot_defs.contains_key(&(c.page, c.value));
    let end_values: BTreeSet<u32> = calls
        .iter()
        .filter(|c| !foot_call(c))
        .map(|c| c.value)
        .collect();
    let mut end_defs: BTreeMap<u32, (usize, Vec<usize>)> = BTreeMap::new();
    for (pi, ends) in end.iter().enumerate() {
        for (bs, v) in ends {
            if end_values.contains(v) {
                end_defs.entry(*v).or_insert((pi, bs.clone()));
            }
        }
    }

    // Footnote continuations: mark-less blocks of the note area after a note, on its
    // page (LibreOffice and LaTeX cut a note's last line, or its second paragraph, into
    // a block of its own), or at the top of the next page's note area when the note is
    // left open (LibreOffice rich-text p. 7 → 8). Any other block in between ends the
    // note.
    let def_blocks: BTreeSet<(usize, usize)> = foot_defs
        .iter()
        .map(|(&(pi, _), (bi, _))| (pi, *bi))
        .collect();
    let last_note = |pi: usize, bi: usize| {
        foot_defs
            .iter()
            .filter(|((p, _), (b, _))| *p == pi && *b == bi)
            .max_by_key(|(_, (_, l))| l.start)
            .map(|(&k, _)| k)
    };
    let mut conts: BTreeMap<(usize, u32), Vec<(usize, usize)>> = BTreeMap::new();
    // The note the next block may continue, and whether it is left open.
    let mut current: Option<((usize, u32), bool)> = None;
    for (pi, p) in pages.iter().enumerate() {
        // A note left open on the previous page, for the first mark-less block of this
        // page's note area (body text comes before it).
        let mut carry = current.filter(|((cp, _), open)| *open && cp + 1 == pi);
        current = None;
        for (bi, b) in p.blocks.iter().enumerate() {
            if def_blocks.contains(&(pi, bi)) {
                current = last_note(pi, bi).map(|k| (k, open_ended(b)));
                carry = None;
                continue;
            }
            let in_area = area[pi].get(bi).copied().unwrap_or(false);
            if !(in_area && block_notes(b).is_none()) {
                current = None;
                continue;
            }
            if let Some((k, _)) = current.or(carry.take()) {
                conts.entry(k).or_default().push((pi, bi));
                current = Some((k, open_ended(b)));
            }
        }
    }

    // Labels: the note's number, or `p<page>-<n>` when the number repeats (decision 0005).
    let mut count: BTreeMap<u32, usize> = BTreeMap::new();
    for v in foot_defs
        .keys()
        .map(|(_, v)| *v)
        .chain(end_defs.keys().copied())
    {
        *count.entry(v).or_default() += 1;
    }
    let label = |pi: usize, v: u32, pages: &[Page]| {
        if count.get(&v).copied().unwrap_or(0) > 1 {
            format!("p{}-{v}", pages[pi].number)
        } else {
            v.to_string()
        }
    };

    // Rewrite the calls, last first so byte ranges stay valid.
    for c in calls.iter().rev() {
        let lab = if foot_defs.contains_key(&(c.page, c.value)) {
            label(c.page, c.value, pages)
        } else if let Some((epi, _)) = end_defs.get(&c.value) {
            label(*epi, c.value, pages)
        } else {
            continue;
        };
        let Some(w) = pages
            .get_mut(c.page)
            .and_then(|p| p.blocks.get_mut(c.block))
            .and_then(|b| b.lines.get_mut(c.line))
            .and_then(|l| l.words.get_mut(c.word))
        else {
            continue;
        };
        if w.text.get(c.bytes.clone()).is_none() {
            continue;
        }
        w.text
            .replace_range(c.bytes.clone(), &format!("{CALL_OPEN}{lab}{CALL_CLOSE}"));
    }

    // Definitions.
    let mut defs: BTreeMap<(usize, usize), Vec<Def>> = BTreeMap::new();
    let mut cont: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for (&(pi, v), (bi, lines)) in &foot_defs {
        let lab = label(pi, v, pages);
        let Some(b) = pages.get_mut(pi).and_then(|p| p.blocks.get_mut(*bi)) else {
            continue;
        };
        split_mark(b, lines.start);
        let more = conts.get(&(pi, v)).cloned().unwrap_or_default();
        for m in &more {
            cont.insert(*m, pi);
        }
        defs.entry((pi, *bi)).or_default().push(Def {
            label: lab,
            lines: lines.clone(),
            more,
            endnote: false,
        });
    }
    for (&v, (pi, bs)) in &end_defs {
        let (Some(&first), Some(&last)) = (bs.first(), bs.last()) else {
            continue;
        };
        let lab = label(*pi, v, pages);
        let Some(p) = pages.get_mut(*pi) else {
            continue;
        };
        if let Some(b) = p.blocks.get_mut(last) {
            drop_backlinks(b);
        }
        let n = p.blocks.get(first).map_or(0, |b| b.lines.len());
        let more: Vec<(usize, usize)> = bs[1..].iter().map(|&bi| (*pi, bi)).collect();
        for m in &more {
            cont.insert(*m, *pi);
        }
        defs.entry((*pi, first)).or_default().push(Def {
            label: lab,
            lines: 0..n,
            more,
            endnote: true,
        });
    }
    for d in defs.values_mut() {
        d.sort_by_key(|d| d.lines.start);
    }
    Notes { defs, cont }
}

/// Makes the note's mark the first word of line `li` on its own (`¹Notas` → `¹`,
/// `Notas`), so the definition's text is the line without its first word.
fn split_mark(b: &mut Block, li: usize) {
    let Some(line) = b.lines.get_mut(li) else {
        return;
    };
    let Some(w) = line.words.first() else {
        return;
    };
    let Some((_, len)) = note_mark(&w.text) else {
        return;
    };
    if len >= w.text.len() {
        return;
    }
    let mut rest = w.clone();
    rest.text = w.text[len..].to_string();
    rest.glued = false;
    let mark_chars = w.text[..len].chars().count();
    rest.len = rest.len.saturating_sub(mark_chars);
    let mut mark = w.clone();
    mark.text.truncate(len);
    mark.len = mark_chars;
    line.words[0] = mark;
    line.words.insert(1, rest);
}

/// Removes Chrome's `↩︎` back-links from the end of an endnote.
fn drop_backlinks(b: &mut Block) {
    let Some(line) = b.lines.last_mut() else {
        return;
    };
    let Some(w) = line.words.last_mut() else {
        return;
    };
    w.text = w
        .text
        .trim_end_matches(['\u{21A9}', '\u{FE0E}'])
        .to_string();
    if w.text.is_empty() && line.words.len() > 1 {
        line.words.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Line, Rect, Style, Word};

    /// A word at x with the given text, size and baseline.
    fn word(text: &str, x: f32, base: f32, size: f32, glued: bool) -> Word {
        let w = 0.5 * size * text.chars().count() as f32;
        Word {
            text: text.into(),
            bbox: Rect::new(x, base - size, x + w, base + 0.2 * size),
            baseline: base,
            size,
            font: "Serif".into(),
            style: Style::default(),
            glued,
            len: text.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A block of lines (each a list of words separated by spaces; `+` glues a word to
    /// the previous one) starting at (x, top).
    fn block(lines: &[&str], x: f32, top: f32, size: f32) -> Block {
        let mut out = Vec::new();
        for (i, t) in lines.iter().enumerate() {
            let base = top + size + i as f32 * 1.2 * size;
            let mut cx = x;
            let mut words = Vec::new();
            for tok in t.split(' ') {
                let (glued, tok) = match tok.strip_prefix('+') {
                    Some(r) => (true, r),
                    None => (false, tok),
                };
                let w = word(tok, cx, base, size, glued);
                cx = w.bbox.right + 0.25 * size;
                words.push(w);
            }
            let bbox = words
                .iter()
                .skip(1)
                .fold(words[0].bbox, |r, w| r.union(&w.bbox));
            out.push(Line {
                words,
                bbox,
                baseline: base,
                size,
                style: Style::default(),
            });
        }
        let bbox = out
            .iter()
            .skip(1)
            .fold(out[0].bbox, |r, l| r.union(&l.bbox));
        Block {
            lines: out,
            bbox,
            size,
            style: Style::default(),
            region: 0,
        }
    }

    fn page(number: usize, blocks: Vec<Block>) -> Page {
        Page {
            number,
            width: 600.0,
            height: 800.0,
            regions: Vec::new(),
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: crate::layout::frame::Frame::upright(600.0, 800.0),
        }
    }

    /// Calls converted in the pages.
    fn calls(pages: &[Page]) -> usize {
        pages
            .iter()
            .flat_map(texts)
            .map(|t| t.matches(CALL_OPEN).count())
            .sum()
    }

    fn texts(p: &Page) -> Vec<String> {
        p.blocks
            .iter()
            .map(|b| {
                b.lines
                    .iter()
                    .map(|l| l.text())
                    .collect::<Vec<_>>()
                    .join(" / ")
            })
            .collect()
    }

    #[test]
    fn footnote_at_page_bottom_is_matched_to_its_call() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Texto com nota.¹ Mais texto."], 50.0, 100.0, 10.0),
                block(&["¹ Uma nota de rodapé."], 50.0, 700.0, 8.0),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 1);
        assert_eq!(
            notes.defs.get(&(0, 1)),
            Some(&vec![Def {
                label: "1".into(),
                lines: 0..1,
                more: Vec::new(),
                endnote: false
            }])
        );
        assert_eq!(
            resolve(&texts(&pages[0])[0]),
            "Texto com nota.[^1] Mais texto."
        );
    }

    #[test]
    fn plain_digit_mark_and_glued_mark() {
        // LibreOffice: `1 Notas`; Typst: `¹Notas` glued.
        for def in ["1 Nota.", "¹Nota."] {
            let mut pages = vec![page(
                1,
                vec![
                    block(&["Frase +¹ fim."], 50.0, 100.0, 12.0),
                    block(&[def], 50.0, 700.0, 10.0),
                ],
            )];
            let notes = apply(&mut pages, 12.0);
            assert_eq!(calls(&pages), 1, "{def}");
            assert!(notes.is_def(0, 1), "{def}");
            let first = &pages[0].blocks[1].lines[0].words;
            assert_eq!(first[1].text, "Nota.", "{def}");
        }
    }

    #[test]
    fn two_notes_in_one_block_are_split_by_their_numbers() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Whisper [24]¹ and WavLM [25]² here."], 50.0, 100.0, 10.0),
                block(
                    &["¹ https://a.example/x", "² https://b.example/y"],
                    60.0,
                    700.0,
                    8.0,
                ),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 2);
        let d = &notes.defs[&(0, 1)];
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].lines, 0..1);
        assert_eq!(d[1].lines, 1..2);
        assert_eq!(
            resolve(&texts(&pages[0])[0]),
            "Whisper [24][^1] and WavLM [25][^2] here."
        );
    }

    #[test]
    fn continuation_line_with_a_number_stays_in_the_note() {
        let b = block(
            &["¹ Veja o relatório de", "2020 sobre o tema."],
            50.0,
            700.0,
            8.0,
        );
        assert_eq!(block_notes(&b), Some(vec![(1, 0)]));
    }

    #[test]
    fn exponents_and_affiliations_are_not_calls() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Autor²,¹ e erro δ² = ∥u∥² e 10⁻² m²"], 50.0, 100.0, 10.0),
                block(&["² Nota."], 50.0, 700.0, 8.0),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert!(notes.is_def(0, 1));
        // `m²` is still taken: nothing tells it apart from a call (`frase²`).
        assert_eq!(calls(&pages), 1);
        assert_eq!(
            resolve(&texts(&pages[0])[0]),
            "Autor²,¹ e erro δ² = ∥u∥² e 10⁻² m[^2]"
        );
    }

    #[test]
    fn no_call_no_note_and_no_note_no_call() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Texto sem chamada, m³."], 50.0, 100.0, 10.0),
                block(&["¹ Nota órfã."], 50.0, 700.0, 8.0),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 0);
        assert!(notes.defs.is_empty());
        assert_eq!(texts(&pages[0])[0], "Texto sem chamada, m³.");
    }

    #[test]
    fn small_block_with_body_text_below_is_not_a_footnote() {
        // An affiliation under the authors (arXiv 2509.09931): the body follows it.
        let mut pages = vec![page(
            1,
            vec![
                block(&["Tan¹, Yeow¹"], 50.0, 100.0, 10.0),
                block(&["¹ Smart Nation Lab"], 50.0, 130.0, 8.0),
                block(&["Abstract text."], 50.0, 200.0, 10.0),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 0);
        assert!(notes.defs.is_empty());
    }

    #[test]
    fn note_in_the_other_column_is_found() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Coluna um."], 50.0, 100.0, 10.0),
                block(&["Mais coluna um até o fim."], 50.0, 700.0, 10.0),
                block(&["Coluna dois.¹"], 320.0, 100.0, 10.0),
                block(&["¹ Nota da coluna dois."], 320.0, 720.0, 8.0),
            ],
        )];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 1);
        assert!(notes.is_def(0, 3));
    }

    #[test]
    fn repeated_numbers_get_page_labels() {
        let mk = |n| {
            page(
                n,
                vec![
                    block(&["Frase.¹"], 50.0, 100.0, 10.0),
                    block(&["¹ Nota."], 50.0, 700.0, 8.0),
                ],
            )
        };
        let mut pages = vec![mk(1), mk(2)];
        let notes = apply(&mut pages, 10.0);
        assert_eq!(calls(&pages), 2);
        assert_eq!(notes.defs[&(1, 1)][0].label, "p2-1");
        assert_eq!(resolve(&texts(&pages[0])[0]), "Frase.[^p1-1]");
        assert_eq!(resolve(&texts(&pages[1])[0]), "Frase.[^p2-1]");
    }

    #[test]
    fn chrome_endnote_keeps_its_place_and_drops_the_backlink() {
        let mut pages = vec![
            page(1, vec![block(&["Frase.¹"], 50.0, 100.0, 12.0)]),
            page(
                2,
                vec![
                    block(&["Fim do texto."], 50.0, 100.0, 12.0),
                    block(&["1. Uma nota longa", "que continua.↩︎"], 70.0, 300.0, 12.0),
                ],
            ),
        ];
        let notes = apply(&mut pages, 12.0);
        assert_eq!(calls(&pages), 1);
        assert_eq!(
            notes.defs[&(1, 1)],
            vec![Def {
                label: "1".into(),
                lines: 0..2,
                more: Vec::new(),
                endnote: true
            }]
        );
        assert_eq!(texts(&pages[1])[1], "1. Uma nota longa / que continua.");
    }

    #[test]
    fn ordered_list_without_backlink_is_not_an_endnote() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Frase.¹"], 50.0, 100.0, 12.0),
                block(&["1. Item de lista."], 70.0, 300.0, 12.0),
            ],
        )];
        let notes = apply(&mut pages, 12.0);
        assert_eq!(calls(&pages), 0);
        assert!(notes.defs.is_empty());
    }

    #[test]
    fn sentinels_from_the_pdf_are_neutralised() {
        let mut pages = vec![page(
            1,
            vec![block(&["a\u{FDD0}b\u{FDD1}"], 50.0, 100.0, 10.0)],
        )];
        apply(&mut pages, 10.0);
        assert_eq!(texts(&pages[0])[0], "a\u{FFFD}b\u{FFFD}");
        assert_eq!(strip("x\u{FDD0}1\u{FDD1}."), "x.");
    }

    #[test]
    fn note_cut_into_blocks_is_continued_on_its_page() {
        // LibreOffice rich-text p. 4: the note's second paragraph and its last line are
        // blocks of their own.
        let mut pages = vec![page(
            1,
            vec![
                block(&["Texto.³"], 50.0, 100.0, 12.0),
                block(&["³ Primeiro parágrafo."], 50.0, 680.0, 10.0),
                block(&["Segundo parágrafo da"], 50.0, 700.0, 10.0),
                block(&["mesma nota."], 60.0, 715.0, 10.0),
            ],
        )];
        let notes = apply(&mut pages, 12.0);
        assert_eq!(notes.defs[&(0, 1)][0].more, vec![(0, 2), (0, 3)]);
        assert!(notes.is_def(0, 2) && notes.is_def(0, 3));
    }

    #[test]
    fn open_note_goes_on_at_the_top_of_the_next_note_area() {
        // LibreOffice rich-text p. 7 → 8.
        let mut pages = vec![
            page(
                1,
                vec![
                    block(&["Texto.⁷"], 50.0, 100.0, 12.0),
                    block(&["⁷ A nota continua e uma"], 50.0, 700.0, 10.0),
                ],
            ),
            page(
                2,
                vec![
                    block(&["Corpo da página seguinte."], 50.0, 100.0, 12.0),
                    block(&["palavra em itálico."], 60.0, 700.0, 10.0),
                ],
            ),
        ];
        let notes = apply(&mut pages, 12.0);
        assert_eq!(notes.defs[&(0, 1)][0].more, vec![(1, 1)]);
        assert_eq!(notes.cont.get(&(1, 1)), Some(&0));
    }

    #[test]
    fn closed_note_or_body_text_ends_the_note() {
        let mut pages = vec![
            page(
                1,
                vec![
                    block(&["Texto.¹"], 50.0, 100.0, 12.0),
                    block(&["¹ Nota fechada."], 50.0, 700.0, 10.0),
                ],
            ),
            page(2, vec![block(&["© 2026 Editora"], 50.0, 760.0, 10.0)]),
        ];
        let notes = apply(&mut pages, 12.0);
        assert!(notes.defs[&(0, 1)][0].more.is_empty());
        assert!(notes.cont.is_empty());
    }

    #[test]
    fn chrome_endnote_with_two_paragraphs() {
        let mut pages = vec![page(
            1,
            vec![
                block(&["Frase.³"], 50.0, 100.0, 12.0),
                block(&["3. Primeiro parágrafo."], 70.0, 300.0, 12.0),
                block(&["Segundo parágrafo.↩︎"], 90.0, 330.0, 12.0),
            ],
        )];
        let notes = apply(&mut pages, 12.0);
        let d = &notes.defs[&(0, 1)][0];
        assert!(d.endnote);
        assert_eq!(d.more, vec![(0, 2)]);
        assert_eq!(texts(&pages[0])[2], "Segundo parágrafo.");
    }
}
