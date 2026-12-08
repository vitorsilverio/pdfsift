//! Grouping heuristics: characters → words → lines → blocks.
//!
//! Pure functions over our own types (no PDFium), so they are unit-tested with
//! synthetic characters. Every tolerance is relative to the font size and documented
//! with the observation that motivated it (docs/achados/004-agrupamento-linhas-blocos.md).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use super::columns::{self, Region};
use super::furniture;
use super::{Block, Char, Line, Page, Rect, Style, TagCell, Word, frame, math, turned};

// ---------------------------------------------------------------- words

/// A horizontal gap larger than this fraction of the font size splits a word even
/// without a space character. Kerning and rounding gaps seen in the corpus stay below
/// 0.05 em (LaTeX `p`→`d` in "pdfsift": 0.5 pt at 17 pt; Chrome `Intr`|`odução`, two
/// text objects, overlap by 0.4 pt at 24 pt), while the narrowest word space is about
/// 0.25 em (Chrome: 3.0 pt at 12 pt). LaTeX emits no space characters at all; PDFium
/// synthesizes them, so this is only a safety net for spaces PDFium does not infer.
pub const WORD_GAP: f32 = 0.15;

/// A character whose left edge is this far (in em) to the LEFT of the previous
/// character's left edge starts a new word: the stream jumped back (new line, new
/// column, out-of-order text). Measured from the previous LEFT edge, not its right
/// edge, because PDFium decomposes ligatures into characters that all carry the
/// ligature's box (LaTeX `ﬁ` → `f` 211.1..216.8 and `i` 211.1..216.8), which looks like
/// a 0.57 em overlap from the right edge.
pub const BACKTRACK: f32 = 0.1;

/// Two characters whose baselines differ by more than this fraction of the (smaller)
/// font size are not in the same word. Within a line the baseline is exact in all
/// four producers; a superscript moves it by ~0.4 em (Chrome footnote mark: 5 pt at
/// 12 pt; LaTeX: 3.5 pt at 10 pt).
pub const BASELINE_TOL: f32 = 0.15;

/// Above this many baseline clusters in one region, superscripts and subscripts are not
/// merged into their lines: the pass compares every pair. Real pages have at most a
/// few hundred lines per region; a page of rotated or scattered glyphs (one baseline
/// per char, 38 000 in a fuzzed file) made it hang (achado 035).
const MAX_SCRIPT_CLUSTERS: usize = 4000;

/// Font sizes within this relative difference count as the same size.
pub const SIZE_TOL: f32 = 0.05;

/// Splits characters (in PDFium text order) into words.
///
/// Word boundaries: any whitespace (real or PDFium-generated), a gap wider than
/// [`WORD_GAP`], a jump back, or a baseline change. A change of font, size or style
/// without a gap also ends the word, but the next one is marked `glued`, so the text
/// is rebuilt without an invented space (`negrito` + `,`).
///
/// PDFium-generated spaces are trusted as word breaks: PDFium inserts them from the
/// same kind of gap analysis, and LaTeX output has no other spaces. Generated
/// `\r\n` are just separators; lines are rebuilt geometrically afterwards.
#[cfg(test)]
pub fn words(chars: &[Char]) -> Vec<Word> {
    words_with_hints(chars).0
}

/// [`words`], plus one [`furniture::Hint`] per word: [`furniture::Hint::Pagination`]
/// when every char of the word is inside a pagination artifact (achado 009).
pub fn words_with_hints(chars: &[Char]) -> (Vec<Word>, Vec<furniture::Hint>) {
    let hint = |all_pagination: bool| {
        if all_pagination {
            furniture::Hint::Pagination
        } else {
            furniture::Hint::None
        }
    };
    let is_pagination = |c: &Char| c.source.artifact.as_ref().is_some_and(|a| a.pagination);
    let mut hints = Vec::new();
    let mut pagination = false;
    let mut out: Vec<Word> = Vec::new();
    let mut cur: Option<Word> = None;
    let mut space_pending = true;
    let mut last_left = f32::NEG_INFINITY;
    for (i, c) in chars.iter().enumerate() {
        if c.ch.is_whitespace() || c.ch.is_control() || c.ch == '\u{FFFE}' {
            if let Some(w) = cur.take() {
                out.push(w);
                hints.push(hint(pagination));
            }
            space_pending = true;
            continue;
        }
        // Turned glyphs read along another axis: grouping them with upright ones by x
        // gaps would scatter their letters through the page (achado 037).
        if c.size <= 0.0 || c.bbox.width() < 0.0 || c.direction != frame::Direction::Upright {
            continue;
        }
        if let Some(mut w) = cur.take() {
            let size = w.size.min(c.size);
            let gap = c.bbox.left - w.bbox.right;
            let same_base = (c.baseline - w.baseline).abs() <= BASELINE_TOL * size;
            let adjacent = gap <= WORD_GAP * size && c.bbox.left >= last_left - BACKTRACK * size;
            let same_font = c.font == w.font && c.style == w.style && same_size(c.size, w.size);
            last_left = c.bbox.left;
            if same_base && adjacent && same_font {
                if w.figure != c.source.figure {
                    w.figure = None;
                }
                w.text.push(c.ch);
                w.bbox = w.bbox.union(&c.bbox);
                w.len += 1;
                w.chars.end = i + 1;
                pagination &= is_pagination(c);
                cur = Some(w);
                continue;
            }
            // Different font right next to the previous word: no space between them.
            space_pending = !(same_base && adjacent);
            out.push(w);
            hints.push(hint(pagination));
        }
        pagination = is_pagination(c);
        cur = Some(Word {
            text: c.ch.to_string(),
            bbox: c.bbox,
            baseline: c.baseline,
            size: c.size,
            font: c.font.clone(),
            style: c.style,
            glued: !space_pending && !out.is_empty(),
            len: 1,
            chars: i..i + 1,
            figure: c.source.figure,
            flat: false,
        });
        space_pending = false;
        last_left = c.bbox.left;
    }
    if let Some(w) = cur {
        out.push(w);
        hints.push(hint(pagination));
    }
    // A run of glyphs without Unicode (U+FFFD each) is a leader drawn with an unmapped
    // dot glyph (GPO Economic Indicators: `2015 ��������������������  18,295.0`). It
    // says nothing and costs a token per glyph. A lone one stays: an unknown letter
    // inside a word is still worth flagging.
    let keep: Vec<bool> = out
        .iter()
        .map(|w| w.len < UNMAPPED_LEADER || w.text.chars().any(|c| c != '\u{FFFD}'))
        .collect();
    if keep.contains(&false) {
        // A word glued to a dropped leader is not glued to the word before it.
        for i in 1..out.len() {
            if !keep[i - 1] {
                out[i].glued = false;
            }
        }
        let mut k = keep.iter();
        out.retain(|_| *k.next().unwrap_or(&true));
        let mut k = keep.iter();
        hints.retain(|_| *k.next().unwrap_or(&true));
    }
    (out, hints)
}

/// Shortest run of U+FFFD taken as a leader and dropped.
const UNMAPPED_LEADER: usize = 2;

fn same_size(a: f32, b: f32) -> bool {
    (a - b).abs() <= SIZE_TOL * a.max(b)
}

// ---------------------------------------------------------------- lines

/// The "core" of a word is the band from `baseline - CORE * size` to the baseline
/// (roughly x-height to cap-height). Loose boxes are too tall to compare lines:
/// PDFium's loose box is 1.41 em high (LaTeX 10 pt: 14.1 pt) while lines are 1.2 em
/// apart, so loose boxes of consecutive lines overlap. Cores of consecutive lines never
/// overlap as long as the leading is at least `CORE` em.
pub const CORE: f32 = 0.6;

/// A smaller-font group of words is a superscript/subscript of a line when its core
/// overlaps the line's core by at least this fraction of its own core height.
/// LaTeX footnote mark (7 pt, 3.5 pt above a 10 pt baseline): 2.5 / 4.2 ≈ 0.6;
/// Chrome (10 pt, 5 pt above a 12 pt baseline): 2.2 / 6 ≈ 0.37.
pub const SCRIPT_OVERLAP: f32 = 0.3;

/// A word group is only a script candidate if its size is at most this fraction of the
/// line's size (LaTeX 7/10, Chrome 10/12 ≈ 0.83).
pub const SCRIPT_MAX_RATIO: f32 = 0.9;

/// Words on the same baseline separated by more than this many em are put in
/// different lines: they belong to different columns or table cells. Observed:
/// justified prose stretches word spaces to at most 0.60 em (a LaTeX line) and a list
/// marker sits 0.46–0.59 em before its text, while table columns are at least 1.00 em
/// apart (Chrome `4|Tipografia`; LaTeX 1.19, Typst 1.09) and running headers/footers
/// 25–40 em.
/// Exception that no threshold can fix: LibreOffice puts a right-aligned number column
/// 0.35 em from the next column (`4 Tipografia`), so those two cells stay together.
pub const LINE_SPLIT_GAP: f32 = 0.9;

/// Same as [`LINE_SPLIT_GAP`] between two monospaced words: code aligns with runs of
/// spaces, and one space is already 0.5–0.6 em (Typst, LibreOffice, Chrome).
pub const LINE_SPLIT_GAP_MONO: f32 = 3.0;

/// A row is a justified prose line, never split at wide gaps, when it spans its whole
/// column (both ends within [`ALIGN_TOL`] of the column's edges), has a line of the
/// same size within [`MAX_LEADING`] above or below (running headers and footers that
/// span the page, `TABELAS … 2`, are isolated), and its largest word gap is at most
/// this factor times its smallest one. Justification stretches every
/// gap of a line by the same amount, so a very loose line keeps uniform gaps, while a
/// table row mixes intra-cell spaces (~0.25 em) with cell gaps (≥ 1 em). Measured on
/// the two-columns corpus (finding 005): the ~50 justified lines whose widest gap
/// exceeds [`LINE_SPLIT_GAP`] (up to 3.7 em in Chrome, which justifies without
/// hyphenating) have ratios of 1.00–1.01, except one LaTeX line with a sentence
/// space (see [`SENTENCE_GAP_RATIO`]); rows that span their region and are not
/// prose measure 4.5 (Typst run-in heading `Resumo`), 41 (Chrome running header) and
/// 66 (a LibreOffice kitchen-sink table row).
pub const JUSTIFIED_RATIO: f32 = 1.5;

/// A gap after sentence punctuation (`.` `!` `?` `:`) may be up to this factor times
/// the line's smallest other gap: TeX without French spacing stretches it more
/// (LaTeX `ções.` → `Sejam`: 1.87 em against 0.81 em, ratio 2.32, finding 005).
pub const SENTENCE_GAP_RATIO: f32 = 3.0;

/// A run-in heading (a bold lead-in, then the paragraph in regular type on the same
/// line) may be followed by a gap up to this many em without splitting the row.
/// Observed: LaTeX `\paragraph` puts a quad after the heading, 2509.23299
/// `Baseline Systems.` → `We` is 1.34 em on a line whose other gaps are 0.59 em; the
/// line is indented 1.50 em, so [`is_justified`] (both ends on the column edges) does
/// not apply. Typst `Resumo` → `Este` (two-columns abstract): 1.33 em. Table cells sit
/// farther apart: 2509.09931 Table 1 `General` → `38.94` 2.8 em, numbers 3.7 em
/// (achado 028).
pub const RUN_IN_MAX_GAP: f32 = 2.0;

/// Groups words into lines: baseline clustering, then superscripts/subscripts merged
/// into the line they decorate, then splitting at very wide horizontal gaps.
/// Lines are returned top to bottom, then left to right. Without a column extent, so
/// justified lines are not recognised (see [`lines_in`]); kept for tests.
#[cfg(test)]
pub fn lines(words: Vec<Word>) -> Vec<Line> {
    lines_in(words, None)
}

/// [`lines`] for the words of one region (a column or a full-width band) whose
/// horizontal extent is `column` (left, right): rows that are justified across the
/// whole column are not split at their wide gaps (see [`JUSTIFIED_RATIO`]).
pub fn lines_in(words: Vec<Word>, column: Option<(f32, f32)>) -> Vec<Line> {
    // (stream index, word): the index tells whether two words were consecutive in the
    // content stream, which is what makes `glued` meaningful after sorting by x.
    let mut items: Vec<(usize, Word)> = words.into_iter().enumerate().collect();
    items.sort_by(|a, b| {
        cmp_f32(a.1.baseline, b.1.baseline)
            .then(cmp_f32(a.1.bbox.left, b.1.bbox.left))
            .then(a.0.cmp(&b.0))
    });

    // 1. Baseline clusters.
    let mut clusters: Vec<Vec<(usize, Word)>> = Vec::new();
    for it in items {
        if let Some(c) = clusters.last_mut() {
            let ref_base = c[0].1.baseline;
            let size = c[0].1.size.min(it.1.size);
            if (it.1.baseline - ref_base).abs() <= BASELINE_TOL * size {
                c.push(it);
                continue;
            }
        }
        clusters.push(vec![it]);
    }

    // 2. Merge script clusters into the line they decorate. Pairwise, so skipped on a
    // page region with more than MAX_SCRIPT_CLUSTERS baselines (achado 035). Metrics are
    // cached and refreshed only for the cluster that grew: recomputing them for every
    // pair made this O(clusters × words).
    let mut merged = vec![false; clusters.len()];
    let script_pass = clusters.len() <= MAX_SCRIPT_CLUSTERS;
    let mut metrics: Vec<_> = if script_pass {
        clusters.iter().map(|c| cluster_metrics(c)).collect()
    } else {
        Vec::new()
    };
    for i in 0..metrics.len() {
        let (size_i, core_i, extent_i) = metrics[i];
        let mut best: Option<(usize, f32)> = None;
        for (j, &(size_j, core_j, extent_j)) in metrics.iter().enumerate() {
            if i == j || merged[j] {
                continue;
            }
            if size_i > SCRIPT_MAX_RATIO * size_j {
                continue;
            }
            let overlap = (core_i.1.min(core_j.1) - core_i.0.max(core_j.0)).max(0.0);
            let near = extent_i.0 <= extent_j.1 + size_j && extent_i.1 >= extent_j.0 - size_j;
            if near
                && overlap >= SCRIPT_OVERLAP * (core_i.1 - core_i.0)
                && best.is_none_or(|(_, o)| overlap > o)
            {
                best = Some((j, overlap));
            }
        }
        if let Some((j, _)) = best {
            let moved = std::mem::take(&mut clusters[i]);
            clusters[j].extend(moved);
            metrics[j] = cluster_metrics(&clusters[j]);
            merged[i] = true;
        }
    }

    // Baseline and size of every (merged) row, to tell a justified line inside a
    // paragraph from an isolated running header or footer that also spans the column.
    // Sorted by baseline, so each row only looks at the rows within MAX_LEADING of it
    // (a scan of every row was quadratic: achado 035). Rows with a NaN baseline can
    // never be a neighbour and are left out.
    let mut rows: Vec<(f32, f32)> = clusters
        .iter()
        .filter(|c| !c.is_empty())
        .map(|c| {
            let (size, core, _) = cluster_metrics(c);
            (core.1, size)
        })
        .filter(|(b, _)| !b.is_nan())
        .collect();
    rows.sort_by(|a, b| cmp_f32(a.0, b.0));

    // 3. Sort each line left to right, split at wide gaps, build `Line`s.
    let mut out = Vec::new();
    for mut c in clusters.into_iter().filter(|c| !c.is_empty()) {
        c.sort_by(|a, b| cmp_f32(a.1.bbox.left, b.1.bbox.left).then(a.0.cmp(&b.0)));
        let size = dominant_size(c.iter().map(|(_, w)| (w.size, w.len)));
        let base = cluster_metrics(&c).1.1;
        let reach = MAX_LEADING * size;
        let from = rows.partition_point(|&(b, _)| b < base - reach);
        let to = rows.partition_point(|&(b, _)| b <= base + reach);
        let has_neighbour = rows[from..to.max(from)].iter().any(|&(b, sz)| {
            let step = (b - base).abs();
            same_size(sz, size) && step > BASELINE_TOL * size && step <= MAX_LEADING * size
        });
        let justified = has_neighbour && column.is_some_and(|col| is_justified(&c, col, size));
        let run_in = if has_neighbour && !justified {
            column.and_then(|col| run_in_gap(&c, col, size))
        } else {
            None
        };
        let mut part: Vec<Word> = Vec::new();
        let mut prev_seq: Option<usize> = None;
        let mut split_once = false;
        for (k, (seq, mut w)) in c.into_iter().enumerate() {
            if let Some(last) = part.last() {
                let gap = w.bbox.left - last.bbox.right;
                let limit = if w.style.mono && last.style.mono {
                    LINE_SPLIT_GAP_MONO
                } else {
                    LINE_SPLIT_GAP
                };
                // A lone leading marker keeps its text even across a wide gap
                // (LibreOffice footnote: `1` then 0.91 em then `Notas`).
                // Only at the very start of the row: a number starting a later cell
                // (`4 Tipografia`) must still be split from the cell before it.
                let lone_marker = !split_once && part.len() == 1 && is_marker_or_number(&last.text);
                if gap > limit * size && !lone_marker && !justified && run_in != Some(k) {
                    out.push(make_line(std::mem::take(&mut part)));
                    prev_seq = None;
                    split_once = true;
                }
            }
            // `glued` is only trusted when the two words were consecutive in the stream.
            if prev_seq.is_none_or(|p| p + 1 != seq) {
                w.glued = match part.last() {
                    Some(last) => w.bbox.left - last.bbox.right <= WORD_GAP * size,
                    None => false,
                };
            }
            if part.is_empty() {
                w.glued = false;
            }
            prev_seq = Some(seq);
            part.push(w);
        }
        if !part.is_empty() {
            out.push(make_line(part));
        }
    }
    out.sort_by(|a, b| cmp_f32(a.baseline, b.baseline).then(cmp_f32(a.bbox.left, b.bbox.left)));
    out
}

/// See [`JUSTIFIED_RATIO`]. `c` is sorted left to right.
fn is_justified(c: &[(usize, Word)], (left, right): (f32, f32), size: f32) -> bool {
    let (Some(first), Some(last)) = (c.first(), c.last()) else {
        return false;
    };
    if c.iter().any(|(_, w)| w.style.mono) {
        return false;
    }
    let tol = ALIGN_TOL * size;
    if (first.1.bbox.left - left).abs() > tol || (right - last.1.bbox.right).abs() > tol {
        return false;
    }
    // Word gaps only: kerning seams and style changes without a space are not gaps.
    // (gap, follows sentence punctuation)
    let gaps: Vec<(f32, bool)> = c
        .windows(2)
        .map(|p| {
            let end = p[0].1.text.chars().last();
            let sentence = matches!(end, Some('.' | '!' | '?' | ':'));
            (p[1].1.bbox.left - p[0].1.bbox.right, sentence)
        })
        .filter(|(g, _)| *g > WORD_GAP * size)
        .collect();
    let plain = gaps.iter().filter(|g| !g.1).map(|g| g.0);
    let min = plain.clone().fold(f32::INFINITY, f32::min);
    let max = plain.fold(f32::NEG_INFINITY, f32::max);
    let sentence_max = gaps
        .iter()
        .filter(|g| g.1)
        .map(|g| g.0)
        .fold(f32::NEG_INFINITY, f32::max);
    min.is_finite() && max <= JUSTIFIED_RATIO * min && sentence_max <= SENTENCE_GAP_RATIO * min
}

/// Index (in `c`, sorted left to right) of the first word after a run-in heading
/// whose gap must not split the row, see [`RUN_IN_MAX_GAP`]. Every condition is
/// required, so table rows stay split (header rows are bold through, label cells are
/// followed by more cells):
/// - the row starts at the column's left edge or within a first-line indent
///   ([`MAX_FIRST_INDENT`]) and ends at its right edge (a full prose line);
/// - the lead-in is everything before the row's first gap wider than
///   [`LINE_SPLIT_GAP`], and every word of it with a letter is bold;
/// - the first word after the gap is not bold, and the rest of the row has no gap
///   wider than [`LINE_SPLIT_GAP`] (one run of prose, not more cells);
/// - the gap itself is at most [`RUN_IN_MAX_GAP`].
///
/// No punctuation is required: Typst sets `Resumo` without a period.
fn run_in_gap(c: &[(usize, Word)], (left, right): (f32, f32), size: f32) -> Option<usize> {
    let (first, last) = (&c.first()?.1, &c.last()?.1);
    let tol = ALIGN_TOL * size;
    let indent = first.bbox.left - left;
    if indent < -tol || indent > MAX_FIRST_INDENT * size || (right - last.bbox.right).abs() > tol {
        return None;
    }
    if c.iter().any(|(_, w)| w.style.mono) {
        return None;
    }
    // The first gap wider than LINE_SPLIT_GAP: the only one that may be exempted.
    let k =
        (1..c.len()).find(|&i| c[i].1.bbox.left - c[i - 1].1.bbox.right > LINE_SPLIT_GAP * size)?;
    let gap = c[k].1.bbox.left - c[k - 1].1.bbox.right;
    if gap > RUN_IN_MAX_GAP * size {
        return None;
    }
    let lead = &c[..k];
    let bold_lead = lead
        .iter()
        .filter(|(_, w)| w.text.chars().any(char::is_alphabetic))
        .all(|(_, w)| w.style.bold)
        && lead
            .iter()
            .any(|(_, w)| w.text.chars().any(char::is_alphabetic));
    let rest = &c[k..];
    let rest_prose = !rest[0].1.style.bold
        && rest
            .windows(2)
            .all(|p| p[1].1.bbox.left - p[0].1.bbox.right <= LINE_SPLIT_GAP * size);
    (bold_lead && rest_prose).then_some(k)
}

fn is_marker_or_number(t: &str) -> bool {
    is_marker(t) || (t.chars().count() <= 3 && t.chars().all(|c| c.is_ascii_digit()))
}

/// Text that is drawn with vector paths instead of glyphs: Chrome draws list bullets as
/// small filled discs (3.8 × 3.8 pt), circles (5.6 × 5.6 pt) and squares, so they
/// never appear in the character stream. A small, roughly square path sitting on a
/// line's core, just left of its first word, becomes a synthetic `•` word.
pub const PATH_MARKER_MAX: f32 = 0.6;
/// Minimum side of a path marker, in em (excludes dots and hairlines).
pub const PATH_MARKER_MIN: f32 = 0.15;
/// Maximum distance from the marker's right edge to the line's first word, in em
/// (Chrome: 8.6 pt at 12 pt ≈ 0.7 em).
pub const PATH_MARKER_GAP: f32 = 1.5;

/// Prepends a synthetic `•` word to every line that a vector bullet (from `marks`,
/// candidate path bounding boxes) sits in front of. Lines are re-sorted.
pub fn attach_path_markers(lines: &mut [Line], marks: &[Rect]) {
    for m in marks {
        let (w, h) = (m.width(), m.height());
        let target = lines.iter_mut().find(|l| {
            let size = l.size;
            let core = Rect::new(
                l.bbox.left,
                l.baseline - CORE * size,
                l.bbox.right,
                l.baseline,
            );
            let square = w <= PATH_MARKER_MAX * size
                && h <= PATH_MARKER_MAX * size
                && w >= PATH_MARKER_MIN * size
                && h >= PATH_MARKER_MIN * size
                && w <= 1.5 * h
                && h <= 1.5 * w;
            let mid = (m.top + m.bottom) / 2.0;
            let gap = l.bbox.left - m.right;
            square
                && mid >= core.top
                && mid <= core.bottom
                && gap >= 0.0
                && gap <= PATH_MARKER_GAP * size
                && !starts_with_marker(l)
        });
        if let Some(l) = target {
            if let Some(w) = l.words.first_mut() {
                w.glued = false;
            }
            l.words.insert(
                0,
                Word {
                    text: "•".into(),
                    bbox: *m,
                    baseline: l.baseline,
                    size: l.size,
                    font: String::from("(vector path)"),
                    style: Style::default(),
                    glued: false,
                    len: 1,
                    // Drawn, not text: no chars.
                    chars: 0..0,
                    figure: None,
                    flat: false,
                },
            );
            l.bbox = l.bbox.union(m);
        }
    }
}

/// (dominant size, core band (top, bottom), horizontal extent (left, right)).
fn cluster_metrics(c: &[(usize, Word)]) -> (f32, (f32, f32), (f32, f32)) {
    let size = dominant_size(c.iter().map(|(_, w)| (w.size, w.len)));
    let base = c
        .iter()
        .find(|(_, w)| same_size(w.size, size))
        .map_or(0.0, |(_, w)| w.baseline);
    let left = c
        .iter()
        .map(|(_, w)| w.bbox.left)
        .fold(f32::INFINITY, f32::min);
    let right = c
        .iter()
        .map(|(_, w)| w.bbox.right)
        .fold(f32::NEG_INFINITY, f32::max);
    (size, (base - CORE * size, base), (left, right))
}

fn make_line(words: Vec<Word>) -> Line {
    let size = dominant_size(words.iter().map(|w| (w.size, w.len)));
    let baseline = words
        .iter()
        .find(|w| same_size(w.size, size))
        .map_or(0.0, |w| w.baseline);
    let style = majority_style(words.iter().map(|w| (w.style, w.len)));
    let bbox = union_all(words.iter().map(|w| w.bbox));
    Line {
        words,
        bbox,
        baseline,
        size,
        style,
    }
}

// ---------------------------------------------------------------- blocks

/// Maximum baseline-to-baseline step (in em) between two lines of a block.
/// Observed leading inside blocks: LaTeX 1.20, Typst 1.31 (code 1.41), LibreOffice
/// 1.15, Chrome 1.12 (code 1.25). Paragraph-to-paragraph steps are 1.79 or more in
/// every producer; table rows step 1.50 (Chrome) and 1.75 (Typst), so those rows end
/// up as separate blocks while LaTeX/LibreOffice rows (1.20/1.15) stay together.
pub const MAX_LEADING: f32 = 1.45;

/// Once a block has two lines its own leading is known; a later line may be at most
/// this factor farther. Chrome grows a line box that holds a superscript: 1.12 em
/// becomes 1.40 em (factor 1.25) for the line with the footnote mark.
pub const LEADING_GROWTH: f32 = 1.3;

/// Lefts (or centers) within this many em count as aligned.
pub const ALIGN_TOL: f32 = 0.5;

/// A first line may be indented by up to this many em relative to the continuation
/// lines (paragraph first-line indent, typically 1–2 em). Google Docs' 0.5 in indent
/// is 36.1 pt measured, which at 12 pt is 3.01 em (finding 049: a 3.0 limit cut the
/// paragraph after its first line); Word's 0.5 in at 11 pt is 3.3 em.
pub const MAX_FIRST_INDENT: f32 = 3.5;

// ---------------------------------------------------------------- leading

/// The narrowest word space (em): 0.17–0.25 in every producer (achados 002, 004).
pub const MIN_WORD_SPACE: f32 = 0.17;

/// Largest line pitch (em) measured from wrapped lines. Word "double" spacing is
/// 2.3–2.44 em (1.15–1.22 em fonts × 2); not seen in the corpus yet.
pub const MAX_WRAP_PITCH: f32 = 2.6;

/// A size needs this many wrapped lines before its pitch is trusted.
pub const MIN_WRAPS: usize = 3;

/// Steps within this many em of the median pitch agree with it; at least half must.
/// Google Docs: the wrapped steps of 1.72 em agree within 0.01 em (achado 039).
pub const PITCH_TOL: f32 = 0.05;

/// A measured pitch allows steps up to this factor above it. Google Docs at 1.5 line
/// spacing: line pitch 1.72 em, paragraph step 2.56 em (1.49×) with its default
/// spacing after; 1.15 leaves room for paragraphs spaced by 0.3 em or more.
pub const PITCH_SLACK: f32 = 1.15;

/// Line pitches of a document measured on wrapped lines (achado 039): the largest step
/// between two lines of a block, per font size. Sizes without a pitch use
/// [`MAX_LEADING`], and a pitch never lowers it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leading {
    /// (size, largest step in em), sizes ascending.
    by_size: Vec<(f32, f32)>,
}

impl Leading {
    /// The largest step (em) between two lines of `size` in one block.
    pub fn max_step(&self, size: f32) -> f32 {
        self.by_size
            .iter()
            .find(|(s, _)| same_size(*s, size))
            .map_or(MAX_LEADING, |&(_, l)| l.max(MAX_LEADING))
    }

    /// The largest step (em) of any size.
    fn widest(&self) -> f32 {
        self.by_size
            .iter()
            .map(|&(_, l)| l)
            .fold(MAX_LEADING, f32::max)
    }

    /// Pitches from the steps (size, step in em) of wrapped lines.
    pub fn from_wraps(mut steps: Vec<(f32, f32)>) -> Self {
        steps.retain(|(s, e)| s.is_finite() && *s > 0.0 && e.is_finite());
        steps.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut by_size = Vec::new();
        let mut i = 0;
        while i < steps.len() {
            let size = steps[i].0;
            let mut j = i;
            while j < steps.len() && same_size(size, steps[j].0) {
                j += 1;
            }
            let mut es: Vec<f32> = steps[i..j].iter().map(|&(_, e)| e).collect();
            es.sort_by(f32::total_cmp);
            let median = es[es.len() / 2];
            let agree = es
                .iter()
                .filter(|e| (*e - median).abs() <= PITCH_TOL)
                .count();
            if es.len() >= MIN_WRAPS && 2 * agree >= es.len() {
                let limit = median * PITCH_SLACK;
                if limit > MAX_LEADING {
                    by_size.push((size, limit));
                }
            }
            i = j;
        }
        Leading { by_size }
    }
}

/// Steps (size, step in em) between the lines of `lines` (one region whose text ends at
/// `right`) where the upper line visibly wrapped: the lower line's first word would not
/// fit after it (the upper line plus a word space plus that word passes `right`). A
/// paragraph's last line is short, so the step to the next paragraph rarely counts.
/// Both lines have the same size, are not monospace, the lower one is no list item and
/// starts where the upper one starts (or at most `MAX_FIRST_INDENT` left of it: a
/// first-line indent; or under the upper item's text: a hanging indent).
pub fn wrap_steps(lines: &[Line], right: f32, out: &mut Vec<(f32, f32)>) {
    let mut order: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].baseline.is_finite() && lines[i].size > 0.0)
        .collect();
    order.sort_by(|&a, &b| lines[a].baseline.total_cmp(&lines[b].baseline));
    for (k, &ia) in order.iter().enumerate() {
        let a = &lines[ia];
        let size = a.size;
        // The next line below that overlaps it horizontally.
        let Some(b) = order[k + 1..]
            .iter()
            .map(|&ib| &lines[ib])
            .filter(|b| b.baseline - a.baseline > BASELINE_TOL * size)
            .find(|b| b.bbox.h_overlap(&a.bbox) > 0.0)
        else {
            continue;
        };
        let step = (b.baseline - a.baseline) / size;
        if !same_size(a.size, b.size)
            || a.style.mono
            || b.style.mono
            || starts_with_marker(b)
            || step > MAX_WRAP_PITCH
        {
            continue;
        }
        let tol = ALIGN_TOL * size;
        let (al, bl) = (a.bbox.left, b.bbox.left);
        let under_text = starts_with_marker(a)
            && a.words
                .get(1)
                .is_some_and(|w| (w.bbox.left - bl).abs() <= tol);
        let starts = (bl <= al + tol && bl >= al - MAX_FIRST_INDENT * size) || under_text;
        let Some(first) = b.words.first() else {
            continue;
        };
        let wrapped = a.bbox.right + MIN_WORD_SPACE * size + first.bbox.width() > right;
        if starts && wrapped {
            out.push((size, step));
        }
    }
}

/// Groups lines into blocks. A line joins the block whose last line is just above it
/// when the vertical step, alignment and typography are all compatible; a line that
/// starts with a list marker always starts a new block (one block per list item).
pub fn blocks(lines: Vec<Line>) -> Vec<Block> {
    blocks_with(lines, &Leading::default())
}

/// [`blocks`] with the document's measured line pitches (achado 039).
pub fn blocks_with(lines: Vec<Line>, leading: &Leading) -> Vec<Block> {
    let mut groups: Vec<Vec<Line>> = Vec::new();
    // Per group: the union of its line boxes, and where it sits in `by_base`.
    let mut bboxes: Vec<Rect> = Vec::new();
    // Open groups by the baseline of their last line, so a line only looks at the
    // groups it could join (achado 035: scanning every group was quadratic, 3 s for a
    // fuzzed page of 38 000 one-glyph lines). Groups whose last baseline is not finite
    // are always candidates.
    let mut by_base: BTreeSet<(i32, usize)> = BTreeSet::new();
    let mut odd: BTreeSet<usize> = BTreeSet::new();
    let index = |by_base: &mut BTreeSet<(i32, usize)>, odd: &mut BTreeSet<usize>, b: f32, i| {
        if b.is_finite() {
            by_base.insert((order_key(b), i));
        } else {
            odd.insert(i);
        }
    };
    for line in lines {
        // `joins` needs the same size (within SIZE_TOL) and a step of at most
        // MAX_LEADING × the larger size, so only groups whose last line is at most
        // `reach` above can be joined; when the closest group is farther, no group is
        // joined either way. A size that is not positive never joins.
        let candidates: Vec<usize> = if !(line.size > 0.0 && line.size.is_finite()) {
            Vec::new()
        } else if !line.baseline.is_finite() {
            (0..groups.len()).collect()
        } else {
            let reach = leading.widest() * line.size / (1.0 - SIZE_TOL) * 1.01;
            let lo = order_key(line.baseline - reach);
            let hi = order_key(line.baseline);
            let mut c: Vec<usize> = by_base
                .range((lo, 0)..(hi, usize::MAX))
                .map(|&(_, i)| i)
                .chain(odd.iter().copied())
                .collect();
            c.sort_unstable();
            c
        };
        // The open block whose last line is the closest one above and horizontally
        // overlapping this line.
        let mut best: Option<(usize, f32)> = None;
        for i in candidates {
            let Some(prev) = groups[i].last() else {
                continue;
            };
            let step = line.baseline - prev.baseline;
            if step <= 0.0 {
                continue;
            }
            if bboxes[i].h_overlap(&line.bbox) <= 0.0 {
                continue;
            }
            if best.is_none_or(|(_, s)| step < s) {
                best = Some((i, step));
            }
        }
        match best {
            Some((i, _)) if joins(&groups[i], &line, leading) => {
                let old = groups[i].last().map_or(f32::NAN, |l| l.baseline);
                if old.is_finite() {
                    by_base.remove(&(order_key(old), i));
                } else {
                    odd.remove(&i);
                }
                index(&mut by_base, &mut odd, line.baseline, i);
                bboxes[i] = bboxes[i].union(&line.bbox);
                groups[i].push(line);
            }
            _ => {
                index(&mut by_base, &mut odd, line.baseline, groups.len());
                bboxes.push(line.bbox);
                groups.push(vec![line]);
            }
        }
    }
    groups.into_iter().map(make_block).collect()
}

/// An integer with the order of [`f32::total_cmp`], for ordered maps keyed by floats.
fn order_key(f: f32) -> i32 {
    let b = f.to_bits() as i32;
    b ^ (((b >> 31) as u32) >> 1) as i32
}

/// Every word with a letter is bold. A bold heading line is bold through; a paragraph
/// that opens with a run-in heading has a mostly bold first line that goes on in regular
/// type (`Reasoning Recent studies…` in `LinBiolinumTBO`, 2502.12447; `ABSTRACT` and
/// `Baseline Systems.` in `NimbusRomNo9L-Medi`, 2509.23299), and must not be cut from
/// its paragraph (achado 022). The majority style split them once those fonts were
/// read as bold.
fn all_bold(l: &Line) -> bool {
    let mut letters = l
        .words
        .iter()
        .filter(|w| w.text.chars().any(char::is_alphabetic))
        .peekable();
    letters.peek().is_some() && letters.all(|w| w.style.bold)
}

/// Whether `line` continues the block made of `g` (non-empty).
fn joins(g: &[Line], line: &Line, leading: &Leading) -> bool {
    let (Some(first), Some(prev)) = (g.first(), g.last()) else {
        return false;
    };
    let size = prev.size.max(line.size);
    // A paragraph whose size changes mid-line: the line goes on in the previous line's
    // size (Google Docs, achado 039: the first two words at 12 pt, the rest of the line
    // at 11 pt), or the previous line already ended in this line's size.
    let continues_size = line
        .words
        .first()
        .is_some_and(|w| same_size(w.size, prev.size))
        || prev
            .words
            .last()
            .is_some_and(|w| same_size(w.size, line.size));
    if !(same_size(prev.size, line.size) || continues_size) || all_bold(first) != all_bold(line) {
        return false;
    }
    if first.style.mono != line.style.mono {
        return false;
    }
    if starts_with_marker(line) {
        return false;
    }
    let step = line.baseline - prev.baseline;
    let max_leading = leading.max_step(prev.size).max(leading.max_step(line.size));
    let max_step = if g.len() >= 2 {
        let lead = g[1].baseline - g[0].baseline;
        (lead * LEADING_GROWTH).min(max_leading * size)
    } else {
        max_leading * size
    };
    if step > max_step {
        return false;
    }
    let tol = ALIGN_TOL * size;
    let aligned = |a: f32, b: f32| (a - b).abs() <= tol;
    let left = line.bbox.left;
    // Code keeps its indentation: any line starting at or right of the block's left.
    if first.style.mono && line.style.mono && left >= first.bbox.left - tol {
        return true;
    }
    if aligned(left, prev.bbox.left) || aligned(line.bbox.center_x(), prev.bbox.center_x()) {
        return true;
    }
    if g.len() == 1 {
        // First-line indent: continuation lines start further left.
        if left < prev.bbox.left && prev.bbox.left - left <= MAX_FIRST_INDENT * size {
            return true;
        }
        // Hanging indent (list items, footnotes): continuation aligned with the
        // second word of the first line (LibreOffice footnote `1 Notas…`, text at 86.3).
        let second = prev.words.get(1).map(|w| w.bbox.left);
        if second.is_some_and(|x| aligned(left, x) && x - prev.bbox.left <= MAX_FIRST_INDENT * size)
        {
            return true;
        }
    }
    false
}

/// Whether the line's first word looks like a list marker: a bullet glyph or an
/// enumerator (`1.`, `2)`, `a)`, `(iv)`). Glyphs seen in the corpus: `• – ∗` (LaTeX),
/// `• ‣ –` (Typst), `•` (LibreOffice, OpenSymbol) — docs/achados/001, finding 5.
/// The marker must be followed by more text on the same line.
pub fn starts_with_marker(line: &Line) -> bool {
    line.words.len() >= 2 && line.words.first().is_some_and(|w| is_marker(&w.text))
}

pub fn is_marker(t: &str) -> bool {
    const BULLETS: &[&str] = &[
        "•", "◦", "▪", "▫", "‣", "⁃", "–", "—", "-", "∗", "*", "·", "■", "□", "●", "○", "►", "▸",
        "➢", "✓",
        // Symbol-font bullet mapped to the Private Use Area (Word/Wingdings exports).
        "\u{F0B7}",
    ];
    if BULLETS.contains(&t) {
        return true;
    }
    let (body, close) = match t.char_indices().last() {
        Some((i, c @ ('.' | ')'))) => (&t[..i], c),
        _ => return false,
    };
    let body = if close == ')' {
        body.strip_prefix('(').unwrap_or(body)
    } else {
        body
    };
    let n = body.chars().count();
    if n == 0 {
        return false;
    }
    let digits = n <= 3 && body.chars().all(|c| c.is_ascii_digit());
    let letter = n == 1 && body.chars().all(|c| c.is_ascii_alphabetic());
    let roman = n <= 5 && body.chars().all(|c| "ivxlc".contains(c));
    digits || letter || roman
}

fn make_block(lines: Vec<Line>) -> Block {
    let size = dominant_size(
        lines
            .iter()
            .flat_map(|l| l.words.iter().map(|w| (w.size, w.len))),
    );
    let style = majority_style(
        lines
            .iter()
            .flat_map(|l| l.words.iter().map(|w| (w.style, w.len))),
    );
    let bbox = union_all(lines.iter().map(|l| l.bbox));
    Block {
        lines,
        bbox,
        size,
        style,
        region: 0,
    }
}

// ---------------------------------------------------------------- pipeline

/// The blocks of [`layout_from_chars`] (for tests).
#[cfg(test)]
pub fn blocks_from_chars(chars: &[Char], path_marks: &[Rect]) -> Vec<Block> {
    layout_from_chars(chars, path_marks).1
}

/// Full layout grouping for one page taken alone (for tests): no furniture removal.
#[cfg(test)]
pub fn layout_from_chars(chars: &[Char], path_marks: &[Rect]) -> (Vec<Region>, Vec<Block>) {
    layout_from_words(words(chars), path_marks, &[])
}

/// Layout grouping of one page's (body) words: regions (column detection,
/// [`columns::split`]) → lines → blocks. Words are split into regions before lines
/// are formed, so no line or block crosses a gutter. `path_marks` are bounding boxes
/// of small vector paths that may be list bullets (see [`attach_path_markers`]);
/// `rules` are thin horizontal vector lines (table rules, achado 012).
/// Returns the regions and the blocks, both in reading order; each block's `region`
/// indexes the first vector. One page alone (for tests): [`layout_document`] measures
/// the line pitch over the whole document.
#[cfg(test)]
pub fn layout_from_words(
    ws: Vec<Word>,
    path_marks: &[Rect],
    rules: &[Rect],
) -> (Vec<Region>, Vec<Block>) {
    let lines = region_lines(ws, path_marks, rules);
    let mut steps = Vec::new();
    for (region, ls) in &lines {
        wrap_steps(ls, region.rect.right, &mut steps);
    }
    region_blocks(lines, &Leading::from_wraps(steps))
}

/// Regions in reading order with their lines (the first half of
/// [`layout_from_words`]).
fn region_lines(ws: Vec<Word>, path_marks: &[Rect], rules: &[Rect]) -> Vec<(Region, Vec<Line>)> {
    columns::split(ws, rules)
        .into_iter()
        .map(|(region, ws)| {
            let mut ls = lines_in(ws, Some((region.rect.left, region.rect.right)));
            // A vector bullet only attaches to a line just right of it, so it cannot be
            // claimed by a line of another column.
            attach_path_markers(&mut ls, path_marks);
            (region, ls)
        })
        .collect()
}

/// The blocks of each region (the second half of [`layout_from_words`]).
fn region_blocks(lines: Vec<(Region, Vec<Line>)>, leading: &Leading) -> (Vec<Region>, Vec<Block>) {
    let mut regions = Vec::new();
    let mut out = Vec::new();
    for (i, (region, ls)) in lines.into_iter().enumerate() {
        out.extend(blocks_with(ls, leading).into_iter().map(|mut b| {
            b.region = i;
            b
        }));
        regions.push(region);
    }
    (regions, out)
}

/// What extraction produces for one page.
#[derive(Clone, Debug, Default)]
pub struct PagePrimitives {
    pub width: f32,
    pub height: f32,
    /// The display frame the positions are in (achado 037); None: upright, at the origin.
    pub frame: Option<frame::Frame>,
    pub chars: Vec<Char>,
    pub path_marks: Vec<Rect>,
    /// Thin horizontal vector lines ([`super::extract::page_rules`]).
    pub rules: Vec<Rect>,
    /// Cells of the structure tree's tables, empty ones included (achado 043).
    pub tag_cells: Vec<TagCell>,
}

/// Layout of a whole document: characters → words per page; page furniture
/// (running headers, footers, page numbers) is detected across pages
/// ([`furniture::detect`]) and taken out **before** column detection, so it cannot
/// shape the columns (finding 005, finding 7; finding 008); the remaining words go
/// through [`layout_from_words`]. Furniture is kept in [`Page::furniture`] as blocks
/// for inspection. Page numbers are the 1-based positions in `pages`.
///
/// Turned text (achado 037) is laid flat first ([`turned::lay_flat`]); runs in a margin or at
/// an odd angle become furniture ([`furniture::Reason::Turned`]) and never reach furniture
/// detection or the columns.
pub fn layout_document(mut pages: Vec<PagePrimitives>) -> Vec<Page> {
    let mut page_turned: Vec<Vec<Word>> = Vec::with_capacity(pages.len());
    let (page_words, page_hints): (Vec<Vec<Word>>, Vec<Vec<furniture::Hint>>) = pages
        .iter_mut()
        .map(|p| {
            let mut margin = vec![false; p.chars.len()];
            let mut flat = vec![false; p.chars.len()];
            for r in &turned::lay_flat(&mut p.chars) {
                for &i in &r.chars {
                    if let Some(f) = flat.get_mut(i) {
                        *f = true;
                    }
                    if let Some(m) = margin.get_mut(i).filter(|_| r.margin) {
                        *m = true;
                    }
                }
            }
            let (ws, hs) = words_with_hints(&p.chars);
            let mut kept = (Vec::new(), Vec::new());
            let mut aside = Vec::new();
            for (mut w, h) in ws.into_iter().zip(hs) {
                w.flat = flat.get(w.chars.start).copied().unwrap_or(false);
                if margin.get(w.chars.start).copied().unwrap_or(false) {
                    aside.push(w);
                } else {
                    kept.0.push(w);
                    kept.1.push(h);
                }
            }
            page_turned.push(aside);
            kept
        })
        .unzip();
    let inputs: Vec<furniture::PageWords> = pages
        .iter()
        .zip(page_words.iter().zip(&page_hints))
        .enumerate()
        .map(|(i, (p, (ws, hs)))| furniture::PageWords {
            number: i + 1,
            width: p.width,
            words: ws,
            hints: hs,
        })
        .collect();
    let flags = furniture::detect(&inputs);
    // Regions and lines page by page; the line pitches of the whole document from its
    // wrapped lines (achado 039: one page may hold too few); then the blocks.
    let staged: Vec<_> = pages
        .into_iter()
        .zip(page_words)
        .zip(flags)
        .zip(page_turned)
        .map(|(((p, ws), fl), aside)| {
            let mut body = Vec::new();
            // Furniture words grouped by reason, so each block carries one reason.
            let mut furn: Vec<(furniture::Reason, Vec<Word>)> = Vec::new();
            if !aside.is_empty() {
                furn.push((furniture::Reason::Turned, aside));
            }
            for (w, r) in ws.into_iter().zip(fl) {
                match r {
                    None => body.push(w),
                    Some(r) => match furn.iter_mut().find(|(k, _)| *k == r) {
                        Some((_, v)) => v.push(w),
                        None => furn.push((r, vec![w])),
                    },
                }
            }
            furn.sort_by_key(|(r, _)| *r);
            let lines = region_lines(body, &p.path_marks, &p.rules);
            (p, furn, lines)
        })
        .collect();
    let mut steps = Vec::new();
    for (_, _, lines) in &staged {
        for (region, ls) in lines {
            wrap_steps(ls, region.rect.right, &mut steps);
        }
    }
    let leading = Leading::from_wraps(steps);
    staged
        .into_iter()
        .enumerate()
        .map(|(i, (p, furn, lines))| {
            let (regions, blocks_) = region_blocks(lines, &leading);
            let mut furniture: Vec<furniture::Furniture> = furn
                .into_iter()
                .flat_map(|(reason, ws)| {
                    blocks(lines_in(ws, None))
                        .into_iter()
                        .map(move |block| furniture::Furniture { block, reason })
                })
                .collect();
            furniture.sort_by(|a, b| {
                cmp_f32(a.block.bbox.top, b.block.bbox.top)
                    .then(cmp_f32(a.block.bbox.left, b.block.bbox.left))
            });
            let mut page = Page {
                number: i + 1,
                width: p.width,
                height: p.height,
                frame: p
                    .frame
                    .unwrap_or_else(|| frame::Frame::upright(p.width, p.height)),
                regions,
                blocks: blocks_,
                furniture,
                chars: p.chars,
                rules: p.rules,
                tag_cells: p.tag_cells,
            };
            math::linear_fractions(&mut page);
            page
        })
        .collect()
}

// ---------------------------------------------------------------- helpers

fn cmp_f32(a: f32, b: f32) -> Ordering {
    a.total_cmp(&b)
}

fn union_all(mut it: impl Iterator<Item = Rect>) -> Rect {
    let first = it.next().unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0));
    it.fold(first, |acc, r| acc.union(&r))
}

/// The size carrying the most characters (sizes bucketed to 0.1 pt; ties → larger).
fn dominant_size(it: impl Iterator<Item = (f32, usize)>) -> f32 {
    // A map, not a scanned list: a hostile line with thousands of distinct sizes made
    // the scan quadratic (achado 035). The tie-break on the key keeps the result
    // independent of the order.
    let mut buckets: BTreeMap<i64, usize> = BTreeMap::new();
    for (s, n) in it {
        *buckets.entry((s * 10.0).round() as i64).or_default() += n;
    }
    buckets
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)))
        .map_or(0.0, |(k, _)| k as f32 / 10.0)
}

/// Each flag is set when more than half of the characters have it. Per-flag majority
/// rather than the most common combination: a LaTeX line with bold, italic and
/// bold-italic spans has 33 regular chars against 38 bold ones split over two
/// combinations.
fn majority_style(it: impl Iterator<Item = (Style, usize)>) -> Style {
    let (mut total, mut b, mut i, mut m) = (0, 0, 0, 0);
    for (s, n) in it {
        total += n;
        b += if s.bold { n } else { 0 };
        i += if s.italic { n } else { 0 };
        m += if s.mono { n } else { 0 };
    }
    Style {
        bold: 2 * b > total,
        italic: 2 * i > total,
        mono: 2 * m > total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::CharKind;

    const REGULAR: Style = Style {
        bold: false,
        italic: false,
        mono: false,
    };
    const BOLD: Style = Style {
        bold: true,
        italic: false,
        mono: false,
    };
    const MONO: Style = Style {
        bold: false,
        italic: false,
        mono: true,
    };

    /// Synthetic text run: every glyph advances 0.5 em; a space is a PDFium-generated
    /// zero-width character followed by a 0.25 em gap (as in the LaTeX output).
    fn run(text: &str, x: f32, base: f32, size: f32, style: Style) -> Vec<Char> {
        let font = match (style.bold, style.mono) {
            (_, true) => "Mono",
            (true, _) => "Serif-Bold",
            _ => "Serif",
        };
        let mut out = Vec::new();
        let mut x = x;
        for ch in text.chars() {
            if ch == ' ' {
                out.push(Char {
                    ch,
                    bbox: Rect::new(x, base, x, base),
                    ink: None,
                    baseline: base,
                    size,
                    font: font.into(),
                    style,
                    generated: true,
                    kind: CharKind::Text,
                    source: Default::default(),
                    direction: Default::default(),
                });
                x += 0.25 * size;
                continue;
            }
            let w = 0.5 * size;
            out.push(Char {
                ch,
                bbox: Rect::new(x, base - 0.9 * size, x + w, base + 0.25 * size),
                ink: None,
                baseline: base,
                size,
                font: font.into(),
                style,
                generated: false,
                kind: CharKind::Text,
                source: Default::default(),
                direction: Default::default(),
            });
            x += w;
        }
        out
    }

    fn texts(blocks: &[Block]) -> Vec<String> {
        blocks
            .iter()
            .map(|b| {
                let ls: Vec<String> = b.lines.iter().map(Line::text).collect();
                ls.join(" / ")
            })
            .collect()
    }

    fn group(chars: &[Char]) -> Vec<String> {
        texts(&blocks_from_chars(chars, &[]))
    }

    #[test]
    fn spaces_and_gaps_split_words() {
        let mut c = run("ab cd", 0.0, 100.0, 10.0, REGULAR);
        // No space character, but a 0.3 em gap after "cd" (ends at 22.5): new word.
        c.extend(run("ef", 25.5, 100.0, 10.0, REGULAR));
        let w: Vec<String> = words(&c).into_iter().map(|w| w.text).collect();
        assert_eq!(w, ["ab", "cd", "ef"]);
    }

    #[test]
    fn split_text_objects_without_gap_are_one_word() {
        // Chrome: "Intr" and "odução" are separate text objects that touch.
        let mut c = run("Intr", 90.0, 200.0, 24.0, BOLD);
        c.extend(run("odução", 90.0 + 4.0 * 12.0 - 0.4, 200.0, 24.0, BOLD));
        let w = words(&c);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].text, "Introdução");
    }

    #[test]
    fn decomposed_ligature_sharing_one_box_stays_in_the_word() {
        // LaTeX "fi": PDFium gives `f` and `i` the same (ligature) box.
        let mut c = run("e", 0.0, 100.0, 10.0, REGULAR);
        let lig = Rect::new(5.0, 91.0, 10.7, 102.5);
        for ch in ['f', 'i'] {
            let mut x = c[0].clone();
            x.ch = ch;
            x.bbox = lig;
            c.push(x);
        }
        c.extend(run("ca", 10.7, 100.0, 10.0, REGULAR));
        let w = words(&c);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].text, "efica");
    }

    #[test]
    fn jump_back_starts_a_new_word() {
        let mut c = run("abc", 50.0, 100.0, 10.0, REGULAR);
        c.extend(run("de", 0.0, 100.0, 10.0, REGULAR));
        assert_eq!(words(&c).len(), 2);
    }

    #[test]
    fn style_change_without_space_is_glued() {
        let mut c = run("negrito", 0.0, 100.0, 10.0, BOLD);
        c.extend(run(", fim", 35.0, 100.0, 10.0, REGULAR));
        let ls = lines(words(&c));
        assert_eq!(ls.len(), 1);
        assert_eq!(ls[0].text(), "negrito, fim");
        assert!(ls[0].words[1].glued);
    }

    #[test]
    fn superscript_stays_on_its_line() {
        // LaTeX footnote mark: 7 pt, 3.5 pt above a 10 pt baseline.
        let mut c = run("frase.", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("1", 30.5, 96.5, 7.0, REGULAR));
        c.extend(run("Linha seguinte", 0.0, 112.0, 10.0, REGULAR));
        let ls = lines(words(&c));
        assert_eq!(ls.len(), 2);
        assert_eq!(ls[0].text(), "frase. 1");
        assert_eq!(ls[0].baseline, 100.0);
        assert_eq!(ls[0].size, 10.0);
    }

    #[test]
    fn wide_gap_splits_a_row_into_cells() {
        let mut c = run("LaTeX", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("LuaTeX", 60.0, 100.0, 10.0, REGULAR));
        let ls = lines(words(&c));
        let t: Vec<String> = ls.iter().map(Line::text).collect();
        assert_eq!(t, ["LaTeX", "LuaTeX"]);
    }

    #[test]
    fn lone_leading_number_keeps_its_text() {
        // LibreOffice footnote: "1", 0.91 em, then the note text.
        let mut c = run("1", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("Notas", 14.1, 100.0, 10.0, REGULAR));
        assert_eq!(lines(words(&c)).len(), 1);
        // But a number that starts a later cell is split from the cell before it.
        let mut c = run("LuaTeX", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("4", 50.0, 100.0, 10.0, REGULAR));
        c.extend(run("Tipografia", 65.0, 100.0, 10.0, REGULAR));
        assert_eq!(lines(words(&c)).len(), 3);
    }

    #[test]
    fn monospace_runs_of_spaces_do_not_split() {
        let mut c = run("let", 0.0, 100.0, 10.0, MONO);
        // Two spaces of 0.6 em each, like aligned code (1.2 em gap).
        c.extend(run("=", 27.0, 100.0, 10.0, MONO));
        assert_eq!(lines(words(&c)).len(), 1);
        // The same gap between proportional words is a cell boundary.
        let mut c = run("let", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("=", 27.0, 100.0, 10.0, REGULAR));
        assert_eq!(lines(words(&c)).len(), 2);
    }

    #[test]
    fn paragraph_lines_form_one_block_and_a_gap_separates_paragraphs() {
        let mut c = Vec::new();
        c.extend(run("primeira linha", 0.0, 100.0, 10.0, REGULAR));
        c.extend(run("segunda linha", 0.0, 112.0, 10.0, REGULAR));
        c.extend(run("fim", 0.0, 124.0, 10.0, REGULAR));
        // 1.8 em: new paragraph.
        c.extend(run("outro", 0.0, 142.0, 10.0, REGULAR));
        assert_eq!(group(&c), ["primeira linha / segunda linha / fim", "outro"]);
    }

    #[test]
    fn heading_is_its_own_block_even_with_tight_spacing() {
        let mut c = run("Título", 0.0, 100.0, 14.0, BOLD);
        c.extend(run("corpo do texto", 0.0, 114.0, 10.0, REGULAR));
        assert_eq!(group(&c), ["Título", "corpo do texto"]);
        // Same size, bold: still separate.
        let mut c = run("Subtítulo", 0.0, 100.0, 10.0, BOLD);
        c.extend(run("corpo do texto", 0.0, 112.0, 10.0, REGULAR));
        assert_eq!(group(&c), ["Subtítulo", "corpo do texto"]);
    }

    #[test]
    fn list_items_are_separate_blocks_with_hanging_continuation() {
        let mut c = Vec::new();
        c.extend(run("• primeiro", 10.0, 100.0, 10.0, REGULAR));
        c.extend(run("• segundo item", 10.0, 112.0, 10.0, REGULAR));
        // Continuation aligned with the text after the marker (x = 10 + 5 + 2.5).
        c.extend(run("continua", 17.5, 124.0, 10.0, REGULAR));
        c.extend(run("1. terceiro", 10.0, 136.0, 10.0, REGULAR));
        assert_eq!(
            group(&c),
            ["• primeiro", "• segundo item / continua", "1. terceiro"]
        );
    }

    #[test]
    fn first_line_indent_and_code_indentation() {
        let mut c = run("recuado", 15.0, 100.0, 10.0, REGULAR);
        c.extend(run("continua", 0.0, 112.0, 10.0, REGULAR));
        assert_eq!(group(&c), ["recuado / continua"]);

        let mut c = run("fn main() {", 0.0, 100.0, 10.0, MONO);
        c.extend(run("let x = 1;", 20.0, 112.0, 10.0, MONO));
        c.extend(run("}", 0.0, 124.0, 10.0, MONO));
        assert_eq!(group(&c), ["fn main() { / let x = 1; / }"]);
    }

    #[test]
    fn different_alignment_breaks_the_block() {
        let mut c = run("parágrafo um", 0.0, 100.0, 10.0, REGULAR);
        c.extend(run("citação recuada", 40.0, 112.0, 10.0, REGULAR));
        c.extend(run("continua", 40.0, 124.0, 10.0, REGULAR));
        assert_eq!(group(&c), ["parágrafo um", "citação recuada / continua"]);
    }

    #[test]
    fn vector_bullet_becomes_a_marker() {
        // Chrome: list bullets are 3.8 pt filled paths, not glyphs.
        let mut c = run("primeiro", 20.0, 100.0, 12.0, REGULAR);
        c.extend(run("segundo", 20.0, 113.5, 12.0, REGULAR));
        let marks = [
            Rect::new(8.0, 94.0, 11.8, 97.8),
            Rect::new(8.0, 107.5, 11.8, 111.3),
        ];
        let b = blocks_from_chars(&c, &marks);
        assert_eq!(texts(&b), ["• primeiro", "• segundo"]);
        // A hairline (table rule) is not a bullet.
        let b = blocks_from_chars(&c, &[Rect::new(8.0, 96.0, 18.0, 96.8)]);
        assert_eq!(texts(&b), ["primeiro / segundo"]);
    }

    #[test]
    fn markers() {
        for m in [
            "•", "–", "∗", "‣", "1.", "12)", "a)", "(iv)", "iii.", "\u{F0B7}",
        ] {
            assert!(is_marker(m), "{m}");
        }
        for m in ["1", "abc.", "1234.", "texto", ")", "."] {
            assert!(!is_marker(m), "{m}");
        }
    }

    #[test]
    fn dominant_size_and_majority_style() {
        assert_eq!(
            dominant_size([(10.0, 50), (7.0, 1), (14.0, 3)].into_iter()),
            10.0
        );
        let bold_italic = Style {
            italic: true,
            ..BOLD
        };
        // The LaTeX line with bold, italic and bold-italic spans (finding 004).
        let s = majority_style([(REGULAR, 33), (BOLD, 16), (bold_italic, 22)].into_iter());
        assert!(s.bold && !s.italic);
    }

    #[test]
    fn loose_justified_line_in_a_column_is_not_split() {
        // Chrome justifies without hyphenating: "hifenização é um recurso de" with
        // equal gaps of 1.0 em in a 16 em column, between two normal lines.
        // Words end at 155 (0.5 em per glyph); the column is [0, 155].
        let mut c = run("linha anterior", 0.0, 100.0, 10.0, REGULAR);
        for (i, w) in ["hifenização", "é", "um", "recurso", "de"]
            .iter()
            .enumerate()
        {
            let x = [0.0, 65.0, 80.0, 100.0, 145.0][i];
            c.extend(run(w, x, 112.0, 10.0, REGULAR));
        }
        c.extend(run("linha seguinte", 0.0, 124.0, 10.0, REGULAR));
        let ws = words(&c);
        let ls = lines_in(ws.clone(), Some((0.0, 155.0)));
        assert_eq!(
            ls.len(),
            3,
            "{:?}",
            ls.iter().map(Line::text).collect::<Vec<_>>()
        );
        assert_eq!(ls[1].text(), "hifenização é um recurso de");
        // Without the column extent the old behaviour stays: split at > 0.9 em.
        assert_eq!(lines(ws).len(), 7);
    }

    #[test]
    fn running_header_spanning_the_column_is_still_split() {
        // LaTeX: `TABELAS` left and the page number right, 40 em apart, isolated.
        let mut c = run("TABELAS", 0.0, 20.0, 10.0, REGULAR);
        c.extend(run("2", 395.0, 20.0, 10.0, REGULAR));
        c.extend(run("corpo do texto", 0.0, 60.0, 10.0, REGULAR));
        let ls = lines_in(words(&c), Some((0.0, 400.0)));
        assert_eq!(ls.len(), 3);
    }

    #[test]
    fn table_row_with_uneven_gaps_is_still_split() {
        // Cells `LaTeX LuaTeX` | `4` | `Tipografia clássica`, spanning the column,
        // between other rows: gaps of 0.25 em inside cells, ≥ 1 em between them.
        let mut c = Vec::new();
        for base in [100.0, 112.0, 124.0] {
            c.extend(run("LaTeX LuaTeX", 0.0, base, 10.0, REGULAR));
            c.extend(run("4", 80.0, base, 10.0, REGULAR));
            c.extend(run("Tipografia clássica", 100.0, base, 10.0, REGULAR));
        }
        let ls = lines_in(words(&c), Some((0.0, 197.5)));
        assert_eq!(ls.len(), 9);
    }

    /// A paragraph whose first line, indented by `indent`, is `lead` (bold) then
    /// `rest` (regular) after a gap of `gap` em, ending at the column's right edge
    /// when `full`; two regular lines follow. Returns the lines' texts.
    fn run_in(lead: &str, rest: &str, gap: f32, full: bool) -> Vec<String> {
        let size = 10.0;
        let indent = 15.0;
        let mut c = run(lead, indent, 100.0, size, BOLD);
        let lead_end = c.last().map_or(indent, |ch| ch.bbox.right);
        let rest_x = lead_end + gap * size;
        let mut r = run(rest, rest_x, 100.0, size, REGULAR);
        let row_end = r.last().map_or(rest_x, |ch| ch.bbox.right);
        let right = if full { row_end } else { row_end + 40.0 };
        c.append(&mut r);
        c.extend(run("linha seguinte do mesmo", 0.0, 112.0, size, REGULAR));
        c.extend(run("parágrafo", 0.0, 124.0, size, REGULAR));
        lines_in(words(&c), Some((0.0, right)))
            .iter()
            .map(Line::text)
            .collect()
    }

    #[test]
    fn run_in_heading_after_a_quad_stays_on_its_line() {
        // 2509.23299: `Baseline Systems.` 1.34 em before `We compare`, indented line.
        let ls = run_in("Baseline Systems.", "We compare it", 1.34, true);
        assert_eq!(ls[0], "Baseline Systems. We compare it");
        assert_eq!(ls.len(), 3);
        // Typst `Resumo`: no punctuation, 1.33 em.
        let ls = run_in("Resumo", "Este documento", 1.33, true);
        assert_eq!(ls[0], "Resumo Este documento");
        // The whole paragraph is one block.
        let mut c = run("Baseline Systems.", 15.0, 100.0, 10.0, BOLD);
        c.extend(run("We compare it", 110.9, 100.0, 10.0, REGULAR));
        c.extend(run("linha seguinte do mesmo", 0.0, 112.0, 10.0, REGULAR));
        let b = blocks(lines_in(words(&c), Some((0.0, 170.9))));
        assert_eq!(
            texts(&b),
            ["Baseline Systems. We compare it / linha seguinte do mesmo"]
        );
    }

    #[test]
    fn rows_that_are_not_run_in_headings_are_still_split() {
        // Ragged line (USGS caption `Figure 1.` → text): the row does not reach the
        // column's right edge.
        assert_eq!(run_in("Figure 1.", "The 2024 network", 1.0, false).len(), 4);
        // Bold label cell followed by more cells (a gap > 0.9 em in the rest).
        assert_eq!(run_in("Total", "12      34", 1.3, true).len(), 5);
        // Header row: bold through (uneven gaps, so not a justified line either).
        let mut c = run("Nome", 0.0, 100.0, 10.0, BOLD);
        c.extend(run("Valor total", 33.0, 100.0, 10.0, BOLD));
        c.extend(run("linha", 0.0, 112.0, 10.0, REGULAR));
        assert_eq!(lines_in(words(&c), Some((0.0, 85.5))).len(), 3);
        // Gap wider than a quad: table cells (2509.09931 Table 1: 2.8 em).
        assert_eq!(run_in("General", "38.94 rest", 2.8, true).len(), 4);
        // Regular lead-in: not a run-in heading.
        let mut c = run("Resumo", 15.0, 100.0, 10.0, REGULAR);
        c.extend(run("Este documento", 58.3, 100.0, 10.0, REGULAR));
        c.extend(run("linha", 0.0, 112.0, 10.0, REGULAR));
        assert_eq!(lines_in(words(&c), Some((0.0, 125.8))).len(), 3);
    }

    #[test]
    fn two_columns_from_chars_never_share_a_line_or_block() {
        // Two 15 em columns (the left run is 152.5 pt wide), 0.8 em gutter (LaTeX
        // A5), 8 rows on shared baselines: every line stops at the gutter, and
        // column 1 is read before column 2.
        let left = "alfa beta gama delta épsilon zeta";
        let right = "um dois três quatro cinco seis";
        let mut c = Vec::new();
        for r in 0..8 {
            let base = 100.0 + r as f32 * 12.0;
            c.extend(run(left, 0.0, base, 10.0, REGULAR));
            c.extend(run(right, 160.5, base, 10.0, REGULAR));
        }
        let (regions, bs) = layout_from_chars(&c, &[]);
        assert_eq!(regions.len(), 2);
        assert_eq!(bs.len(), 2);
        assert_eq!((bs[0].region, bs[1].region), (0, 1));
        assert!(bs[0].bbox.right <= 152.5 && bs[1].bbox.left >= 160.5);
        assert!(bs[0].lines.iter().all(|l| l.text() == left));
    }

    #[test]
    fn running_head_is_removed_before_the_column_split() {
        // LaTeX pages 2-3 of two-columns (finding 005, finding 7): a running title
        // over column 1 and the page number over column 2, 3.5 em above the text.
        // Without stage 5 they would open the two column regions.
        let left = "alfa beta gama delta épsilon zeta";
        let right = "um dois três quatro cinco seis";
        let pages: Vec<PagePrimitives> = ["PALAVRAS COMPOSTAS", "CONCLUSÃO"]
            .iter()
            .enumerate()
            .map(|(i, head)| {
                let mut c = run(head, 0.0, 65.0, 10.0, REGULAR);
                c.extend(run(&format!("{}", i + 2), 300.0, 65.0, 10.0, REGULAR));
                for r in 0..8 {
                    let base = 100.0 + r as f32 * 12.0;
                    c.extend(run(left, 0.0, base, 10.0, REGULAR));
                    c.extend(run(right, 160.5, base, 10.0, REGULAR));
                }
                PagePrimitives {
                    width: 320.0,
                    height: 400.0,
                    chars: c,
                    ..Default::default()
                }
            })
            .collect();
        for p in layout_document(pages) {
            assert_eq!(p.regions.len(), 2);
            assert_eq!(p.blocks.len(), 2);
            assert!(
                p.blocks
                    .iter()
                    .all(|b| b.lines[0].text() != "PALAVRAS COMPOSTAS")
            );
            assert!(p.regions.iter().all(|r| r.rect.top > 90.0));
            let f: Vec<(String, furniture::Reason)> = p
                .furniture
                .iter()
                .map(|f| (f.block.lines[0].text(), f.reason))
                .collect();
            assert_eq!(f.len(), 2, "{f:?}");
            assert_eq!(f[1].1, furniture::Reason::Repeated);
            assert_eq!(f[0].1, furniture::Reason::SharedRow);
        }
    }

    #[test]
    fn garbage_input_does_not_panic() {
        let mut c = run("ok", 0.0, 100.0, 10.0, REGULAR);
        let mut bad = c[0].clone();
        bad.size = 0.0;
        c.push(bad);
        let mut junk = c[0].clone();
        junk.ch = '\u{FFFE}';
        c.push(junk);
        let _ = blocks_from_chars(&c, &[Rect::new(f32::NAN, 0.0, 1.0, 1.0)]);
        assert!(blocks_from_chars(&[], &[]).is_empty());
    }

    /// Paragraphs of `lines` full lines (ten 4-letter words, 1 em = 12 pt) plus a short
    /// last line, at Google Docs' 1.5 spacing: line pitch 1.72 em, paragraph step 2.56 em
    /// (achado 039).
    fn loose_paragraphs(lines: &[usize]) -> Vec<Char> {
        let size = 12.0;
        let full = ["abcd"; 10].join(" ");
        let mut c = Vec::new();
        let mut base = 100.0;
        for &n in lines {
            for _ in 0..n {
                c.extend(run(&full, 50.0, base, size, REGULAR));
                base += 1.72 * size;
            }
            c.extend(run("fim do texto", 50.0, base, size, REGULAR));
            base += 2.56 * size;
        }
        c
    }

    #[test]
    fn wrapped_lines_measure_a_loose_line_pitch() {
        // 3 + 2 wrapped lines: the pitch is trusted, one block per paragraph.
        let b = group(&loose_paragraphs(&[3, 2]));
        assert_eq!(b.len(), 2, "{b:?}");
        assert!(b[0].ends_with("fim do texto"));
        // Without the measured pitch every line is a block (MAX_LEADING 1.45 em).
        let ls = lines(words(&loose_paragraphs(&[3, 2])));
        assert_eq!(blocks(ls).len(), 7);
    }

    #[test]
    fn too_few_wrapped_lines_keep_the_fixed_leading() {
        // Two wrapped lines are below MIN_WRAPS.
        assert_eq!(group(&loose_paragraphs(&[2])).len(), 3);
    }

    #[test]
    fn leading_needs_agreeing_steps() {
        let l = Leading::from_wraps(vec![(12.0, 1.72), (12.0, 1.72), (12.0, 1.72)]);
        assert!((l.max_step(12.0) - 1.72 * PITCH_SLACK).abs() < 1e-4);
        // Other sizes keep MAX_LEADING; a tight pitch never lowers it.
        assert_eq!(l.max_step(10.0), MAX_LEADING);
        let tight = Leading::from_wraps(vec![(10.0, 1.15); 5]);
        assert_eq!(tight.max_step(10.0), MAX_LEADING);
        // Scattered steps: no pitch.
        let s = Leading::from_wraps(vec![(12.0, 1.5), (12.0, 1.72), (12.0, 2.0), (12.0, 2.3)]);
        assert_eq!(s.max_step(12.0), MAX_LEADING);
    }

    #[test]
    fn a_line_that_goes_on_in_the_previous_size_joins() {
        // First words at 12 pt, the rest of the line at 11 pt: one paragraph.
        let mut c = run("um texto que segue", 50.0, 100.0, 12.0, REGULAR);
        c.extend(run("textos,", 50.0, 115.0, 12.0, REGULAR));
        c.extend(run("que termina menor aqui", 98.0, 115.0, 11.0, REGULAR));
        assert_eq!(group(&c).len(), 1);
        // A smaller line that starts small is another block (a footnote, a caption).
        let mut c = run("um texto que segue", 50.0, 100.0, 12.0, REGULAR);
        c.extend(run("nota menor", 50.0, 113.0, 9.0, REGULAR));
        assert_eq!(group(&c).len(), 2);
    }
}
