//! List items inside one block (achado 025). Pure functions over layout types.
//!
//! Grouping makes one block per list item (achado 004), but two cases put more than an
//! item in a block, because nothing vertical separates them:
//! - the paragraph after the last item (arXiv 2509.09931 p. 1: the item `• Maximum number
//!   of MACs…: 30 MMAC` and the paragraph `Numerous CNN models…` share the line pitch,
//!   1.15 em, so the block goes on). Its first line comes back to the marker's x instead of
//!   the item's text x, and the item's last line is short;
//! - items whose enumerator is glued to the text: LibreOffice draws `10.Detectar` with no
//!   gap when the number is wider than the label slot (rich-text, both LibreOffice PDFs:
//!   gap 0.00 em between `.` and `D`), so `10.` is not a word of its own and items 10–15
//!   joined item 9's block.

use std::ops::Range;

use crate::layout::group::{ALIGN_TOL, is_marker};
use crate::layout::{Block, Char, Line, Page, Word};

/// A line is visibly short when it ends this far (em) left of the block's right edge;
/// the same 1 em as a paragraph's short last line (achado 011, `FULL_LINE_TOL`). arXiv
/// 2509.09931: the item's line ends 3.1 em before the column edge.
const SHORT_LINE: f32 = 1.0;

/// What the lines of a [`Part`] are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// A list item: its first word is the marker.
    Item,
    /// More text of the item open before the block (a further paragraph, or the item's
    /// text going on in the next page or column).
    Text,
    /// A paragraph after the list.
    Paragraph,
}

/// A part of a block: lines `lines` of kind `kind`.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub lines: Range<usize>,
    pub kind: PartKind,
}

/// The list item open where a block starts: its marker, the marker's x and the x of its
/// text.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub marker: String,
    pub x: f32,
    pub text_x: f32,
}

/// The number of an enumerator `12.` / `12)`.
fn number(marker: &str) -> Option<(u64, char)> {
    let close = marker.chars().last().filter(|c| matches!(c, '.' | ')'))?;
    let body = &marker[..marker.len() - 1];
    if body.is_empty() || body.len() > 3 || !body.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((body.parse().ok()?, close))
}

/// The marker at the start of `line` continues the list of `prev` (the current item's
/// marker): the same bullet glyph, or the next number with the same closing character.
fn next_marker(prev: &str, line: &Line) -> bool {
    let Some(w) = line.words.first() else {
        return false;
    };
    if line.words.len() < 2 || !is_marker(&w.text) {
        return false;
    }
    match (number(prev), number(&w.text)) {
        (Some((a, ca)), Some((b, cb))) => b == a + 1 && ca == cb,
        (None, None) => prev == w.text,
        _ => false,
    }
}

/// The block opens with a list marker (an em dash or a horizontal bar is not one: it
/// opens a quote's attribution, `— Autor`).
pub fn starts_with_marker(b: &Block) -> bool {
    b.lines.first().is_some_and(|l| {
        l.words.len() >= 2
            && l.words
                .first()
                .is_some_and(|w| is_marker(&w.text) && !matches!(w.text.as_str(), "—" | "―"))
    })
}

/// The item opened by line `l` (marker first).
fn opened(l: &Line) -> Option<Open> {
    let m = l.words.first()?;
    Some(Open {
        marker: m.text.clone(),
        x: m.bbox.left,
        text_x: l.words.get(1)?.bbox.left,
    })
}

/// Splits a block into list items, text of the item open before it, and a trailing
/// paragraph. A block that opens with a marker starts an item; otherwise its first lines
/// are [`PartKind::Text`] of `open`.
///
/// A new item starts at a line whose first word continues the marker sequence, at the
/// marker's x. A paragraph starts at a line that comes back left of the item's text
/// column (hanging indent: continuation lines sit at the text x in every list of the
/// corpus, 13 multi-line items over 4 producers and 2 third-party PDFs), has no marker,
/// and follows a visibly short line (the item ended). Everything after it is paragraph.
pub fn split(b: &Block, open: Option<&Open>) -> Vec<Part> {
    let n = b.lines.len();
    let starts = starts_with_marker(b);
    let first_kind = if starts {
        PartKind::Item
    } else if open.is_some() {
        PartKind::Text
    } else {
        PartKind::Paragraph
    };
    let mut parts = vec![Part {
        lines: 0..n,
        kind: first_kind,
    }];
    let state = if starts {
        b.lines.first().and_then(opened)
    } else {
        open.cloned()
    };
    let Some(mut cur) = state else {
        return parts;
    };
    let right = b
        .lines
        .iter()
        .map(|l| l.bbox.right)
        .fold(f32::NEG_INFINITY, f32::max);
    for k in 1..n {
        let line = &b.lines[k];
        let prev = &b.lines[k - 1];
        let tol = ALIGN_TOL * line.size.max(b.size);
        let left = line.bbox.left;
        let mut cut = |kind| {
            if let Some(last) = parts.last_mut() {
                last.lines.end = k;
            }
            parts.push(Part { lines: k..n, kind });
        };
        if (left - cur.x).abs() <= tol && next_marker(&cur.marker, line) {
            cut(PartKind::Item);
            if let Some(o) = opened(line) {
                cur = o;
            }
            continue;
        }
        let back = left < cur.text_x - tol;
        let short = prev.bbox.right < right - SHORT_LINE * b.size;
        let marked = line.words.first().is_some_and(|w| is_marker(&w.text));
        if back && short && !marked {
            cut(PartKind::Paragraph);
            break;
        }
    }
    parts
}

/// The item open after the block's parts, when its last part is an item or its text.
pub fn open_after(b: &Block, parts: &[Part], open: Option<&Open>) -> Option<Open> {
    let last = parts.last()?;
    match last.kind {
        PartKind::Paragraph => None,
        PartKind::Text => open.cloned(),
        PartKind::Item => b.lines.get(last.lines.start).and_then(opened),
    }
}

/// The last enumerator seen at the start of a line, in reading order across blocks and
/// pages: its text and x.
#[derive(Clone, Debug, Default)]
pub struct Enumerator(Option<(String, f32)>);

/// Splits a glued enumerator off its word (`10.Detectar` → `10.` `Detectar`) at the start
/// of a line, when the previous enumerator at the start of a line (in this block, an
/// earlier one, or the previous page: rich-text LibreOffice puts `10.Remover` at the top
/// of page 6 after item 9) is the number before it, at the same x. Only a numbering that
/// continues is trusted, so `3.5` or `1.Introduction` elsewhere stay as they are.
pub fn split_glued_enumerators(page: &mut Page, last: &mut Enumerator) {
    let chars = page.chars.clone();
    for line in page.blocks.iter_mut().flat_map(|b| b.lines.iter_mut()) {
        let Some(w) = line.words.first() else {
            continue;
        };
        if number(&w.text).is_some() && line.words.len() >= 2 {
            last.0 = Some((w.text.clone(), w.bbox.left));
            continue;
        }
        let Some((prev, x)) = last.0.as_ref() else {
            continue;
        };
        if (w.bbox.left - x).abs() > ALIGN_TOL * line.size {
            continue;
        }
        let Some((a, close)) = number(prev) else {
            continue;
        };
        let want = format!("{}{close}", a + 1);
        let rest_starts_letter = w
            .text
            .strip_prefix(want.as_str())
            .and_then(|r| r.chars().next())
            .is_some_and(char::is_alphabetic);
        if !rest_starts_letter {
            continue;
        }
        if let Some((m, t)) = split_word(w, want.chars().count(), &chars) {
            last.0 = Some((want, m.bbox.left));
            line.words.splice(0..1, [m, t]);
        }
    }
}

/// Splits `w` after its first `n` chars, with the boxes of its chars. None when the word's
/// chars do not spell its text one to one (ligatures split by extraction, ActualText).
fn split_word(w: &Word, n: usize, chars: &[Char]) -> Option<(Word, Word)> {
    let cs = chars.get(w.chars.clone())?;
    let text: String = cs.iter().map(|c| c.ch).collect();
    if text != w.text || cs.len() <= n {
        return None;
    }
    let union = |cs: &[Char]| cs.iter().skip(1).fold(cs[0].bbox, |r, c| r.union(&c.bbox));
    let (a, b) = cs.split_at(n);
    let at = w.chars.start + n;
    let head = Word {
        text: a.iter().map(|c| c.ch).collect(),
        bbox: union(a),
        len: a.len(),
        chars: w.chars.start..at,
        ..w.clone()
    };
    let tail = Word {
        text: b.iter().map(|c| c.ch).collect(),
        bbox: union(b),
        len: b.len(),
        chars: at..w.chars.end,
        glued: false,
        ..w.clone()
    };
    Some((head, tail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Rect, Style};

    fn word(t: &str, x: f32, base: f32) -> Word {
        let w = 5.0 * t.chars().count() as f32;
        Word {
            text: t.to_string(),
            bbox: Rect {
                left: x,
                top: base - 8.0,
                right: x + w,
                bottom: base + 2.0,
            },
            baseline: base,
            size: 10.0,
            font: "F".to_string(),
            style: Style::default(),
            glued: false,
            len: t.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A line from `(text, x)` words.
    fn line(ws: &[(&str, f32)], base: f32) -> Line {
        let words: Vec<Word> = ws.iter().map(|(t, x)| word(t, *x, base)).collect();
        let bbox = words
            .iter()
            .skip(1)
            .fold(words[0].bbox, |r, w| r.union(&w.bbox));
        Line {
            words,
            bbox,
            baseline: base,
            size: 10.0,
            style: Style::default(),
        }
    }

    fn block(lines: Vec<Line>) -> Block {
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

    #[test]
    fn paragraph_after_an_item_is_split_off() {
        // arXiv 2509.09931 p. 1: a short item line, then a paragraph at the marker's x.
        let b = block(vec![
            line(&[("•", 61.0), ("Maximum", 79.0), ("MMAC", 200.0)], 100.0),
            line(&[("Numerous", 61.0), ("teachers", 260.0)], 111.5),
            line(&[("have", 61.0), ("these", 260.0)], 123.0),
        ]);
        assert_eq!(
            split(&b, None),
            vec![
                Part {
                    lines: 0..1,
                    kind: PartKind::Item
                },
                Part {
                    lines: 1..3,
                    kind: PartKind::Paragraph
                },
            ]
        );
    }

    #[test]
    fn hanging_continuation_and_full_lines_stay_in_the_item() {
        // Continuation at the text x.
        let b = block(vec![
            line(&[("•", 61.0), ("Long", 79.0), ("item", 200.0)], 100.0),
            line(&[("goes", 79.0), ("on", 260.0)], 111.5),
        ]);
        assert_eq!(split(&b, None).len(), 1);
        // Wrapped under the marker, but the line before is full: the item goes on.
        let b = block(vec![
            line(&[("1.", 61.0), ("Long", 79.0), ("item", 260.0)], 100.0),
            line(&[("goes", 61.0), ("on", 100.0)], 111.5),
        ]);
        assert_eq!(split(&b, None).len(), 1);
    }

    #[test]
    fn sequential_markers_start_new_items() {
        let b = block(vec![
            line(&[("9.", 42.0), ("Remover", 57.0)], 100.0),
            line(&[("10.", 42.0), ("Detectar", 57.0)], 114.0),
            line(&[("12.", 42.0), ("Pular", 57.0)], 128.0),
        ]);
        let parts = split(&b, None);
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[1].lines, 1..3);
    }
}
