//! Page furniture: running headers, footers and page numbers (docs/arquitetura.md,
//! part 2, stage 5; docs/achados/008-cabecalhos-rodapes.md).
//!
//! Runs on the **words of every page of the document**, before column detection.
//! Furniture is a page-level thing (the first and last text rows of the page), and
//! when it stays in the page it shapes the columns: a LaTeX running head that does
//! not cross the gutter lands at the top of column 1 and its page number at the top
//! of column 2 (finding 005, finding 7). Removing it first means the column split, the
//! lines and the blocks never see it, so nothing has to be recomputed.
//!
//! Only the **edge rows** of a page are candidates: the topmost and the bottommost
//! page-wide row (words clustered by baseline, [`columns::rows`]). Each edge row is
//! cut into *segments* at wide gaps (date | title in Chrome's header, running title |
//! page number in LaTeX). A segment is furniture when:
//!
//! - **Repeated** ([`Reason::Repeated`]): an edge segment with the same text after
//!   masking digits (`1/3` ≈ `2/3`), the same size, the same baseline and the same
//!   left, right or centre x (or the mirrored position, for two-sided layouts) exists
//!   on at least half of the pages (and on at least 2).
//! - **Page number** ([`Reason::PageNumber`]): the segment is a lone number (arabic,
//!   roman, `n/N`) whose value minus the page index equals the same offset as a lone
//!   number on an edge row of another page. This catches LaTeX's first page, whose
//!   number is in the footer while the other pages have it in the header.
//!   In a **single-page document** there is nothing to compare with: only a lone `1`
//!   that is alone in its edge row and far from the rest of the text is removed.
//! - **Shared row** ([`Reason::SharedRow`]): the rest of an edge row that already has
//!   a furniture segment. LaTeX's running title changes from page to page
//!   (`PALAVRAS COMPOSTAS`, `CONCLUSÃO`), so text repetition cannot find it; the page
//!   number next to it does.
//! - **Artifact** ([`Reason::Artifact`]): the extraction marked the word as
//!   pagination (see [`Hint`], the extension point for marked content).
//!
//! Every rule except the artifact hint also requires the edge row to be vertically
//! isolated from the rest of the page ([`ISOLATION`]) and not to be a row of the body
//! itself ([`body_rows`], achado 060): in a table with generous row padding every row is
//! isolated, and the first or last one of a page can repeat with other digits. Being conservative here
//! keeps body text: a word is only removed with positive evidence, never because it
//! happens to be at the top of the page (titles on page 1 stay).
//!
//! Pure functions over our own types, unit-tested with synthetic words.

use std::collections::BTreeMap;

use super::columns::{self, Row};
use super::group::SIZE_TOL;
use super::{Block, Word};

/// Two words of an edge row separated by more than this (em of the larger size) are
/// different segments. Chrome's header: date → title ≈ 29 em, LaTeX's running title →
/// page number ≈ 21 em; word spaces are 0.17–0.6 em (finding 002) and justified gaps
/// at most 3.7 em (Chrome, finding 005), but body rows never match anyway. A low
/// value keeps `Page 3 of 10` or `29/11/2026, 08:54` (one space) in one segment.
pub const SEGMENT_GAP: f32 = 2.0;

/// Baselines of repeated furniture differ by less than this (em): every producer of
/// the corpus puts it at exactly the same baseline (Chrome 22.5 / 825.8, LaTeX 17.6,
/// Typst 786.1, LibreOffice 549.8 on every page; differences < 0.1 pt).
pub const POS_TOL: f32 = 0.5;

/// Left, right or centre x of repeated furniture differ by less than this (em). The
/// measured differences are below 0.1 pt; the tolerance only has to absorb a page
/// number gaining a digit (`9` → `10` moves a centred number by ≈ 0.25 em).
pub const X_TOL: f32 = 0.5;

/// Minimum baseline step from an edge row to the nearest other row, in em of the edge
/// row's size. Measured on the furniture rows of the corpus: Chrome 1.96 (8 pt header
/// above a 12 pt list item) to 47; LaTeX 2.89–5.92; LibreOffice 2.32–3.49; Typst
/// 3.01–58. Lines of a paragraph or table are at most 1.45 em apart (`MAX_LEADING`);
/// the guard keeps a repeated table header row (≈ 1.2–1.6 em above its first data row)
/// from looking like a running head.
pub const ISOLATION: f32 = 1.8;

/// Stricter isolation for the single-page rule, in em of the LARGER of the two rows'
/// sizes: lone page numbers measure 2.32 (LibreOffice, number above a 10 pt
/// footnote) to 10.2; the widest steps between body blocks at a page edge are 2.01
/// (LibreOffice caption → paragraph) and 2.02 (LaTeX title → author).
pub const SINGLE_PAGE_ISOLATION: f32 = 2.2;

/// Edge rows chain into a stack (a two-line header, a footer with a notice above its
/// page number) while their baseline step is at most this (em). Google Docs
/// (finding 049): header lines 1.32 em apart, footer lines 1.19 em; body lines are at
/// most `MAX_LEADING` 1.45 em apart, so a chain that reaches `MAX_STACK` rows and is
/// still going is body text and gets no stack. The chosen 1.6 is below `ISOLATION`.
pub const STACK_STEP: f32 = 1.6;

/// Most rows of a header or footer stack.
pub const MAX_STACK: usize = 3;

/// A repeated furniture stack with at least this many words carries content, not a
/// running label (achado 054). Measured on every removed stack of the corpus (45 PDFs):
/// page numbers 1 word, Chrome date/title/file URL 2-8, LaTeX running titles 1-6,
/// journal / volume / copyright lines 3-8, arXiv conference and author lines 9-12
/// (repeated labels), the Zenodo footnote with the DOI 68.
pub const CONTENT_MIN_WORDS: usize = 15;

/// An edge row steps like the body when it is at most this many times farther from the
/// next row than the following rows are from each other. Rows of one table: 1.00 (achado
/// 060); a running head or foot stands apart from the text by more than its own pitch.
pub const PITCH_RATIO: f32 = 1.25;

/// Rows after the edge row that tell the pitch and the columns of the body next to it. A
/// row of a table with wrapped, vertically centred cells is up to 3 baselines.
pub const BODY_ROWS: usize = 6;

/// An edge row with this many segments on columns of the rows next to it is a table row.
/// Two are not enough: a title at the left margin and a page number at the right one line
/// up with any table as wide as the text.
pub const MIN_COLUMNS: usize = 3;

/// Baselines of one table row (cells centred vertically beside a wrapped one) are at most
/// this far apart (em): below the smallest line pitch of the corpus, 1.15 em.
pub const SAME_ROW_STEP: f32 = 1.0;

/// Why a word was taken out of the reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// Marked as pagination by the producer (see [`Hint`]).
    Artifact,
    /// Same masked text at the same place on at least half of the pages.
    Repeated,
    /// A lone number consistent with the page sequence.
    PageNumber,
    /// Shares an isolated edge row with other furniture.
    SharedRow,
    /// Turned text in a page margin, or at an odd angle (the arXiv side stamp, diagonal
    /// watermarks; achado 037). Set by grouping, not by [`detect`].
    Turned,
}

impl Reason {
    /// Label for debug output.
    pub fn label(self) -> &'static str {
        match self {
            Reason::Artifact => "artifact",
            Reason::Repeated => "repeated",
            Reason::PageNumber => "page-number",
            Reason::SharedRow => "shared-row",
            Reason::Turned => "turned",
        }
    }
}

/// A block of page furniture, kept out of the reading order (shown by
/// `pdfsift blocks` for inspection).
#[derive(Clone, Debug, PartialEq)]
pub struct Furniture {
    pub block: Block,
    pub reason: Reason,
}

/// Producer evidence about a word from marked content, filled by extraction.
///
/// **Extension point (finding 007):** Chrome marks its header and footer as
/// `/Artifact <</Type /Pagination /Subtype /Header|/Footer>>`, Typst its footer as
/// `/Artifact <</Type /Pagination …>>`, and tagged LibreOffice uses a bare
/// `/Artifact BMC`. PDFium does not expose name-valued properties yet, and per-char
/// marks are not carried into [`super::Char`]. When they are, extraction should
/// set [`Hint::Pagination`] on words whose content is a `/Pagination` artifact; such
/// words are furniture without any geometric test. A bare `/Artifact` (no
/// properties) can also be decoration, so it should stay [`Hint::None`] until it is
/// measured.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hint {
    #[default]
    None,
    /// The word is inside a `/Pagination` artifact (running header, footer, number).
    Pagination,
}

/// The input for one page.
#[derive(Clone, Copy, Debug)]
pub struct PageWords<'a> {
    /// 1-based page number (its position in the document).
    pub number: usize,
    pub width: f32,
    pub words: &'a [Word],
    /// One hint per word, or empty when the extraction has none.
    pub hints: &'a [Hint],
}

/// An edge-row segment, a candidate for furniture.
#[derive(Clone, Debug)]
struct Segment {
    page: usize,
    /// Index of the edge row on its page (0 = top edge, 1 = bottom edge).
    edge: usize,
    words: Vec<usize>,
    left: f32,
    right: f32,
    baseline: f32,
    size: f32,
    masked: String,
    number: Option<(Numeral, i64)>,
    /// The values of the runs that [`mask`] hides, left to right; `None` for a run too
    /// long to be a page number.
    values: Vec<Option<i64>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Numeral {
    Arabic,
    Roman,
}

/// An edge row of a page with its segments.
struct Edge {
    isolated: bool,
    /// Isolation in em of the larger size of the two rows (single-page rule).
    step_max_em: f32,
    /// The edge row stands alone (no stack of rows around it).
    single: bool,
    baseline: f32,
    size: f32,
    /// The top edge of the page, not the bottom one.
    top: bool,
    /// The rows next to it are as far from each other as it is from them
    /// ([`PITCH_RATIO`]), so its isolation does not set it apart.
    steps_like_body: bool,
    /// Its segments are on the columns of the rows next to it ([`MIN_COLUMNS`]).
    on_columns: bool,
    segments: Vec<usize>,
}

/// Returns, for every page, one entry per word: `Some(reason)` when the word is page
/// furniture. Deterministic; never panics on odd geometry (non-finite words are
/// never furniture).
pub fn detect(pages: &[PageWords]) -> Vec<Vec<Option<Reason>>> {
    let mut out: Vec<Vec<Option<Reason>>> =
        pages.iter().map(|p| vec![None; p.words.len()]).collect();

    let mut segs: Vec<Segment> = Vec::new();
    let mut edges: Vec<Vec<Edge>> = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        let rows = columns::rows(p.words);
        let mut page_edges = Vec::new();
        // Candidate rows: (row, inner row of its stack, row after the stack, stack
        // depth). Isolation is judged at the stack's inner end, so a row of a
        // two-line header is judged by what follows the whole header.
        let mut cands: Vec<(usize, usize, Option<usize>, usize)> = Vec::new();
        let n = rows.len();
        if n == 1 {
            cands.push((0, 0, None, 1));
        } else if (2..=2 * MAX_STACK).contains(&n) {
            cands.push((0, 0, Some(1), 1));
            cands.push((n - 1, n - 1, Some(n - 2), 1));
        } else if n > 2 * MAX_STACK {
            for top in [true, false] {
                let at = |k: usize| if top { k } else { n - 1 - k };
                let linked =
                    |k: usize| step_em(p.words, &rows[at(k)], &rows[at(k + 1)]) <= STACK_STEP;
                let mut depth = 1;
                while depth < MAX_STACK && linked(depth - 1) {
                    depth += 1;
                }
                // A chain still going at the cap is body text, not a stack.
                if depth == MAX_STACK && linked(depth - 1) {
                    depth = 1;
                }
                for k in 0..depth {
                    cands.push((at(k), at(depth - 1), Some(at(depth)), depth));
                }
            }
        }
        for (ri, inner, ni, depth) in cands {
            let row = &rows[ri];
            let (isolated, step_max_em) = match ni.map(|x| &rows[x]) {
                None => (true, f32::INFINITY),
                Some(nb) => {
                    let inner = &rows[inner];
                    let isize = row_size(p.words, inner);
                    let step = (inner.baseline - nb.baseline).abs();
                    let max = isize.max(row_size(p.words, nb));
                    (step >= ISOLATION * isize, step / max)
                }
            };
            let mut ids = Vec::new();
            for words in segments(p.words, row) {
                ids.push(segs.len());
                segs.push(make_segment(pi, page_edges.len(), p.words, words));
            }
            // The rows after the edge row (or its stack), away from the edge.
            let top = ni.is_some_and(|x| x > inner);
            let next: Vec<&Row> = match ni {
                Some(x) if top => rows[x..].iter().take(BODY_ROWS).collect(),
                Some(x) => rows[..=x].iter().rev().take(BODY_ROWS).collect(),
                None => Vec::new(),
            };
            page_edges.push(Edge {
                isolated,
                step_max_em,
                single: depth == 1,
                baseline: row.baseline,
                size: row_size(p.words, row),
                top,
                steps_like_body: steps_like_body(&rows[inner], &next),
                on_columns: on_columns(p.words, &segs, &ids, &next),
                segments: ids,
            });
        }
        edges.push(page_edges);
    }

    let body = body_rows(&segs, &edges, pages);
    let n = pages.len();
    let min_support = n.div_ceil(2).max(2);
    let mut reason: Vec<Option<Reason>> = vec![None; segs.len()];
    for (si, s) in segs.iter().enumerate() {
        let edge = &edges[s.page][s.edge];
        if !edge.isolated || body[s.page][s.edge] {
            continue;
        }
        // Repeated: distinct pages with a matching segment (this one included).
        let mut support: Vec<usize> = segs
            .iter()
            .filter(|t| same_furniture(s, t, pages))
            .map(|t| t.page)
            .collect();
        support.sort_unstable();
        support.dedup();
        if support.len() >= min_support {
            reason[si] = Some(Reason::Repeated);
            continue;
        }
        let Some((kind, value)) = s.number else {
            continue;
        };
        let offset = value - page_number(pages, s.page);
        let confirmed = segs.iter().any(|t| {
            t.page != s.page
                && edges[t.page][t.edge].isolated
                && !body[t.page][t.edge]
                && t.number
                    .is_some_and(|(k, v)| k == kind && v - page_number(pages, t.page) == offset)
        });
        // A single-page document has nothing to compare with: only a lone arabic `1`
        // alone in its row, far from the text.
        let single = n == 1
            && edge.single
            && kind == Numeral::Arabic
            && value == 1
            && edge.segments.len() == 1
            && edge.step_max_em >= SINGLE_PAGE_ISOLATION;
        if confirmed || single {
            reason[si] = Some(Reason::PageNumber);
        }
    }

    // The rest of an isolated edge row that holds furniture is furniture too.
    for (page_edges, body) in edges.iter().zip(&body) {
        for (e, &body) in page_edges.iter().zip(body) {
            if e.isolated && !body && e.segments.iter().any(|&s| reason[s].is_some()) {
                for &s in &e.segments {
                    reason[s].get_or_insert(Reason::SharedRow);
                }
            }
        }
    }

    for (s, r) in segs.iter().zip(&reason) {
        if let Some(r) = r {
            for &w in &s.words {
                out[s.page][w] = Some(*r);
            }
        }
    }
    for (pi, p) in pages.iter().enumerate() {
        for (wi, h) in p.hints.iter().enumerate().take(p.words.len()) {
            if *h == Hint::Pagination {
                out[pi][wi] = Some(Reason::Artifact);
            }
        }
    }
    keep_first_content(pages, &mut out);
    out
}

/// Whether the edge row `row` is no farther from the first of the rows `next` to it than
/// [`PITCH_RATIO`] times the widest step between those rows.
fn steps_like_body(row: &Row, next: &[&Row]) -> bool {
    let Some(first) = next.first() else {
        return false;
    };
    let pitch = next
        .windows(2)
        .map(|p| (p[0].baseline - p[1].baseline).abs())
        .fold(0.0f32, f32::max);
    (row.baseline - first.baseline).abs() <= PITCH_RATIO * pitch
}

/// Whether at least [`MIN_COLUMNS`] segments of an edge row, and two thirds of them,
/// share the left, right or centre x of a segment of the rows `next` to it.
fn on_columns(words: &[Word], segs: &[Segment], ids: &[usize], next: &[&Row]) -> bool {
    if ids.len() < MIN_COLUMNS {
        return false;
    }
    let cells: Vec<(f32, f32)> = next
        .iter()
        .flat_map(|row| segments(words, row))
        .map(|ids| extent(words, &ids))
        .collect();
    let aligned = ids
        .iter()
        .filter_map(|&i| segs.get(i))
        .filter(|s| {
            let tol = X_TOL * s.size;
            cells.iter().any(|&c| same_x((s.left, s.right), c, tol))
        })
        .count();
    aligned >= MIN_COLUMNS && 3 * aligned >= 2 * ids.len()
}

/// How the numbers of a segment change on the pages that repeat it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// The same numbers, or none.
    Same,
    /// Every number that changes, changes by as much as the page does (`Página 3 de 10`).
    WithPage,
    /// Another way: a value, not a page number.
    Otherwise,
}

fn change(s: &Segment, t: &Segment, pages: &[PageWords]) -> Change {
    if s.values == t.values && !s.values.contains(&None) {
        return Change::Same;
    }
    let delta = page_number(pages, t.page) - page_number(pages, s.page);
    let follows = s.values.len() == t.values.len()
        && s.values.iter().zip(&t.values).all(|(a, b)| match (a, b) {
            (Some(a), Some(b)) => a == b || b.checked_sub(*a) == Some(delta),
            _ => false,
        });
    if follows {
        Change::WithPage
    } else {
        Change::Otherwise
    }
}

/// Edge rows that are rows of the body: `[page][edge]` (achado 060). A table whose rows
/// are padded (24 pt apart at 7 pt) has isolated rows from top to bottom, so its header or
/// last row at a page edge looked like a running head, and a data row was lost when the
/// edge row of another page had the same text with other digits.
///
/// Only a row that [`Edge::steps_like_body`] can be one. It is when
/// - its segments are on the columns of the rows next to it ([`Edge::on_columns`]), which
///   also keeps a table header that repeats word for word, and none of them is a page
///   number (`Oficina | Ordens | Página 3 de 10`, one row above the table); or
/// - its numbers change from page to page, and not with the page number in any segment of
///   the row: a running title changes beside a page number that does (`Art. 12 … 45`).
///
/// A row less than [`SAME_ROW_STEP`] from one of these is part of the same table row. Last,
/// the pages that repeat a row decide together, so that a page where the table has a single
/// row does not lose what the others keep.
fn body_rows(segs: &[Segment], edges: &[Vec<Edge>], pages: &[PageWords]) -> Vec<Vec<bool>> {
    let mut by_text: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, s) in segs.iter().enumerate() {
        by_text.entry(&s.masked).or_default().push(i);
    }
    // The segments of other pages that repeat segment `i`.
    let twins = |i: usize| {
        let s = &segs[i];
        by_text
            .get(s.masked.as_str())
            .into_iter()
            .flatten()
            .copied()
            .filter(move |&k| segs[k].page != s.page && same_furniture(s, &segs[k], pages))
    };
    let values_change = |e: &Edge| {
        let mut otherwise = false;
        for &i in &e.segments {
            let changes = || twins(i).map(|k| change(&segs[i], &segs[k], pages));
            if changes().any(|c| c == Change::WithPage) {
                return false;
            }
            otherwise |=
                changes().any(|c| c == Change::Otherwise) && !changes().any(|c| c == Change::Same);
        }
        otherwise
    };
    // A page number: a segment whose numbers follow the page on every page that repeats it.
    let numbered = |e: &Edge| {
        e.segments.iter().any(|&i| {
            let mut changes = twins(i).map(|k| change(&segs[i], &segs[k], pages));
            changes.next() == Some(Change::WithPage) && changes.all(|c| c == Change::WithPage)
        })
    };
    let mut body: Vec<Vec<bool>> = edges
        .iter()
        .map(|es| {
            es.iter()
                .map(|e| e.steps_like_body && (e.on_columns && !numbered(e) || values_change(e)))
                .collect()
        })
        .collect();
    if !body.iter().flatten().any(|&b| b) {
        return body;
    }
    for (es, body) in edges.iter().zip(&mut body) {
        let found = body.clone();
        for (e, b) in es.iter().zip(body.iter_mut()) {
            *b |= es.iter().zip(&found).any(|(f, &in_body)| {
                in_body
                    && f.top == e.top
                    && (f.baseline - e.baseline).abs() <= SAME_ROW_STEP * f.size.max(e.size)
            });
        }
    }
    edges
        .iter()
        .zip(&body)
        .map(|(es, own)| {
            es.iter()
                .zip(own)
                .map(|(e, &own)| {
                    let votes = e.segments.iter().flat_map(|&i| twins(i));
                    let (mut yes, mut all) = (0, 0);
                    for k in votes {
                        all += 1;
                        yes += usize::from(body[segs[k].page][segs[k].edge]);
                    }
                    if all == 0 {
                        own
                    } else {
                        2 * yes > all || own && 2 * yes == all
                    }
                })
                .collect()
        })
        .collect()
}

/// A repeated footer that carries real content (a footnote with a DOI, a data
/// statement) is removed from every page but the first one where it appears: losing
/// content is worse than repeating it (achado 054). A stack of furniture rows counts
/// as content when it has at least [`CONTENT_MIN_WORDS`] words and ends a sentence
/// (`.`, `!`, `?`); running titles, journal lines, copyright lines and page numbers
/// are short and do not end that way. Its first occurrence (lowest page, same masked
/// text) goes back to the body; later ones stay furniture.
fn keep_first_content(pages: &[PageWords], out: &mut [Vec<Option<Reason>>]) {
    let mut seen: Vec<String> = Vec::new();
    for (pi, p) in pages.iter().enumerate() {
        let mut idx: Vec<usize> = (0..p.words.len())
            .filter(|&i| {
                let w = &p.words[i];
                w.baseline.is_finite()
                    && w.bbox.left.is_finite()
                    && w.size > 0.0
                    && matches!(
                        out[pi][i],
                        Some(Reason::Artifact | Reason::Repeated | Reason::SharedRow)
                    )
            })
            .collect();
        idx.sort_by(|&a, &b| {
            let (x, y) = (&p.words[a], &p.words[b]);
            x.baseline
                .total_cmp(&y.baseline)
                .then(x.bbox.left.total_cmp(&y.bbox.left))
                .then(a.cmp(&b))
        });
        // Rows by baseline, then stacks of rows chained by `STACK_STEP`.
        let mut rows: Vec<Vec<usize>> = Vec::new();
        for i in idx {
            let w = &p.words[i];
            match rows.last_mut() {
                Some(r)
                    if (w.baseline - p.words[r[0]].baseline).abs()
                        <= super::group::BASELINE_TOL * w.size =>
                {
                    r.push(i)
                }
                _ => rows.push(vec![i]),
            }
        }
        // Stacks of rows chained by `STACK_STEP`, cut again after every row that ends
        // a sentence, so a footnote is judged without the page number below it.
        let mut stacks: Vec<Vec<usize>> = Vec::new();
        let mut prev: Option<f32> = None;
        let mut closed = true;
        for mut r in rows {
            let base = p.words[r[0]].baseline;
            let size = r.iter().map(|&i| p.words[i].size).fold(0.0f32, f32::max);
            let linked = prev.is_some_and(|b| (base - b).abs() <= STACK_STEP * size);
            prev = Some(base);
            r.sort_by(|&a, &b| p.words[a].bbox.left.total_cmp(&p.words[b].bbox.left));
            let ends = r
                .last()
                .is_some_and(|&i| p.words[i].text.ends_with(['.', '!', '?']));
            match stacks.last_mut() {
                Some(st) if linked && !closed => st.extend(r),
                _ => stacks.push(r),
            }
            closed = ends;
        }
        for st in stacks {
            if st.len() < CONTENT_MIN_WORDS {
                continue;
            }
            let text = st
                .iter()
                .map(|&i| p.words[i].text.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            if !text.ends_with(['.', '!', '?']) {
                continue;
            }
            let key = mask(&text);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            for &i in &st {
                out[pi][i] = None;
            }
        }
    }
}

fn page_number(pages: &[PageWords], i: usize) -> i64 {
    pages
        .get(i)
        .map_or(0, |p| i64::try_from(p.number).unwrap_or(i64::MAX))
}

/// Baseline step between two rows in em of the larger row size.
fn step_em(words: &[Word], a: &Row, b: &Row) -> f32 {
    let size = row_size(words, a).max(row_size(words, b));
    if size > 0.0 {
        (a.baseline - b.baseline).abs() / size
    } else {
        f32::INFINITY
    }
}

fn row_size(words: &[Word], row: &Row) -> f32 {
    row.words
        .iter()
        .map(|&i| words[i].size)
        .fold(0.0f32, f32::max)
}

/// Word indices of a row cut at gaps wider than [`SEGMENT_GAP`].
fn segments(words: &[Word], row: &Row) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut right = f32::NEG_INFINITY;
    let mut size = 0.0f32;
    for &i in &row.words {
        let w = &words[i];
        let gap = w.bbox.left - right;
        match out.last_mut() {
            Some(seg) if gap <= SEGMENT_GAP * size.max(w.size) => seg.push(i),
            _ => out.push(vec![i]),
        }
        right = right.max(w.bbox.right);
        size = w.size;
    }
    out
}

/// Left and right x of some words.
fn extent(words: &[Word], ids: &[usize]) -> (f32, f32) {
    ids.iter()
        .map(|&i| &words[i].bbox)
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, r), b| {
            (l.min(b.left), r.max(b.right))
        })
}

/// The same left, right or centre x.
fn same_x(a: (f32, f32), b: (f32, f32), tol: f32) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() <= tol;
    near(a.0, b.0) || near(a.1, b.1) || near((a.0 + a.1) / 2.0, (b.0 + b.1) / 2.0)
}

fn make_segment(page: usize, edge: usize, words: &[Word], ids: Vec<usize>) -> Segment {
    let mut text = String::new();
    let (mut left, mut right, mut size) = (f32::INFINITY, f32::NEG_INFINITY, 0.0f32);
    for (k, &i) in ids.iter().enumerate() {
        let w = &words[i];
        if k > 0 && !w.glued {
            text.push(' ');
        }
        text.push_str(&w.text);
        left = left.min(w.bbox.left);
        right = right.max(w.bbox.right);
        size = size.max(w.size);
    }
    let baseline = ids.first().map_or(0.0, |&i| words[i].baseline);
    Segment {
        page,
        edge,
        left,
        right,
        baseline,
        size,
        masked: mask(&text),
        number: numeral(&text),
        values: values(&text),
        words: ids,
    }
}

/// Text with every run of digits replaced by `#` (page numbers, dates and times vary
/// from page to page), and a lone roman numeral replaced by `#` too.
fn mask(text: &str) -> String {
    if roman(text.trim()).is_some() {
        return "#".into();
    }
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            if !out.ends_with('#') {
                out.push('#');
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The values of the runs of digits of `text` (or of a lone roman numeral) that [`mask`]
/// replaces; `None` for a run longer than a page number ([`is_digits`]).
fn values(text: &str) -> Vec<Option<i64>> {
    if let Some(v) = roman(text.trim()) {
        return vec![Some(v)];
    }
    text.split(|c: char| !c.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .map(|run| is_digits(run).then(|| run.parse().ok()).flatten())
        .collect()
}

/// The value of a lone page number: `7`, `- 7 -`, `7/12`, `vii`. Decorations are
/// dashes and bars around the number.
fn numeral(text: &str) -> Option<(Numeral, i64)> {
    let t = text
        .trim()
        .trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '|'));
    if let Some((a, b)) = t.split_once('/') {
        let (a, b) = (a.trim(), b.trim());
        return (is_digits(a) && is_digits(b))
            .then(|| a.parse().ok())
            .flatten()
            .map(|v| (Numeral::Arabic, v));
    }
    if is_digits(t) {
        return t.parse().ok().map(|v| (Numeral::Arabic, v));
    }
    roman(t).map(|v| (Numeral::Roman, v))
}

fn is_digits(t: &str) -> bool {
    !t.is_empty() && t.len() <= 5 && t.bytes().all(|b| b.is_ascii_digit())
}

/// Value of a canonical roman numeral in one case (`xiv`, `XIV`), up to 3999.
fn roman(t: &str) -> Option<i64> {
    if t.is_empty() || t.len() > 15 {
        return None;
    }
    let lower = t.chars().all(|c| "ivxlcdm".contains(c));
    let upper = t.chars().all(|c| "IVXLCDM".contains(c));
    if !(lower || upper) {
        return None;
    }
    let digit = |c: char| match c.to_ascii_lowercase() {
        'i' => 1,
        'v' => 5,
        'x' => 10,
        'l' => 50,
        'c' => 100,
        'd' => 500,
        _ => 1000,
    };
    let vals: Vec<i64> = t.chars().map(digit).collect();
    let mut v = 0;
    for (i, &d) in vals.iter().enumerate() {
        if vals.get(i + 1).is_some_and(|&n| n > d) {
            v -= d;
        } else {
            v += d;
        }
    }
    // Only canonical spellings (`iiii`, `vx`, `im` are not page numbers).
    (v > 0 && v < 4000 && to_roman(v) == t.to_ascii_lowercase()).then_some(v)
}

fn to_roman(mut v: i64) -> String {
    const TABLE: [(i64, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut s = String::new();
    for (n, r) in TABLE {
        while v >= n {
            s.push_str(r);
            v -= n;
        }
    }
    s
}

/// Whether `t` repeats `s` as furniture: same masked text and size, same baseline,
/// and the same left, right or centre x, directly or mirrored (two-sided layouts put
/// the number on the outer margin; mirrored positions are not in the corpus).
fn same_furniture(s: &Segment, t: &Segment, pages: &[PageWords]) -> bool {
    let size = s.size.max(t.size);
    if s.masked != t.masked
        || (s.size - t.size).abs() > SIZE_TOL * size
        || (s.baseline - t.baseline).abs() > POS_TOL * size
    {
        return false;
    }
    let tol = X_TOL * size;
    if same_x((s.left, s.right), (t.left, t.right), tol) {
        return true;
    }
    let near = |a: f32, b: f32| (a - b).abs() <= tol;
    let wt = pages.get(t.page).map_or(0.0, |p| p.width);
    near(s.left, wt - t.right) || near(s.right, wt - t.left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Rect, Style};

    /// One word; every glyph advances 0.5 em.
    fn w(text: &str, left: f32, base: f32, size: f32) -> Word {
        let right = left + 0.5 * size * text.chars().count() as f32;
        Word {
            text: text.into(),
            bbox: Rect::new(left, base - 0.9 * size, right, base + 0.25 * size),
            baseline: base,
            size,
            font: "Serif".into(),
            style: Style::default(),
            glued: false,
            len: text.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A line of words separated by 0.25 em spaces.
    fn line(text: &str, left: f32, base: f32, size: f32) -> Vec<Word> {
        let mut x = left;
        text.split(' ')
            .map(|t| {
                let word = w(t, x, base, size);
                x = word.bbox.right + 0.25 * size;
                word
            })
            .collect()
    }

    /// A body paragraph of `n` lines of 10 pt at 1.2 em leading.
    fn body(first_base: f32, n: usize, seed: &str) -> Vec<Word> {
        (0..n)
            .flat_map(|i| {
                line(
                    &format!("{seed} linha {i} de texto corrido"),
                    72.0,
                    first_base + 12.0 * i as f32,
                    10.0,
                )
            })
            .collect()
    }

    fn run(pages: &[Vec<Word>]) -> Vec<Vec<Option<Reason>>> {
        let inputs: Vec<PageWords> = pages
            .iter()
            .enumerate()
            .map(|(i, ws)| PageWords {
                number: i + 1,
                width: 595.0,
                words: ws,
                hints: &[],
            })
            .collect();
        detect(&inputs)
    }

    /// (text, reason) of the furniture words of a page.
    fn furniture(ws: &[Word], r: &[Option<Reason>]) -> Vec<(String, Reason)> {
        ws.iter()
            .zip(r)
            .filter_map(|(w, r)| r.map(|r| (w.text.clone(), r)))
            .collect()
    }

    fn none(r: &[Vec<Option<Reason>>]) -> bool {
        r.iter().flatten().all(Option::is_none)
    }

    #[test]
    fn two_line_header_and_footer_with_a_notice_above_the_number_repeat() {
        // Google Docs (finding 049): header lines 1.3 em apart, a copyright line
        // 1.2 em above the page number; neither edge row is isolated alone.
        let pages: Vec<Vec<Word>> = (1..=4)
            .map(|p| {
                let mut ws = line("Journal of Things", 150.0, 46.0, 11.0);
                ws.extend(line("Volume 1 | Issue 2", 360.0, 60.0, 11.0));
                ws.extend(body(100.0, 6, &format!("p{p}")));
                ws.extend(line("Copyright by the authors", 72.0, 780.0, 10.0));
                ws.extend(line(&format!("99{p}"), 500.0, 793.0, 11.0));
                ws
            })
            .collect();
        let r = run(&pages);
        for (ws, r) in pages.iter().zip(&r) {
            let f: Vec<String> = furniture(ws, r).into_iter().map(|(t, _)| t).collect();
            assert!(f.contains(&"Journal".to_string()), "{f:?}");
            assert!(f.contains(&"Issue".to_string()), "{f:?}");
            assert!(f.contains(&"Copyright".to_string()), "{f:?}");
            assert!(f.iter().any(|t| t.starts_with("99")), "{f:?}");
            assert_eq!(f.len(), 3 + 5 + 4 + 1, "{f:?}");
        }
    }

    #[test]
    fn a_page_of_one_continuous_text_has_no_stack() {
        // Lines 1.2 em apart from edge to edge are body text, repeated or not.
        let pages: Vec<Vec<Word>> = (1..=4).map(|_| body(100.0, 40, "x")).collect();
        assert!(none(&run(&pages)));
    }

    #[test]
    fn chrome_header_and_footer_repeat_with_varying_digits() {
        let pages: Vec<Vec<Word>> = (1..=3)
            .map(|p| {
                let mut ws = line(&format!("29/11/2026, 0{p}:54"), 24.0, 22.5, 8.0);
                ws.extend(line("Tabelas Difíceis", 316.0, 22.5, 8.0));
                if p == 1 {
                    // The same title as body text, at 24 pt: not furniture.
                    ws.extend(line("Tabelas Difíceis", 218.0, 120.8, 24.0));
                }
                ws.extend(body(160.0, 5, &format!("p{p}")));
                ws.extend(line("file:///tmp/chrome.html", 24.0, 825.8, 8.0));
                ws.extend(line(&format!("{p}/3"), 560.0, 825.8, 8.0));
                ws
            })
            .collect();
        let r = run(&pages);
        for (ws, r) in pages.iter().zip(&r) {
            let f = furniture(ws, r);
            assert_eq!(f.len(), 6, "{f:?}");
            assert!(f.iter().all(|(_, r)| *r == Reason::Repeated), "{f:?}");
        }
        assert!(
            pages[0]
                .iter()
                .zip(&r[0])
                .any(|(w, r)| w.size == 24.0 && r.is_none())
        );
    }

    #[test]
    fn latex_running_head_changes_but_its_page_number_carries_it() {
        // Page 1: number in the footer. Pages 2-3: running title + number in the
        // header; their first body lines are at the same place (and must stay).
        let mut p1 = line("Título do documento", 150.0, 84.4, 17.2);
        p1.extend(body(130.0, 30, "um"));
        p1.extend(line("1", 207.3, 582.6, 10.0));
        let mut p2 = line("PALAVRAS COMPOSTAS", 42.5, 17.6, 10.0);
        p2.extend(line("2", 372.0, 17.6, 10.0));
        p2.extend(body(52.5, 40, "dois"));
        let mut p3 = line("CONCLUSÃO", 42.5, 17.6, 10.0);
        p3.extend(line("3", 372.0, 17.6, 10.0));
        p3.extend(body(52.5, 40, "três"));
        let pages = vec![p1, p2, p3];
        let r = run(&pages);
        assert_eq!(
            furniture(&pages[0], &r[0]),
            [("1".to_string(), Reason::PageNumber)]
        );
        assert_eq!(
            furniture(&pages[1], &r[1]),
            [
                ("PALAVRAS".to_string(), Reason::SharedRow),
                ("COMPOSTAS".to_string(), Reason::SharedRow),
                ("2".to_string(), Reason::Repeated)
            ]
        );
        assert_eq!(furniture(&pages[2], &r[2]).len(), 2);
        let total = r.iter().flatten().filter(|x| x.is_some()).count();
        assert_eq!(total, 1 + 3 + 2);
    }

    #[test]
    fn page_numbers_on_different_edges_confirm_each_other() {
        // Two pages: the numbers are at different places (no repetition), but 1 on
        // page 1 and 2 on page 2 share the offset 0.
        let mut p1 = body(100.0, 20, "a");
        p1.extend(line("1", 290.0, 800.0, 10.0));
        let mut p2 = line("2", 520.0, 46.0, 10.0);
        p2.extend(body(80.0, 20, "b"));
        let r = run(&[p1.clone(), p2.clone()]);
        assert_eq!(
            furniture(&p1, &r[0]),
            [("1".to_string(), Reason::PageNumber)]
        );
        assert_eq!(
            furniture(&p2, &r[1]),
            [("2".to_string(), Reason::PageNumber)]
        );
        // A number with another offset does not confirm it.
        let mut p2b = line("8", 520.0, 46.0, 10.0);
        p2b.extend(body(80.0, 20, "b"));
        assert!(none(&run(&[p1, p2b])));
    }

    #[test]
    fn single_page_keeps_all_but_a_clear_lone_number_one() {
        let mut p = line("Um título no topo", 72.0, 60.0, 17.0);
        p.extend(body(100.0, 20, "x"));
        p.extend(line("1", 290.0, 400.0, 10.0));
        let r = run(std::slice::from_ref(&p));
        assert_eq!(
            furniture(&p, &r[0]),
            [("1".to_string(), Reason::PageNumber)]
        );

        // 2.0 em below the text: could be body text.
        let mut q = body(100.0, 20, "x");
        q.extend(line("1", 290.0, 100.0 + 19.0 * 12.0 + 20.0, 10.0));
        assert!(none(&run(&[q])));
        // Another number, or a number sharing its row: kept.
        let mut q = body(100.0, 20, "x");
        q.extend(line("7", 290.0, 400.0, 10.0));
        assert!(none(&run(&[q])));
        let mut q = body(100.0, 20, "x");
        q.extend(line("Rascunho", 72.0, 400.0, 10.0));
        q.extend(line("1", 290.0, 400.0, 10.0));
        assert!(none(&run(&[q])));
    }

    #[test]
    fn repeated_row_close_to_the_text_is_kept() {
        // A table header repeated at the top of every page, 1.2 em above the first
        // data row: same text and place, but not isolated.
        let pages: Vec<Vec<Word>> = (0..3)
            .map(|p| {
                let mut ws = line("Nome", 72.0, 60.0, 10.0);
                ws.extend(line("Valor", 300.0, 60.0, 10.0));
                ws.extend(body(72.0, 20, &format!("p{p}")));
                ws
            })
            .collect();
        assert!(none(&run(&pages)));
    }

    /// A table with rows 2.25 em apart: `rows` rows of 4 cells from `base` down. Every
    /// row is isolated, and its numbers are a function of the row and the page.
    fn padded_table(base: f32, rows: usize, page: usize) -> Vec<Word> {
        (0..rows)
            .flat_map(|i| {
                let y = base + 18.0 * i as f32;
                let n = 41 * page + i;
                let mut ws = line(&format!("{}", 100 + n), 72.0, y, 8.0);
                ws.extend(line("Prensas", 180.0, y, 8.0));
                ws.extend(line(
                    &format!("{},{}", 10 + 7 * n % 80, 10 + n),
                    300.0,
                    y,
                    8.0,
                ));
                ws.extend(line("Encerrada", 420.0, y, 8.0));
                ws
            })
            .collect()
    }

    /// achado 060: the first and the last row of a padded table repeat on every page with
    /// other digits, and so does its header. None of them is furniture, not even on a last
    /// page with a single row, where nothing below it tells the pitch.
    #[test]
    fn rows_of_a_padded_table_at_the_page_edges_are_kept() {
        let head = |y: f32| {
            let mut ws = line("Ordem", 72.0, y, 8.0);
            ws.extend(line("Setor", 180.0, y, 8.0));
            ws.extend(line("Horas", 300.0, y, 8.0));
            ws.extend(line("Estado", 420.0, y, 8.0));
            ws
        };
        let mut pages: Vec<Vec<Word>> = (1..=3)
            .map(|p| {
                let mut ws = head(60.0);
                ws.extend(padded_table(78.0, 40, p));
                ws
            })
            .collect();
        assert!(none(&run(&pages)));
        let mut last = head(60.0);
        last.extend(padded_table(78.0, 1, 4));
        pages.push(last);
        assert!(none(&run(&pages)));
    }

    /// The same table with a head on its columns and a foot, each one row away: their page
    /// numbers tell them from rows of the table.
    #[test]
    fn a_numbered_head_or_foot_one_row_from_a_padded_table_is_furniture() {
        let pages: Vec<Vec<Word>> = (1..=4)
            .map(|p| {
                let mut ws = line("Oficina", 72.0, 60.0, 8.0);
                ws.extend(line("Ordens", 180.0, 60.0, 8.0));
                ws.extend(line(&format!("Página {p} de 4"), 420.0, 60.0, 8.0));
                ws.extend(padded_table(78.0, 38, p));
                ws.extend(line(&format!("{p}"), 290.0, 78.0 + 18.0 * 38.0, 8.0));
                ws
            })
            .collect();
        for (ws, r) in pages.iter().zip(&run(&pages)) {
            let f: Vec<String> = furniture(ws, r).into_iter().map(|(t, _)| t).collect();
            assert_eq!(f.len(), 7, "{f:?}");
            assert_eq!(f[..2], ["Oficina", "Ordens"]);
        }
    }

    /// Double-spaced text: a running title whose own number changes (`Art. 12`) is known by
    /// the page number beside it, chapter-page numbers (`3-12`) by the pages of the chapter.
    #[test]
    fn heads_of_double_spaced_text_are_furniture() {
        let text = |p: usize| {
            (0..30)
                .flat_map(|i| {
                    let y = 90.0 + 20.0 * i as f32;
                    line(&format!("p{p} linha {i} de texto corrido"), 72.0, y, 10.0)
                })
                .collect::<Vec<Word>>()
        };
        let pages: Vec<Vec<Word>> = (1..=6)
            .map(|p| {
                let mut ws = line(&format!("Art. {}", 12 + 5 * p), 72.0, 70.0, 10.0);
                ws.extend(line(&format!("{p}"), 500.0, 70.0, 10.0));
                ws.extend(text(p));
                let (chapter, n) = (1 + p / 4, 1 + p % 4);
                ws.extend(line(&format!("{chapter}-{n}"), 290.0, 690.0, 10.0));
                ws
            })
            .collect();
        for (ws, r) in pages.iter().zip(&run(&pages)) {
            assert_eq!(furniture(ws, r).len(), 4, "{:?}", furniture(ws, r));
        }
    }

    /// The last line of a loose list, alone in its row: its number is not the page's.
    #[test]
    fn the_last_item_of_a_loose_list_is_kept() {
        let pages: Vec<Vec<Word>> = (0..3)
            .map(|p| {
                (0..12)
                    .flat_map(|i| {
                        let y = 60.0 + 20.0 * i as f32;
                        line(&format!("Medidor {}", 200 + 12 * p + i), 72.0, y, 10.0)
                    })
                    .collect()
            })
            .collect();
        assert!(none(&run(&pages)));
    }

    #[test]
    fn same_text_on_a_minority_of_pages_is_kept() {
        // "Capítulo N" at the top of 2 pages out of 6, far from the text.
        let pages: Vec<Vec<Word>> = (1..=6)
            .map(|p| {
                let mut ws = Vec::new();
                if p % 3 == 1 {
                    ws.extend(line(&format!("Capítulo {p}"), 72.0, 60.0, 20.0));
                }
                ws.extend(body(120.0, 20, &format!("p{p}")));
                ws
            })
            .collect();
        assert!(none(&run(&pages)));
    }

    #[test]
    fn mirrored_page_numbers_of_two_sided_layouts_repeat() {
        let pages: Vec<Vec<Word>> = (1..=4)
            .map(|p| {
                let mut ws = body(100.0, 20, &format!("p{p}"));
                let x = if p % 2 == 0 { 72.0 } else { 595.0 - 72.0 - 5.0 };
                ws.extend(line(&format!("{p}"), x, 800.0, 10.0));
                ws
            })
            .collect();
        let r = run(&pages);
        for (ws, r) in pages.iter().zip(&r) {
            assert_eq!(furniture(ws, r).len(), 1, "{:?}", furniture(ws, r));
        }
    }

    #[test]
    fn pagination_hint_is_furniture_without_geometry() {
        let ws = body(100.0, 3, "x");
        let hints = [Hint::Pagination];
        let r = detect(&[PageWords {
            number: 1,
            width: 595.0,
            words: &ws,
            hints: &hints,
        }]);
        assert_eq!(r[0][0], Some(Reason::Artifact));
        assert!(r[0][1..].iter().all(Option::is_none));
    }

    #[test]
    fn numerals_and_masks() {
        assert_eq!(numeral("12"), Some((Numeral::Arabic, 12)));
        assert_eq!(numeral("– 3 –"), Some((Numeral::Arabic, 3)));
        assert_eq!(numeral("2/3"), Some((Numeral::Arabic, 2)));
        assert_eq!(numeral("xiv"), Some((Numeral::Roman, 14)));
        assert_eq!(numeral("XIV"), Some((Numeral::Roman, 14)));
        for t in ["", "3.", "a/3", "iiii", "Xiv", "texto", "1234567", "9.500"] {
            assert_eq!(numeral(t), None, "{t:?}");
        }
        assert_eq!(mask("29/11/2026, 08:54"), "#/#/#, #:#");
        assert_eq!(mask("vii"), "#");
        assert_eq!(mask("Página 3 de 10"), "Página # de #");
    }

    #[test]
    fn repeated_footnote_with_content_stays_on_its_first_page_only() {
        // achado 054: a data statement with a DOI repeated on every page.
        let note = "Os dados deste estudo estao disponiveis em repositorio publico sob DOI 10.5281/zenodo.17939557 e podem ser reutilizados livremente.";
        let pages: Vec<Vec<Word>> = (1..=4)
            .map(|p| {
                let mut ws = body(100.0, 6, &format!("p{p}"));
                ws.extend(line(note, 72.0, 768.0, 9.0));
                ws.extend(line("Journal of Things", 72.0, 780.0, 9.0));
                ws.extend(line(&format!("{p}"), 300.0, 792.0, 9.0));
                ws
            })
            .collect();
        let r = run(&pages);
        let kept = |pi: usize, t: &str| {
            pages[pi]
                .iter()
                .zip(&r[pi])
                .any(|(w, r)| w.text == t && r.is_none())
        };
        assert!(kept(0, "DOI"), "first page keeps the note");
        for pi in 1..4 {
            assert!(!kept(pi, "DOI"), "page {pi} drops the repetition");
        }
        for pi in 0..4 {
            assert!(!kept(pi, "Journal"), "running title is always furniture");
        }
    }

    #[test]
    fn odd_input_does_not_panic_and_is_deterministic() {
        let mut ws = body(100.0, 3, "x");
        ws.push(w("1", f32::NAN, 800.0, 10.0));
        ws.push(w("2", 10.0, f32::INFINITY, 10.0));
        ws.push(w("3", 10.0, 700.0, 0.0));
        let pages = vec![ws.clone(), ws, Vec::new()];
        let a = run(&pages);
        assert_eq!(a, run(&pages));
        assert!(detect(&[]).is_empty());
        assert_eq!(run(&[Vec::new()]), vec![Vec::<Option<Reason>>::new()]);
    }
}
