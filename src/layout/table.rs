//! Table detection (stage 6, achados 002, 006 and 013): finds the blocks of a page
//! that form a table and rebuilds its grid, or, when the grid is uncertain, keeps the
//! text laid out by x position so a reader still sees the alignment.
//!
//! A pure function over the grouped [`Page`]: no PDFium here.
//!
//! 1. **Candidates.** Grouping (stage 3) already puts table cells in different blocks:
//!    cell gaps are wider than `LINE_SPLIT_GAP` (achado 002), except LibreOffice's
//!    right-aligned numbers 0.35 em before the next column. So a table shows up as
//!    blocks *side by side* (lines of two blocks on one row), which prose never does:
//!    a justified line is one line of one block (`JUSTIFIED_RATIO`) and page columns are
//!    separate regions. Side-by-side blocks are linked into groups, nearby groups are
//!    merged and blocks inside the group's extent are absorbed (a centred rowspan cell).
//! 2. **Columns** are the x-ranges empty on every physical row of the candidate (the
//!    empty-stripe rule, achado 002), at least [`MIN_GUTTER`] wide.
//! 3. **Logical rows** (achado 006, finding 7): when cells wrap with a line pitch
//!    clearly smaller than the row pitch (Typst, Chrome), cells are chained per column
//!    and rows are the vertical overlaps of the cells; otherwise (LaTeX, LibreOffice:
//!    same pitch) every physical row is a row, and a row is a continuation of the one
//!    above when its first column is empty, it only has text under cells of the row above
//!    and none of its cells is a number (achado 006, finding 5).
//! 4. **Validation**, variant C of achado 006: a column boundary needs [`MIN_BOTH`]
//!    rows with text on both sides and one of the two columns aligned (left, right or
//!    centre) on an inner edge. Alignment at the block's outer margins alone (first
//!    column only left, last column only right) is a river in justified text.
//! 5. A **grid** is emitted only when no boundary was rejected and no cell holds two
//!    words further apart than `LINE_SPLIT_GAP` on one line (a boundary the empty-stripe
//!    rule missed, e.g. under a column-spanning cell). Otherwise the candidate is a
//!    **layout** (pre-formatted text by x position, like `pdftotext -layout`).

use crate::layout::group::{BASELINE_TOL, LINE_SPLIT_GAP};
use crate::layout::{Block, Page, Rect, Word};

mod tagged;

/// Vertical core of a line for the side-by-side test, in em above and below the
/// baseline (0.9 em in all). Loose boxes cannot be used: LaTeX's are 1.41 em tall and
/// overlap the next line (achado 002, finding 7). Row pitches are 1.15 em (LibreOffice,
/// 13.8/12) or more, so the cores of two rows never overlap, while a cell centred half a
/// line off its neighbours (Chrome, 0.56 em; LaTeX rowspan, 0.60 em: achado 006,
/// finding 7) still overlaps them by ≥ 0.3 em.
pub const CORE_ASCENT: f32 = 0.7;
pub const CORE_DESCENT: f32 = 0.2;

/// Minimum vertical overlap of two line cores (em of the smaller size) to call them
/// one row.
pub const ROW_OVERLAP: f32 = 0.1;

/// Two side-by-side groups are one table when the vertical gap between their cores is
/// at most this (em). Single-line rows of a padded table are separate groups. Measured
/// on the corpus (achado 013): groups of one table are 0.18–0.85 em apart (Chrome
/// 0.60–0.79, Typst 0.85, LaTeX 0.30–0.80, LibreOffice 0.25, Word 0.47–0.68), separate
/// tables of a page 4.79 em or more.
pub const MERGE_GAP: f32 = 1.5;

/// Groups farther apart than [`MERGE_GAP`] are still one table when
/// - every word of both, and of any line between them, is in one tagged `Table` (at any
///   distance: the tags say so); or
/// - without tags, a horizontal rule covers their common width in the gap, nothing else
///   lies in the gap, and both are boxed by rules (one above the upper group and one
///   below the lower group, each within this distance): a ruled grid with generous cell
///   padding.
///
/// Google Docs (achado 039) pads cells so that one-line rows at 10 pt step 2.85 em,
/// 1.95 em between cores, with a 2 pt rule in every gap; a row with a wrapped cell
/// leaves 3.8 em with the wrapped line in the gap, which only the tags bridge. Separate
/// tables of a page are 4.79 em or more apart (achado 013). A rule in the gap alone is
/// not enough: the bottom rule of a booktabs table is the only rule between it and the
/// unruled table below it (tables-ii LaTeX, tables 8 and 9), and the top rule of a
/// table lies right under prose split by an inline image (images Chrome p. 3). Google Docs (achado 039) pads cells so that
/// one-line rows at 10 pt step 2.85 em, 1.95 em between cores, with a 2 pt rule in
/// every gap; separate tables of a page are 4.79 em or more apart (achado 013).
pub const RULED_MERGE_GAP: f32 = 3.0;

/// Share of the groups' common width that the rules in the gap must cover. Google Docs
/// draws one rule across the whole table; Chrome and Word draw one segment per cell
/// (achado 030), whose union covers the width up to the cell joints.
pub const RULED_COVER: f32 = 0.9;

/// A one-line block right below a table joins it as a wrapped cell's last line when
/// its core is at most this far below the table (em; LibreOffice's 13.8 pt pitch at
/// 12 pt leaves 0.25 em between cores) and its left edge is within [`CONT_ALIGN`] of a
/// line start of the table (lines of one cell start at the same x, achado 002).
pub const CONT_GAP: f32 = 0.5;
pub const CONT_ALIGN: f32 = 0.1;

/// A header-only group and the data-only group below it are one table when the gap
/// between their cores is at most this (em) and their x-extents agree
/// ([`HEADER_DATA_OVERLAP`]). GPO Economic Indicators p. 14 (`Selected Unemployment
/// Rates`): the 13-line column header (words) ends 2.2 em above the first data row
/// (numbers), without a rule in the gap, so [`MERGE_GAP`] left two tables. Separate
/// tables of a page are 4.79 em or more apart (achado 013).
pub const HEADER_DATA_GAP: f32 = 3.0;

/// Share of numeric words (a digit and no letter) at or below which a group is a
/// header (the econi header has 8 of 50 words with digits) and at or above which it
/// is data (p. 14 rows 100 %; p. 39 rows 69 % by this count, with `2022: I` labels and
/// every other column a number; headers 5-33 %).
pub const HEADER_NUMERIC_MAX: f32 = 0.3;
pub const DATA_NUMERIC_MIN: f32 = 0.6;

/// The data group needs at least [`MIN_MULTI_ROWS`] physical rows: the axis labels under
/// a chart (GPO Economic Indicators p. 14, `2021 2022 2023 2024 2025` under the
/// percent labels) are numbers under words too, but one row.
///
/// Smaller of the two x-extents that the other must cover to join header and data.
pub const HEADER_DATA_OVERLAP: f32 = 0.8;

/// A candidate needs this many physical rows with text from two blocks or more
/// (achado 002: 3 rows minimum, the smallest table of the corpus has 6).
pub const MIN_MULTI_ROWS: usize = 3;

/// Rows a candidate needs when every split row carries a dot leader (`65 or older or
/// blind . . . . $2,050`): the leader says label and value, which prose never does
/// (IRS 1040-ES 2026 p. 2, the unmarried list has two rows, the married one four).
pub const MIN_LEADER_ROWS: usize = 2;

/// A dot leader on a row: [`crate::markdown::DOT_LEADER`] dot-only words or more, or
/// one word ending in that many dots.
fn has_leader(words: &[Word]) -> bool {
    let n = crate::markdown::DOT_LEADER;
    let dots = |t: &str| !t.is_empty() && t.chars().all(|c| matches!(c, '.' | '·' | '…'));
    words.iter().filter(|w| dots(&w.text)).count() >= n
        || words
            .iter()
            .any(|w| w.text.chars().rev().take_while(|&c| c == '.').count() >= n)
}

/// The fewest rows `rows` may have to be a table: [`MIN_LEADER_ROWS`] when fewer than
/// [`MIN_MULTI_ROWS`] rows are split by the grouping and all of them have a dot leader,
/// [`MIN_MULTI_ROWS`] otherwise. Longer leader tables keep the usual rules (the 1040-ES
/// due dates, p. 5, have their dates and leaders in one block).
fn min_rows(rows: &[Phys]) -> usize {
    let split: Vec<&Phys> = rows.iter().filter(|r| !r.splits.is_empty()).collect();
    if (MIN_LEADER_ROWS..MIN_MULTI_ROWS).contains(&split.len())
        && split.iter().all(|r| has_leader(&r.words))
    {
        MIN_LEADER_ROWS
    } else {
        MIN_MULTI_ROWS
    }
}

/// Narrowest column gutter (em). LibreOffice's right-aligned number column is 0.35 em
/// from the next column; a spurious 0.07 pt stripe was seen between two cells (achado
/// 002, finding 4; achado 006, finding 10).
pub const MIN_GUTTER: f32 = 0.3;

/// Alignment tolerance: spread of the cell edges of one column, max(0.5 pt, 0.05 em).
/// Measured spreads: 0.00–0.05 pt (achado 002, finding 4; achado 006, finding 2).
pub const ALIGN_EM: f32 = 0.05;
pub const ALIGN_MIN_PT: f32 = 0.5;

/// Rows with text on both sides of a column boundary (variant C of achado 006: rejects
/// every river of the justified paragraphs).
pub const MIN_BOTH: usize = 3;

/// Cells wrap with a pitch clearly below the row pitch when the median line step of a
/// column exceeds the smallest one by this factor (Typst 19.24 / 14.39 = 1.34, Chrome
/// 18 / 13.5 = 1.33; LaTeX and LibreOffice 1.00: achado 006, finding 5).
pub const GAPPED_RATIO: f32 = 1.2;

/// Line steps inside a column below this (em) are ignored: physical rows are already
/// [`BASELINE_TOL`] apart, and a step this small is a script or a stray glyph, not a
/// line pitch (the smallest pitch seen in tables is 1.15 em, LibreOffice).
pub const MIN_STEP: f32 = 0.5;

/// Lines of one column belong to the same cell when their step is at most this factor
/// times the smallest step (the line pitch inside a cell).
pub const CELL_CHAIN: f32 = 1.15;

/// A vertically merged label (`Margem`, `Indicador`) is centred between the rows it
/// spans, so it is a physical row of its own about half a pitch below the first one:
/// LaTeX 0.60 em, Chrome 0.75 em (`Margem`) and 0.88 em (`Indicador`). Row and wrapped
/// line pitches are 1.15 em or more (LibreOffice), so a label-only row at most this far
/// (em) below its neighbour sits inside that row's span (achado 026, defect 3).
pub const MERGED_LABEL_STEP: f32 = 0.95;

/// Safety bound for the pairwise side-by-side test (lines per region).
const MAX_LINES: usize = 4000;

/// Column alignment, from the cell edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Right,
    Center,
}

/// One cell: its lines, top to bottom, each a run of words left to right.
pub type Cell = Vec<Vec<Word>>;

/// What a detected table becomes.
#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// A grid: one alignment per column; rows of cells. The first `header` rows (at
    /// least one) are the header: a multi-level header (ADR 0006) is emitted as one
    /// row, the levels of each column joined top to bottom by [`header_text`].
    Grid {
        align: Vec<Align>,
        rows: Vec<Vec<Cell>>,
        /// Leading rows that form the header: 1, more under column-group labels
        /// ([`spanned_header`]) or a tagged multi-level header (achado 029).
        header: usize,
    },
    /// The grid is uncertain: the physical rows, each a run of words left to right.
    Layout { rows: Vec<Vec<Word>> },
}

/// A table found on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    /// Indices into [`Page::blocks`] that the table replaces, ascending.
    pub blocks: Vec<usize>,
    pub body: Body,
}

/// A cell of a grid with spans, placed at its top-left slot (ADR 0006, achado 029).
/// Tags give these (`/RowSpan`, `/ColSpan`); geometric header spans (0.5.0-b) give the
/// same, so both go through [`flatten`].
#[derive(Clone, Debug, PartialEq)]
pub struct SpanCell<T> {
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
    pub content: T,
}

/// Flattens a grid with spans into `nrows` × `ncols` plain cells (ADR 0006): a merged
/// cell's content is repeated in every slot it covers, across and down, so each row
/// reads on its own. Exception: inside the first `head` rows (the header), a cell that
/// spans down is kept in its top slot only and the slots below it stay empty, so that
/// [`header_text`] gives `Indicador` and not `Indicador / Indicador`; the part of it
/// that reaches below the header is repeated like any body cell. Slots no cell covers
/// stay `T::default()` (empty cells).
///
/// `None` when the cells do not form a grid: a zero span, a cell outside the grid, or two
/// cells covering one slot.
pub fn flatten<T: Clone + Default>(
    nrows: usize,
    ncols: usize,
    head: usize,
    cells: &[SpanCell<T>],
) -> Option<Vec<Vec<T>>> {
    let mut out = vec![vec![T::default(); ncols]; nrows];
    let mut taken = vec![vec![false; ncols]; nrows];
    for c in cells {
        if c.row_span == 0 || c.col_span == 0 {
            return None;
        }
        let (r1, c1) = (
            c.row.checked_add(c.row_span)?,
            c.col.checked_add(c.col_span)?,
        );
        if r1 > nrows || c1 > ncols {
            return None;
        }
        for r in c.row..r1 {
            for k in c.col..c1 {
                if std::mem::replace(&mut taken[r][k], true) {
                    return None;
                }
                if !(r < head && r > c.row) {
                    out[r][k] = c.content.clone();
                }
            }
        }
    }
    Some(out)
}

/// The header cell of one column from its levels, top to bottom (ADR 0006): the
/// non-empty ones joined with ` / ` (`1º semestre / 2023`). A label right under the same
/// label counts once (a header cell repeated down by a source that did not go through
/// [`flatten`]; achado 030).
pub fn header_text<S: AsRef<str>>(levels: &[S]) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for t in levels.iter().map(|s| s.as_ref().trim()) {
        if !t.is_empty() && parts.last() != Some(&t) {
            parts.push(t);
        }
    }
    parts.join(" / ")
}

/// Takes out of a grid the rows that are one cell across every column (achado 050).
/// [`flatten`] repeats a merged cell in every slot, which is right for a value that
/// belongs to some columns, but a cell over all of them belongs to none: a caption
/// inside the table's tags (`Table A-4b. Selected Measures…` over `Year`), notes at
/// its foot, a section label (`ALL RACES`). Repeated, the Census caption came out in
/// every header cell and its notes in every cell of the last row: half the Markdown
/// of the report.
///
/// Returns the top header rows taken out (emitted before the table) and the last body
/// rows taken out (emitted after it). At least one header row and one body row stay.
/// A full-width row in the middle of the body keeps its text in the first column only.
/// A row counts only when its cells are the very same words (same boxes), so a row of
/// equal values (`0 | 0 | 0`) is never one.
pub fn lift_full_width(body: &mut Body) -> (Vec<Cell>, Vec<Cell>) {
    let (mut above, mut below) = (Vec::new(), Vec::new());
    let Body::Grid {
        align,
        rows,
        header,
    } = body
    else {
        return (above, below);
    };
    let ncols = align.len();
    if ncols < 2 {
        return (above, below);
    }
    let full = |row: &[Cell]| {
        row.len() == ncols
            && row[0].iter().any(|l| !l.is_empty())
            && row.iter().all(|c| *c == row[0])
    };
    // A table caption the structure tree put in one cell of the top row (NOAA KLM
    // guide p. 18: centred over the columns, it lands in the last one) is a caption
    // too.
    if rows.len() > *header + 1 && caption_row(&rows[0]) {
        let cell = rows[0]
            .iter()
            .find(|c| !c.is_empty())
            .cloned()
            .unwrap_or_default();
        rows[0].iter_mut().for_each(|c| *c = cell.clone());
        *header = (*header).max(2);
    }
    while *header > 1 && rows.len() > *header && full(&rows[0]) {
        let mut row = rows.remove(0);
        above.push(row.swap_remove(0));
        *header -= 1;
    }
    while rows.len() > *header + 1 && rows.last().is_some_and(|r| full(r)) {
        if let Some(mut row) = rows.pop() {
            below.push(row.swap_remove(0));
        }
    }
    below.reverse();
    let head = *header;
    for row in rows.iter_mut().skip(head) {
        if full(row) {
            row.iter_mut().skip(1).for_each(Vec::clear);
        }
    }
    (above, below)
}

/// A row with one non-empty cell whose text is a table caption (`Table 3.2.1.4-3. …`).
fn caption_row(row: &[Cell]) -> bool {
    let mut filled = row.iter().filter(|c| c.iter().any(|l| !l.is_empty()));
    let Some(cell) = filled.next() else {
        return false;
    };
    let text: Vec<&str> = cell.iter().flatten().map(|w| w.text.as_str()).collect();
    filled.next().is_none() && crate::captions::is_table_caption_text(&text.join(" "))
}

/// Takes out of a grid the columns made of leader dots (achado 056): a table of
/// contents or a list of due dates (`1st payment . . . . . April 15, 2026`, Form
/// 1040-ES) whose dots are words spaced like columns came out as 17 columns of `.`,
/// which cost tokens and hid the value at the far end. A column goes when every cell,
/// the header's included, is empty or only dots (`.`, `·`, `…`), and at least one is
/// dots; a column with a label in the header (a statistics table that writes `.` for
/// "not available") stays. The first column always stays.
pub fn drop_leader_columns(body: &mut Body) {
    let Body::Grid { align, rows, .. } = body else {
        return;
    };
    let leader = |c: &Cell| -> Option<bool> {
        let text: String = c.iter().flatten().map(|w| w.text.as_str()).collect();
        let t = text.trim();
        if t.is_empty() {
            Some(false)
        } else if t
            .chars()
            .all(|ch| matches!(ch, '.' | '·' | '…' | '‥' | ' '))
        {
            Some(true)
        } else {
            None
        }
    };
    let ncols = align.len();
    let drop: Vec<bool> = (0..ncols)
        .map(|k| {
            k > 0 && {
                let kinds: Option<Vec<bool>> = rows
                    .iter()
                    .map(|r| r.get(k).map_or(Some(false), leader))
                    .collect();
                kinds.is_some_and(|v| v.contains(&true))
            }
        })
        .collect();
    if drop.contains(&true) && drop.iter().filter(|&&d| !d).count() >= 2 {
        let keep = |i: usize| !drop.get(i).copied().unwrap_or(false);
        *align = align
            .iter()
            .enumerate()
            .filter(|&(i, _)| keep(i))
            .map(|(_, a)| *a)
            .collect();
        for r in rows.iter_mut() {
            *r = std::mem::take(r)
                .into_iter()
                .enumerate()
                .filter(|&(i, _)| keep(i))
                .map(|(_, c)| c)
                .collect();
        }
    }
    // The rest of a leader inside a cell (`65 or older or blind . . . . .`): a run of
    // two or more words of dots at the end of a cell's last line, or one word of four
    // or more dots (`New Construction ........`, a table of contents whose leader is
    // a single run). One `.` alone is punctuation that came apart from its word, and
    // `...` an ellipsis, not a leader.
    let dots = |w: &Word| {
        !w.text.is_empty() && w.text.chars().all(|ch| matches!(ch, '.' | '·' | '…' | '‥'))
    };
    for cell in rows.iter_mut().flatten() {
        if let Some(line) = cell.last_mut() {
            let run = line.iter().rev().take_while(|w| dots(w)).count();
            let long = run == 1 && line.last().is_some_and(|w| w.text.chars().count() >= 4);
            if (run >= 2 || long) && run < line.len() {
                line.truncate(line.len() - run);
            }
        }
    }
}

/// Finds the tables of a page. `eligible(i)` tells whether block `i` may be part of a
/// table (the caller excludes headings, figure text and code).
#[cfg(test)]
pub fn detect(page: &Page, eligible: impl Fn(usize) -> bool) -> Vec<Table> {
    detect_with(page, eligible, |_| false)
}

/// [`detect`], where a block for which `inside(i)` holds (and `eligible(i)` does not)
/// never links blocks into a candidate but joins a table whose extent contains it:
/// a monospace cell (`cargo test` in rich-text, achado 022) is a code block for the
/// grouping, and on its own it would leave its cell empty and come out after the table.
#[cfg(test)]
pub fn detect_with(
    page: &Page,
    eligible: impl Fn(usize) -> bool,
    inside: impl Fn(usize) -> bool,
) -> Vec<Table> {
    detect_labeled(page, eligible, inside, |_| false)
}

/// [`detect_with`], where a block for which `label(i)` holds (a bold line the heading
/// stage took) that lies between the rows of a grid becomes a group row of it ([`add_labels`]).
pub fn detect_labeled(
    page: &Page,
    eligible: impl Fn(usize) -> bool,
    inside: impl Fn(usize) -> bool,
    label: impl Fn(usize) -> bool,
) -> Vec<Table> {
    let mut out = Vec::new();
    for r in 0..page.regions.len().max(1) {
        let ids: Vec<usize> = (0..page.blocks.len())
            .filter(|&i| page.blocks[i].region == r && eligible(i))
            .collect();
        let extra: Vec<usize> = (0..page.blocks.len())
            .filter(|&i| page.blocks[i].region == r && !eligible(i) && inside(i))
            .collect();
        for blocks in candidates(&page.blocks, &ids, &extra, &page.rules, |b| {
            tagged::table_of_block(page, b)
        }) {
            let lines: Vec<(usize, &crate::layout::Line)> = blocks
                .iter()
                .flat_map(|&b| page.blocks[b].lines.iter().map(move |l| (b, l)))
                .collect();
            if let Some(body) = analyze(&lines, &page.rules) {
                // The structure tree, when it agrees with the geometry, gives the grid
                // with its merged cells (decision 0009, achado 029).
                let joinable = |i: usize| page.blocks[i].region == r && (eligible(i) || inside(i));
                let (blocks, body) =
                    tagged::rebuild(page, &blocks, &body, joinable).unwrap_or((blocks, body));
                let (blocks, body) = add_labels(page, blocks, body, |i| {
                    page.blocks[i].region == r && label(i)
                });
                out.push(Table { blocks, body });
            }
        }
    }
    out.sort_by_key(|t| t.blocks.first().copied());
    join_header_data(page, out)
}

/// Smallest number of rows (blocks) a grid needs before a label may join it: two
/// stray lines must never turn a heading into a table row.
pub const LABEL_MIN_BLOCKS: usize = 4;

/// Group labels inside a grid (NOAA KLM guide p. 4). A one-line block for which `label` holds,
/// lying strictly between the first and last row of the grid and within its width,
/// becomes a full-width row inserted at its place: every cell holds the label, which
/// [`lift_full_width`] reduces to the first column (`| **Commands** | |`, the existing
/// convention for a full-width row in the middle of a body). A heading above or below
/// the table never qualifies. NOAA KLM guide p. 4: bold labels centred over the value
/// column (x 226-385 against a column gutter at 252-267) between their rows; they are
/// kept out of the column analysis, which their width would otherwise cancel.
fn add_labels(
    page: &Page,
    mut blocks: Vec<usize>,
    mut body: Body,
    label: impl Fn(usize) -> bool,
) -> (Vec<usize>, Body) {
    let Body::Grid { rows, header, .. } = &mut body else {
        return (blocks, body);
    };
    if blocks.len() < LABEL_MIN_BLOCKS {
        return (blocks, body);
    }
    let boxes: Vec<Rect> = blocks.iter().map(|&b| page.blocks[b].bbox).collect();
    let top = boxes.iter().map(|r| r.top).fold(f32::INFINITY, f32::min);
    let bottom = boxes
        .iter()
        .map(|r| r.bottom)
        .fold(f32::NEG_INFINITY, f32::max);
    let left = boxes.iter().map(|r| r.left).fold(f32::INFINITY, f32::min);
    let right = boxes
        .iter()
        .map(|r| r.right)
        .fold(f32::NEG_INFINITY, f32::max);
    let top_of = |row: &Vec<Cell>| {
        row.iter()
            .flatten()
            .flatten()
            .map(|w| w.bbox.top)
            .fold(f32::INFINITY, f32::min)
    };
    let mut added = Vec::new();
    for (i, b) in page.blocks.iter().enumerate() {
        let r = &b.bbox;
        if blocks.contains(&i)
            || !label(i)
            || b.lines.len() != 1
            || !(r.top > top && r.bottom < bottom && r.left >= left && r.right <= right)
        {
            continue;
        }
        let at = rows.iter().position(|row| top_of(row) > r.top);
        let Some(at) = at.filter(|&k| k > *header && k > 0) else {
            continue;
        };
        let cell: Cell = vec![b.lines[0].words.clone()];
        let ncols = rows[at].len();
        rows.insert(at, vec![cell; ncols]);
        added.push(i);
    }
    blocks.extend(added);
    blocks.sort_unstable();
    (blocks, body)
}

// ---------------------------------------------------------------- candidates

#[derive(Clone, Copy)]
struct LineBox {
    block: usize,
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
    size: f32,
}

fn core(l: &crate::layout::Line) -> (f32, f32) {
    (
        l.baseline - CORE_ASCENT * l.size,
        l.baseline + CORE_DESCENT * l.size,
    )
}

fn v_overlap(a: (f32, f32), b: (f32, f32)) -> f32 {
    a.1.min(b.1) - a.0.max(b.0)
}

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Side-by-side blocks linked into one candidate, with the extent of their line cores.
struct Group {
    blocks: Vec<usize>,
    top: f32,
    bottom: f32,
    left: f32,
    right: f32,
    size: f32,
}

/// Groups of block indices (ascending) that may form a table. Blocks of `extra` only
/// join a group whose extent contains them. `rules` are the page's horizontal rules and
/// `tag_table` gives the tagged table holding every word of a block
/// ([`RULED_MERGE_GAP`]).
fn candidates(
    blocks: &[Block],
    ids: &[usize],
    extra: &[usize],
    rules: &[Rect],
    tag_table: impl Fn(usize) -> Option<u32>,
) -> Vec<Vec<usize>> {
    let line_boxes = |ids: &[usize]| -> Vec<LineBox> {
        ids.iter()
            .flat_map(|&b| {
                blocks[b].lines.iter().map(move |l| {
                    let (top, bottom) = core(l);
                    LineBox {
                        block: b,
                        top,
                        bottom,
                        left: l.bbox.left,
                        right: l.bbox.right,
                        size: l.size,
                    }
                })
            })
            .collect()
    };
    let boxes = line_boxes(ids);
    let extra_boxes = line_boxes(extra);
    if boxes.len() > MAX_LINES {
        return Vec::new();
    }
    // Union-find over positions in `ids`.
    let pos = |b: usize| ids.iter().position(|&x| x == b).unwrap_or(0);
    let mut parent: Vec<usize> = (0..ids.len()).collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            if a.block == b.block {
                continue;
            }
            let min = a.size.min(b.size);
            let disjoint = a.right <= b.left || b.right <= a.left;
            if disjoint && v_overlap((a.top, a.bottom), (b.top, b.bottom)) > ROW_OVERLAP * min {
                let (x, y) = (
                    find(&mut parent, pos(a.block)),
                    find(&mut parent, pos(b.block)),
                );
                parent[x.max(y)] = x.min(y);
            }
        }
    }
    // Groups with two blocks or more, with their extent.
    let mut groups: Vec<Group> = Vec::new();
    for root in 0..ids.len() {
        let members: Vec<usize> = (0..ids.len())
            .filter(|&k| find(&mut parent, k) == root)
            .map(|k| ids[k])
            .collect();
        if members.len() < 2 {
            continue;
        }
        let bx = boxes.iter().filter(|b| members.contains(&b.block));
        let mut g = Group {
            blocks: members.clone(),
            top: f32::INFINITY,
            bottom: f32::NEG_INFINITY,
            left: f32::INFINITY,
            right: f32::NEG_INFINITY,
            size: 0.0,
        };
        for b in bx {
            g.top = g.top.min(b.top);
            g.bottom = g.bottom.max(b.bottom);
            g.left = g.left.min(b.left);
            g.right = g.right.max(b.right);
            g.size = g.size.max(b.size);
        }
        groups.push(g);
    }
    groups.sort_by(|a, b| a.top.total_cmp(&b.top));
    // Merge groups that follow each other closely and overlap horizontally.
    let mut merged: Vec<Group> = Vec::new();
    for g in groups {
        if let Some(m) = merged.last_mut()
            && g.left < m.right
            && m.left < g.right
            && {
                let size = m.size.max(g.size);
                let gap = g.top - m.bottom;
                let xs = (m.left.max(g.left), m.right.min(g.right));
                // Lines of other blocks in the gap (a wrapped cell's last line).
                let mut between = boxes.iter().filter(|b| {
                    !m.blocks.contains(&b.block)
                        && !g.blocks.contains(&b.block)
                        && b.bottom > m.bottom
                        && b.top < g.top
                        && b.left < xs.1
                        && b.right > xs.0
                });
                let tagged = one_tag_table(&m.blocks, &g.blocks, &tag_table)
                    .is_some_and(|t| between.clone().all(|b| tag_table(b.block) == Some(t)));
                gap <= MERGE_GAP * size
                    || tagged
                    || gap <= RULED_MERGE_GAP * size
                        && ruled_gap((m.bottom, g.top), xs, rules)
                        && boxed_rows(m, &g, size, rules)
                        && between.next().is_none()
            }
        {
            m.blocks.extend(g.blocks);
            m.top = m.top.min(g.top);
            m.bottom = m.bottom.max(g.bottom);
            m.left = m.left.min(g.left);
            m.right = m.right.max(g.right);
            m.size = m.size.max(g.size);
            continue;
        }
        merged.push(g);
    }
    // Absorb the other blocks lying inside a group's extent (a rowspan cell centred on
    // its own baseline, a lone continuation line).
    let mut out = Vec::new();
    for mut g in merged {
        for &b in ids.iter().chain(extra) {
            if g.blocks.contains(&b) {
                continue;
            }
            let mut bx = boxes.iter().chain(&extra_boxes).filter(|x| x.block == b);
            let inside = bx.clone().next().is_some()
                && bx.all(|x| {
                    x.top >= g.top - ROW_OVERLAP * g.size
                        && x.bottom <= g.bottom + ROW_OVERLAP * g.size
                        && x.left >= g.left - ROW_OVERLAP * g.size
                        && x.right <= g.right + ROW_OVERLAP * g.size
                });
            // Or a one-line block right below, inside the group's width and tagged in the
            // same table: a wrapped cell's last line under the last side-by-side row
            // (Google Docs, achado 039: 1.72 em under it, beyond `CONT_GAP`).
            let mut bx = boxes.iter().filter(|x| x.block == b);
            let tagged_below = bx.clone().count() == 1
                && bx.next().is_some_and(|x| {
                    x.top >= g.bottom - ROW_OVERLAP * x.size
                        && x.top - g.bottom <= RULED_MERGE_GAP * x.size
                        && x.left >= g.left - ROW_OVERLAP * x.size
                        && x.right <= g.right + ROW_OVERLAP * x.size
                })
                && one_tag_table(&g.blocks, &[b], &tag_table).is_some();
            if inside || tagged_below {
                g.blocks.push(b);
            }
        }
        // A wrapped cell's last line can fall below every other row (LibreOffice
        // kitchen-sink: `HTML` under `Impressão de página`): take a block right below
        // the group, starting where a line of the group starts, but not in the first
        // column (a caption or the next paragraph starts at the table's left edge).
        loop {
            let next = ids.iter().copied().find(|&b| {
                let mut bx = boxes.iter().filter(|x| x.block == b);
                !g.blocks.contains(&b)
                    && bx.clone().count() == 1
                    && bx.next().is_some_and(|x| {
                        let tol = CONT_ALIGN * x.size;
                        x.top >= g.bottom - ROW_OVERLAP * x.size
                            && x.top - g.bottom <= CONT_GAP * x.size
                            && x.left > g.left + tol
                            && x.right <= g.right + tol
                            && boxes.iter().any(|y| {
                                g.blocks.contains(&y.block) && (y.left - x.left).abs() <= tol
                            })
                    })
            });
            let Some(b) = next else { break };
            g.blocks.push(b);
            if let Some(x) = boxes.iter().find(|x| x.block == b) {
                g.bottom = g.bottom.max(x.bottom);
            }
        }
        g.blocks.sort_unstable();
        g.blocks.dedup();
        out.push(g.blocks);
    }
    out
}

/// A number as GPO prints it: [`is_numeric`] plus the en dash as a minus sign (`–6,535`,
/// Economic Indicators p. 39).
fn number_like(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || ".,%+-−–()$€R/".contains(c))
}

/// Share of the words of `ids` that are numbers (a digit, no letter), 0 without words.
fn numeric_share(blocks: &[Block], ids: &[usize]) -> f32 {
    let words: Vec<&Word> = ids
        .iter()
        .filter_map(|&b| blocks.get(b))
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.words)
        .filter(|w| w.len > 0)
        .collect();
    let numeric = words.iter().filter(|w| number_like(&w.text)).count();
    if words.is_empty() {
        0.0
    } else {
        numeric as f32 / words.len() as f32
    }
}

/// Whether `upper` is the header (words) and `lower` the data (numbers) of one table:
/// the same x-extent within [`HEADER_DATA_OVERLAP`] of the narrower one.
fn header_then_data(blocks: &[Block], upper: &Table, lower: &Table) -> bool {
    let both_layout = matches!(
        (&upper.body, &lower.body),
        (Body::Layout { .. }, Body::Layout { .. })
    );
    let (Some(u), Some(l)) = (extent(blocks, &upper.blocks), extent(blocks, &lower.blocks)) else {
        return false;
    };
    let common = u.right.min(l.right) - u.left.max(l.left);
    let narrow = (u.right - u.left).min(l.right - l.left);
    let size = u.size.max(l.size);
    both_layout
        && narrow > 0.0
        && common >= HEADER_DATA_OVERLAP * narrow
        && l.top - u.bottom <= HEADER_DATA_GAP * size
        && l.top >= u.bottom
        && numeric_share(blocks, &upper.blocks) <= HEADER_NUMERIC_MAX
        && numeric_share(blocks, &lower.blocks) >= DATA_NUMERIC_MIN
        && row_count(blocks, &lower.blocks) >= MIN_MULTI_ROWS
}

/// Joins a header-only layout table with the data-only layout table right below it
/// ([`header_then_data`]), analysing the two together; the pair stays as it was when the
/// whole is not a table (a grid or a layout block: the grid is the better outcome).
fn join_header_data(page: &Page, tables: Vec<Table>) -> Vec<Table> {
    let mut out: Vec<Table> = Vec::new();
    for t in tables {
        if let Some(u) = out.last()
            && header_then_data(&page.blocks, u, &t)
        {
            let blocks: Vec<usize> = {
                let mut b = u.blocks.clone();
                b.extend(&t.blocks);
                b.sort_unstable();
                b.dedup();
                b
            };
            let lines: Vec<(usize, &crate::layout::Line)> = blocks
                .iter()
                .flat_map(|&b| page.blocks[b].lines.iter().map(move |l| (b, l)))
                .collect();
            if let Some(body) = analyze(&lines, &page.rules) {
                out.pop();
                out.push(Table { blocks, body });
                continue;
            }
        }
        out.push(t);
    }
    out
}

/// Core extent of the lines of `ids`, with the dominant (largest) size.
fn extent(blocks: &[Block], ids: &[usize]) -> Option<Group> {
    let mut g = Group {
        blocks: ids.to_vec(),
        top: f32::INFINITY,
        bottom: f32::NEG_INFINITY,
        left: f32::INFINITY,
        right: f32::NEG_INFINITY,
        size: 0.0,
    };
    for l in ids
        .iter()
        .filter_map(|&b| blocks.get(b))
        .flat_map(|b| &b.lines)
    {
        let (top, bottom) = core(l);
        g.top = g.top.min(top);
        g.bottom = g.bottom.max(bottom);
        g.left = g.left.min(l.bbox.left);
        g.right = g.right.max(l.bbox.right);
        g.size = g.size.max(l.size);
    }
    (g.size > 0.0).then_some(g)
}

/// Distinct baselines (within [`BASELINE_TOL`]) of the lines of `ids`.
fn row_count(blocks: &[Block], ids: &[usize]) -> usize {
    let mut ys: Vec<(f32, f32)> = ids
        .iter()
        .filter_map(|&b| blocks.get(b))
        .flat_map(|b| &b.lines)
        .map(|l| (l.baseline, l.size))
        .collect();
    ys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut n = 0;
    let mut last: Option<f32> = None;
    for (y, size) in ys {
        if last.is_none_or(|l| y - l > BASELINE_TOL * size) {
            n += 1;
            last = Some(y);
        }
    }
    n
}

/// Whether `upper` and `lower` (upper above) are boxed rows of one ruled grid: rules
/// cover their common width above `upper` and below `lower`, within
/// [`RULED_MERGE_GAP`].
fn boxed_rows(upper: &Group, lower: &Group, size: f32, rules: &[Rect]) -> bool {
    let xs = (upper.left.max(lower.left), upper.right.min(lower.right));
    let reach = RULED_MERGE_GAP * size;
    ruled_gap((upper.top - reach, upper.top), xs, rules)
        && ruled_gap((lower.bottom, lower.bottom + reach), xs, rules)
}

/// The tagged table holding every block of `a` and `b` (`tag_table`: the table of a
/// block whose words are all cells of one `Table` element).
fn one_tag_table(
    a: &[usize],
    b: &[usize],
    tag_table: impl Fn(usize) -> Option<u32>,
) -> Option<u32> {
    let mut it = a.iter().chain(b).map(|&i| tag_table(i));
    let first = it.next()??;
    it.all(|t| t == Some(first)).then_some(first)
}

/// Whether horizontal rules lying between `ys.0` and `ys.1` (top-origin) cover
/// [`RULED_COVER`] of the x-range `xs`.
fn ruled_gap(ys: (f32, f32), xs: (f32, f32), rules: &[Rect]) -> bool {
    let (x0, x1) = xs;
    if x1.is_nan() || x0.is_nan() || x1 <= x0 {
        return false;
    }
    let mut spans: Vec<(f32, f32)> = rules
        .iter()
        .filter(|r| r.top >= ys.0 && r.bottom <= ys.1)
        .map(|r| (r.left.max(x0), r.right.min(x1)))
        .filter(|(a, b)| b > a)
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered = 0.0;
    let mut end = x0;
    for (a, b) in spans {
        let a = a.max(end);
        if b > a {
            covered += b - a;
            end = b;
        }
    }
    covered >= RULED_COVER * (x1 - x0)
}

// ---------------------------------------------------------------- grid

/// A physical row: lines on one baseline (several blocks), words left to right.
struct Phys {
    baseline: f32,
    words: Vec<Word>,
    /// Gaps (left, right) between side-by-side lines of different blocks on this row:
    /// where grouping split the row.
    splits: Vec<(f32, f32)>,
}

fn phys_rows(lines: &[(usize, &crate::layout::Line)]) -> Vec<Phys> {
    let mut ls: Vec<&(usize, &crate::layout::Line)> = lines.iter().collect();
    ls.sort_by(|a, b| a.1.baseline.total_cmp(&b.1.baseline));
    let mut rows: Vec<(f32, Vec<&(usize, &crate::layout::Line)>)> = Vec::new();
    for x in ls {
        match rows.last_mut() {
            Some((base, v)) if x.1.baseline - *base <= BASELINE_TOL * x.1.size => v.push(x),
            _ => rows.push((x.1.baseline, vec![x])),
        }
    }
    rows.into_iter()
        .map(|(baseline, mut v)| {
            v.sort_by(|a, b| a.1.bbox.left.total_cmp(&b.1.bbox.left));
            let splits = v
                .windows(2)
                .filter(|p| p[0].0 != p[1].0 && p[0].1.bbox.right <= p[1].1.bbox.left)
                .map(|p| (p[0].1.bbox.right, p[1].1.bbox.left))
                .collect();
            let mut words: Vec<Word> = v.iter().flat_map(|x| x.1.words.iter().cloned()).collect();
            words.sort_by(|a, b| a.bbox.left.total_cmp(&b.bbox.left));
            Phys {
                baseline,
                words,
                splits,
            }
        })
        .collect()
}

/// Dominant size, weighted by characters.
fn dominant_size(rows: &[Phys]) -> f32 {
    let mut sizes: Vec<(f32, usize)> = Vec::new();
    for w in rows.iter().flat_map(|r| &r.words) {
        match sizes.iter_mut().find(|(s, _)| (s - w.size).abs() < 0.05) {
            Some((_, n)) => *n += w.len.max(1),
            None => sizes.push((w.size, w.len.max(1))),
        }
    }
    sizes
        .iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.total_cmp(&a.0)))
        .map_or(0.0, |(s, _)| *s)
}

/// x-ranges free of ink on every row, at least `min` wide: (left, right) of each gap.
fn gutters(rows: &[Phys], min: f32) -> Vec<(f32, f32)> {
    let mut spans: Vec<(f32, f32)> = rows
        .iter()
        .flat_map(|r| &r.words)
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| (w.bbox.left, w.bbox.right))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::new();
    let mut reach = f32::NEG_INFINITY;
    for (l, r) in spans {
        if reach.is_finite() && l - reach >= min {
            out.push((reach, l));
        }
        reach = reach.max(r);
    }
    out
}

/// Column index of a word: boundaries are the gutter middles.
fn column_of(w: &Word, bounds: &[f32]) -> usize {
    let x = w.bbox.center_x();
    bounds.iter().take_while(|&&b| x > b).count()
}

/// Physical rows split into columns: `cells[row][col]` = words left to right.
fn split_cols(rows: &[Phys], bounds: &[f32]) -> Vec<Vec<Vec<Word>>> {
    rows.iter()
        .map(|r| {
            let mut cols = vec![Vec::new(); bounds.len() + 1];
            for w in &r.words {
                cols[column_of(w, bounds)].push(w.clone());
            }
            cols
        })
        .collect()
}

fn is_numeric(words: &[Word]) -> bool {
    let mut digit = false;
    for c in words.iter().flat_map(|w| w.text.chars()) {
        if c.is_ascii_digit() {
            digit = true;
        } else if !".,%+-−()$€R/".contains(c) {
            return false;
        }
    }
    digit
}

/// Baselines of the physical rows with text in column `c`.
fn filled<'a>(
    rows: &'a [Phys],
    cols: &'a [Vec<Vec<Word>>],
    c: usize,
) -> impl Iterator<Item = f32> + 'a {
    rows.iter()
        .zip(cols)
        .filter(move |(_, cs)| cs.get(c).is_some_and(|ws| !ws.is_empty()))
        .map(|(r, _)| r.baseline)
}

/// Logical rows as ranges of physical rows.
fn logical_rows(rows: &[Phys], cols: &[Vec<Vec<Word>>], size: f32) -> Vec<(usize, usize)> {
    let ncols = cols.first().map_or(0, Vec::len);
    // Line steps inside each column.
    let mut steps = Vec::new();
    for c in 0..ncols {
        let mut prev: Option<f32> = None;
        for b in filled(rows, cols, c) {
            if let Some(p) = prev
                && b - p > MIN_STEP * size
            {
                steps.push(b - p);
            }
            prev = Some(b);
        }
    }
    steps.sort_by(f32::total_cmp);
    let (Some(&s_min), Some(&s_med)) = (steps.first(), steps.get(steps.len() / 2)) else {
        return (0..rows.len()).map(|r| (r, r)).collect();
    };
    if s_med > GAPPED_RATIO * s_min {
        // Cells: per column, lines chained at the in-cell pitch; rows: overlaps.
        let mut spans: Vec<(f32, f32)> = Vec::new();
        for c in 0..ncols {
            let mut cur: Option<(f32, f32)> = None;
            for b in filled(rows, cols, c) {
                cur = match cur {
                    Some((t, e)) if b - e <= CELL_CHAIN * s_min => Some((t, b)),
                    Some(span) => {
                        spans.push(span);
                        Some((b, b))
                    }
                    None => Some((b, b)),
                };
            }
            spans.extend(cur);
        }
        let mut cores: Vec<(f32, f32)> = spans
            .iter()
            .map(|(t, e)| (t - CORE_ASCENT * size, e + CORE_DESCENT * size))
            .collect();
        cores.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut bands: Vec<(f32, f32)> = Vec::new();
        for c in cores {
            match bands.last_mut() {
                Some(b) if c.0 < b.1 => b.1 = b.1.max(c.1),
                _ => bands.push(c),
            }
        }
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            let band = bands
                .iter()
                .position(|b| row.baseline >= b.0 && row.baseline <= b.1);
            match (out.last_mut(), band) {
                (Some(last), Some(k)) if band_of(&bands, rows, last.0) == Some(k) => last.1 = r,
                _ => out.push((r, r)),
            }
        }
        return out;
    }
    // Same pitch everywhere: continuation rows join the row above.
    let mut out: Vec<(usize, usize)> = Vec::new();
    for r in 0..rows.len() {
        let cont = out.last().is_some_and(|&(a, b)| {
            let here = &cols[r];
            let filled = |c: usize| (a..=b).any(|k| !cols[k][c].is_empty());
            here.first().is_some_and(Vec::is_empty)
                && here
                    .iter()
                    .enumerate()
                    .all(|(c, ws)| ws.is_empty() || filled(c) && !is_numeric(ws))
        });
        match out.last_mut() {
            Some(last) if cont => last.1 = r,
            _ => out.push((r, r)),
        }
    }
    out
}

fn band_of(bands: &[(f32, f32)], rows: &[Phys], r: usize) -> Option<usize> {
    let b = rows.get(r)?.baseline;
    bands.iter().position(|x| b >= x.0 && b <= x.1)
}

/// Cells of the logical rows: `grid[row][col]` = lines of words.
fn cells(cols: &[Vec<Vec<Word>>], logical: &[(usize, usize)]) -> Vec<Vec<Cell>> {
    let ncols = cols.first().map_or(0, Vec::len);
    logical
        .iter()
        .map(|&(a, b)| {
            (0..ncols)
                .map(|c| {
                    (a..=b)
                        .filter(|&r| !cols[r][c].is_empty())
                        .map(|r| cols[r][c].clone())
                        .collect()
                })
                .collect()
        })
        .collect()
}

/// Left, right and centre edges of a non-empty cell.
fn cell_edges(cell: &Cell) -> Option<(f32, f32)> {
    let ws = cell.iter().flatten();
    let l = ws.clone().map(|w| w.bbox.left).reduce(f32::min)?;
    let r = ws.map(|w| w.bbox.right).reduce(f32::max)?;
    Some((l, r))
}

#[derive(Clone, Copy, Default, Debug)]
struct Aligned {
    left: bool,
    right: bool,
    center: bool,
}

fn alignment(grid: &[Vec<Cell>], c: usize, tol: f32) -> Aligned {
    // A cell of laid-flat turned text is placed by its glyphs' extent across their
    // reading direction, which neither starts nor ends where a flat cell's text would:
    // it is no evidence of alignment either way (achado 047). It still belongs to the
    // column, which was found by the empty stripes.
    let edges: Vec<(f32, f32)> = grid
        .iter()
        .filter(|row| {
            row.get(c)
                .is_none_or(|cell| !cell.iter().flatten().all(|w| w.flat))
        })
        .filter_map(|row| row.get(c).and_then(cell_edges))
        .collect();
    if edges.len() < 2 {
        return Aligned::default();
    }
    let spread = |f: &dyn Fn(&(f32, f32)) -> f32| {
        let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
        for e in &edges {
            lo = lo.min(f(e));
            hi = hi.max(f(e));
        }
        hi - lo
    };
    Aligned {
        left: spread(&|e| e.0) <= tol,
        right: spread(&|e| e.1) <= tol,
        center: spread(&|e| (e.0 + e.1) / 2.0) <= tol,
    }
}

/// Alignment of each column from its cells' edges; a column whose non-empty cells below
/// the `head` header rows are all numbers leans right.
fn column_aligns(grid: &[Vec<Cell>], ncols: usize, head: usize, tol: f32) -> Vec<Align> {
    (0..ncols)
        .map(|c| {
            let a = alignment(grid, c, tol);
            // A column with nothing below the header has no numbers to lean on (achado
            // 043: a colour column of empty cells).
            let body: Vec<&Cell> = grid
                .iter()
                .skip(head)
                .filter_map(|row| row.get(c))
                .filter(|x| !x.is_empty())
                .collect();
            let numeric = !body.is_empty() && body.iter().all(|x| x.iter().all(|l| is_numeric(l)));
            match (a.left, a.right, a.center) {
                (_, true, _) if numeric => Align::Right,
                (true, _, _) => Align::Left,
                (false, true, _) => Align::Right,
                (false, false, true) => Align::Center,
                _ if numeric => Align::Right,
                _ => Align::Left,
            }
        })
        .collect()
}

/// Rows with text in both columns `a` and `b`.
fn both(grid: &[Vec<Cell>], a: usize, b: usize) -> usize {
    grid.iter()
        .filter(|row| {
            row.get(a).is_some_and(|x| !x.is_empty()) && row.get(b).is_some_and(|x| !x.is_empty())
        })
        .count()
}

/// Columns with a label in the header row and nothing below it, which a report writes
/// when no row of the page has a value for them (achado 059: a wide JasperReports
/// statement with one column empty on 9 of its 10 pages). Such a column never has
/// [`MIN_BOTH`] rows with text, so its boundaries cannot be judged by its own cells. It
/// counts as a column only when
/// - the header row has a label in every column but the first (the corner may be empty):
///   a stray word at the end of a first line that is not a header makes no column; and
/// - its label is a cell gap ([`LINE_SPLIT_GAP`]) away from the labels beside it: two
///   words of one label do not become two columns.
///
/// The first column is never one: an empty first column is how a wrapped row looks.
fn blank_columns(grid: &[Vec<Cell>], ncols: usize) -> Vec<bool> {
    let none = vec![false; ncols];
    let Some((head, body)) = grid.split_first() else {
        return none;
    };
    if body.len() < MIN_BOTH || head.iter().skip(1).any(Vec::is_empty) {
        return none;
    }
    let size = |cell: &Cell| cell.iter().flatten().map(|w| w.size).fold(0.0, f32::max);
    let apart = |a: &Cell, b: &Cell| match (cell_edges(a), cell_edges(b)) {
        (Some(l), Some(r)) => r.0 - l.1 > LINE_SPLIT_GAP * size(a).max(size(b)),
        _ => true,
    };
    let blank: Vec<bool> = (0..ncols)
        .map(|c| {
            c > 0
                && body.iter().all(|r| r.get(c).is_none_or(Vec::is_empty))
                && head.get(c).is_some_and(|label| {
                    head.get(c - 1).is_none_or(|l| apart(l, label))
                        && head.get(c + 1).is_none_or(|r| apart(label, r))
                })
        })
        .collect();
    // Two columns with values at least, or there is no grid to add the blank ones to.
    if blank.iter().filter(|&&b| !b).count() < 2 {
        return none;
    }
    blank
}

/// Whether the boundary between columns `c` and `c + 1` is supported (variant C). Next to
/// a blank column ([`blank_columns`]) the columns with values on its two sides are judged
/// instead; after the last column with values there is nothing left to judge.
fn supported(grid: &[Vec<Cell>], c: usize, blank: &[bool], tol: f32, min: usize) -> bool {
    let full = |k: &usize| !blank.get(*k).copied().unwrap_or(false);
    let Some(l) = (0..=c).rev().find(full) else {
        return false;
    };
    let Some(r) = (c + 1..blank.len()).find(full) else {
        return true;
    };
    if both(grid, l, r) < min {
        return false;
    }
    let last = !(r + 1..blank.len()).any(|k| full(&k));
    let a = alignment(grid, l, tol);
    let b = alignment(grid, r, tol);
    a.right || a.center || a.left && l > 0 || b.left || b.center || b.right && !last
}

/// A cell line holds two words farther apart than a cell gap: a column boundary that
/// some spanning row hides from the empty-stripe rule.
fn has_inner_gap(cell: &Cell) -> bool {
    cell.iter().any(|line| {
        line.windows(2)
            .any(|p| p[1].bbox.left - p[0].bbox.right > LINE_SPLIT_GAP * p[0].size.max(p[1].size))
    })
}

/// The grid of some physical rows, after validation: the surviving gutters, the cells
/// and whether a boundary was rejected.
struct Solved {
    gaps: Vec<(f32, f32)>,
    grid: Vec<Vec<Cell>>,
    rejected: bool,
}

impl Solved {
    /// A grid can be emitted: no rejected boundary, ≥ 2 columns, ≥ 3 logical rows and no
    /// cell hiding a cell gap.
    fn certain(&self, min: usize) -> bool {
        !self.rejected
            && !self.gaps.is_empty()
            && self.grid.len() >= min
            && !self.grid.iter().flatten().any(has_inner_gap)
    }

    /// Column alignments of a certain grid (its first row is the header).
    fn align(&self, tol: f32) -> Vec<Align> {
        column_aligns(&self.grid, self.gaps.len() + 1, 1, tol)
    }
}

/// Columns, logical rows and boundary validation (variant C of achado 006, plus the
/// partitioned rules of [`RuleRows`]) over `rows`, starting from the empty stripes.
/// `min` is the rows with text on both sides a boundary needs ([`MIN_BOTH`], or
/// [`MIN_LEADER_ROWS`] for leader rows).
fn solve(rows: &[Phys], size: f32, tol: f32, rules: &RuleRows, min: usize) -> Solved {
    let mut gaps = gutters(rows, MIN_GUTTER * size);
    // With fewer rows than [`MIN_BOTH`] (leader rows) a word gap can be a stripe by
    // chance (`65 or older` over `65 or older`): only stripes where the grouping split
    // that many rows into blocks are boundaries.
    if min < MIN_BOTH {
        gaps.retain(|g| {
            rows.iter()
                .filter(|r| r.splits.iter().any(|s| s.0 < g.1 && g.0 < s.1))
                .count()
                >= min
        });
    }
    // A stripe that every partitioned rule crosses is not a column boundary (achado
    // 030: Chrome and Word break their rules at every column boundary).
    let before = gaps.len();
    gaps.retain(|g| !rules.denies(*g, size));
    let mut rejected = gaps.len() != before;
    let grid = loop {
        let bounds: Vec<f32> = gaps.iter().map(|(l, r)| (l + r) / 2.0).collect();
        let cols = split_cols(rows, &bounds);
        let logical = logical_rows(rows, &cols, size);
        let grid = cells(&cols, &logical);
        let blank = blank_columns(&grid, bounds.len() + 1);
        // The weakest unsupported boundary goes first (fewest rows with text on both
        // sides, then the narrowest). A boundary the rules confirm stays.
        let bad = (0..bounds.len())
            .filter(|&c| !supported(&grid, c, &blank, tol, min) && !rules.confirms(gaps[c], size))
            .min_by(|&x, &y| {
                both(&grid, x, x + 1)
                    .cmp(&both(&grid, y, y + 1))
                    .then((gaps[x].1 - gaps[x].0).total_cmp(&(gaps[y].1 - gaps[y].0)))
            });
        match bad {
            Some(c) => {
                gaps.remove(c);
                rejected = true;
            }
            None => break grid,
        }
    };
    Solved {
        gaps,
        grid,
        rejected,
    }
}

fn analyze(lines: &[(usize, &crate::layout::Line)], rules: &[Rect]) -> Option<Body> {
    let rows = phys_rows(lines);
    let min = min_rows(&rows);
    if rows.iter().filter(|r| !r.splits.is_empty()).count() < min {
        return None;
    }
    let size = dominant_size(&rows);
    if size <= 0.0 {
        return None;
    }
    let tol = (ALIGN_EM * size).max(ALIGN_MIN_PT);
    let gaps = gutters(&rows, MIN_GUTTER * size);
    // Grouping split the rows of a table at its cell gaps, so the splits fall in the
    // empty stripes. Prose with fragments split off justified lines has its splits
    // anywhere (arXiv 2509.23299 references: `“Tf-gridnet:` 1.4 em after `Watanabe,`,
    // while the only stripe is the hanging indent of the labels).
    let in_gutter = |s: &(f32, f32)| gaps.iter().any(|g| s.0 < g.1 && g.0 < s.1);
    if rows
        .iter()
        .filter(|r| r.splits.iter().any(in_gutter))
        .count()
        < min
    {
        return None;
    }
    let rules = RuleRows::new(rules, &rows, size);
    let solved = solve(&rows, size, tol, &rules, min.min(MIN_BOTH));
    if solved.certain(min) {
        return Some(Body::Grid {
            align: solved.align(tol),
            rows: solved.grid,
            header: 1,
        });
    }
    if let Some(body) = spanned_header(&rows, size, tol, &rules) {
        return Some(body);
    }
    let mut rows: Vec<Vec<Word>> = rows.into_iter().map(|r| r.words).collect();
    attach_merged_labels(&mut rows, size);
    Some(Body::Layout { rows })
}

// ---------------------------------------------------------------- rules

/// Two segments of one rule row touch (a joint at a column boundary) when the gap
/// between them is at most this (pt). Chrome: 0.0–0.1 pt between per-column segments
/// (hard-tables, kitchen-sink); Word: 0.0 pt between a cell segment and the next one
/// (arXiv 2509.09931). A booktabs `\cmidrule` row leaves 9.3 pt between groups (arXiv
/// 2509.23299), which is not a joint.
pub const JOINT_GAP: f32 = 1.0;

/// Rules within this distance (em) above the first baseline or below the last one
/// belong to the table: booktabs `\toprule` sits 1.3 em above the header baseline
/// (arXiv 2509.23299), Chrome's top border 0.5 em above the cap height.
pub const RULE_REACH: f32 = 2.0;

/// A partitioned rule row confirms a boundary when it has a joint inside the stripe;
/// this many rows are needed, and as many rows crossing the stripe without a joint
/// deny it (one row alone could be the border of a column-spanning cell, Word).
pub const RULE_ROWS: usize = 2;

/// The horizontal rules of one table, by row (same y within [`JOINT_GAP`]), each row
/// a list of segments left to right.
struct RuleRows {
    rows: Vec<(f32, Vec<(f32, f32)>)>,
}

impl RuleRows {
    fn new(rules: &[Rect], rows: &[Phys], size: f32) -> Self {
        let (Some(top), Some(bottom)) = (rows.first(), rows.last()) else {
            return RuleRows { rows: Vec::new() };
        };
        let words = rows.iter().flat_map(|r| &r.words);
        let left = words
            .clone()
            .map(|w| w.bbox.left)
            .fold(f32::INFINITY, f32::min);
        let right = words
            .map(|w| w.bbox.right)
            .fold(f32::NEG_INFINITY, f32::max);
        let (y0, y1) = (
            top.baseline - RULE_REACH * size,
            bottom.baseline + RULE_REACH * size,
        );
        let mut rs: Vec<&Rect> = rules
            .iter()
            .filter(|r| {
                let y = (r.top + r.bottom) / 2.0;
                y >= y0 && y <= y1 && r.left < right && left < r.right
            })
            .collect();
        rs.sort_by(|a, b| a.top.total_cmp(&b.top).then(a.left.total_cmp(&b.left)));
        let mut out: Vec<(f32, Vec<(f32, f32)>)> = Vec::new();
        for r in rs {
            let y = (r.top + r.bottom) / 2.0;
            match out.last_mut() {
                Some((ry, segs)) if (y - *ry).abs() <= JOINT_GAP => segs.push((r.left, r.right)),
                _ => out.push((y, vec![(r.left, r.right)])),
            }
        }
        for (_, segs) in &mut out {
            segs.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        RuleRows { rows: out }
    }

    /// Partitioned rows (segments that touch, [`JOINT_GAP`]), with their joints (x).
    fn partitioned(&self) -> impl Iterator<Item = (&[(f32, f32)], Vec<f32>)> {
        self.rows.iter().filter_map(|(_, segs)| {
            let joints: Vec<f32> = segs
                .windows(2)
                .filter(|p| (p[1].0 - p[0].1).abs() <= JOINT_GAP)
                .map(|p| (p[0].1 + p[1].0) / 2.0)
                .collect();
            (!joints.is_empty()).then_some((segs.as_slice(), joints))
        })
    }

    /// Partitioned rows with a joint in the stripe `g`.
    fn breaks(&self, g: (f32, f32), size: f32) -> usize {
        let tol = ALIGN_EM * size;
        self.partitioned()
            .filter(|(_, js)| js.iter().any(|&x| x >= g.0 - tol && x <= g.1 + tol))
            .count()
    }

    fn confirms(&self, g: (f32, f32), size: f32) -> bool {
        self.breaks(g, size) >= RULE_ROWS
    }

    /// Partitioned rows run one segment across the stripe and none breaks there.
    fn denies(&self, g: (f32, f32), size: f32) -> bool {
        let crossing = self
            .partitioned()
            .filter(|(segs, _)| segs.iter().any(|s| s.0 < g.0 && s.1 > g.1))
            .count();
        crossing >= RULE_ROWS && self.breaks(g, size) == 0
    }

    /// Rule segments strictly between the baselines `y0` and `y1`.
    fn segments_between(&self, y0: f32, y1: f32) -> impl Iterator<Item = (f32, f32)> + '_ {
        self.rows
            .iter()
            .filter(move |(y, _)| *y > y0 && *y < y1)
            .flat_map(|(_, segs)| segs.iter().copied())
    }
}

// ---------------------------------------------------------------- spanned header

/// Physical rows above the body that may hold column-group labels (arXiv 2509.23299
/// Table 1: the group labels and, 0.6 em lower, the vertically centred `System` and
/// `Type`, over the sub-labels).
pub const MAX_HEADER_ROWS: usize = 3;

/// A label spans a group of columns when its centre is within this (em) of the centre
/// of the group's content (decision 0009). Measured 0.00–0.01 em on the three groups
/// of arXiv 2509.23299 Table 1 (`\multicolumn{3}{c}`).
pub const CENTER_TOL: f32 = 0.5;

/// A rule segment under a label marks its group when its ends are within this (em) of
/// the group's content edges: `\cmidrule` sits 0.13 em outside the content in arXiv
/// 2509.23299 (it can span the column boxes: `\tabcolsep` 6 pt is 0.6 em at 10 pt).
pub const RULE_ALIGN: f32 = 1.0;

/// Runs of words of a row closer than a cell gap: the labels of a header row.
fn runs(words: &[Word], size: f32) -> Vec<Vec<Word>> {
    let mut out: Vec<Vec<Word>> = Vec::new();
    for w in words {
        match out.last_mut() {
            Some(r)
                if r.last()
                    .is_some_and(|p| w.bbox.left - p.bbox.right <= LINE_SPLIT_GAP * size) =>
            {
                r.push(w.clone())
            }
            _ => out.push(vec![w.clone()]),
        }
    }
    out
}

/// A two-level header whose group labels span columns (decision 0009). When the whole
/// candidate is not a certain grid, its first `k` physical rows are set aside: the rest
/// must be a certain grid (its first row holds the sub-labels), and every label of the
/// `k` rows must fall in one column or span a group of columns it is centred on (or
/// that a rule underlines), with a sub-label under every spanned column. Spans are
/// inferred only in the header: a merged body cell still gives a layout.
fn spanned_header(rows: &[Phys], size: f32, tol: f32, rules: &RuleRows) -> Option<Body> {
    for k in 1..=MAX_HEADER_ROWS {
        if rows.len() < k + MIN_MULTI_ROWS {
            break;
        }
        let (head, body) = rows.split_at(k);
        let solved = solve(body, size, tol, rules, MIN_BOTH);
        if !solved.certain(MIN_MULTI_ROWS) {
            continue;
        }
        let Some(cells) = header_cells(head, body, &solved, size, tol, rules) else {
            continue;
        };
        let ncols = solved.gaps.len() + 1;
        let Some(mut grid) = flatten(k, ncols, k, &cells) else {
            continue;
        };
        let align = solved.align(tol);
        grid.extend(solved.grid);
        return Some(Body::Grid {
            align,
            rows: grid,
            header: k + 1,
        });
    }
    None
}

/// The labels of the header rows `head` placed on the columns of `solved` (the grid of
/// `body`), or `None` when a label fits no column or group, two labels claim one
/// column, or no label spans columns.
fn header_cells(
    head: &[Phys],
    body: &[Phys],
    solved: &Solved,
    size: f32,
    tol: f32,
    rules: &RuleRows,
) -> Option<Vec<SpanCell<Cell>>> {
    let ncols = solved.gaps.len() + 1;
    // Content extent of each column of the grid.
    let ext: Vec<(f32, f32)> = (0..ncols)
        .map(|c| {
            let ws = solved
                .grid
                .iter()
                .filter_map(|r| r.get(c))
                .flatten()
                .flatten();
            let l = ws
                .clone()
                .map(|w| w.bbox.left)
                .fold(f32::INFINITY, f32::min);
            let r = ws.map(|w| w.bbox.right).fold(f32::NEG_INFINITY, f32::max);
            (l, r)
        })
        .collect();
    if ext.iter().any(|e| e.0 >= e.1) {
        return None;
    }
    let bounds: Vec<f32> = solved.gaps.iter().map(|(a, b)| (a + b) / 2.0).collect();
    let sub = solved.grid.first()?;
    let sub_base = body.first()?.baseline;
    let mut out = Vec::new();
    let mut spans = false;
    for (i, row) in head.iter().enumerate() {
        let mut taken = vec![false; ncols];
        for run in runs(&row.words, size) {
            let l = run
                .iter()
                .map(|w| w.bbox.left)
                .fold(f32::INFINITY, f32::min);
            let r = run
                .iter()
                .map(|w| w.bbox.right)
                .fold(f32::NEG_INFINITY, f32::max);
            // Overlaps below the alignment tolerance are not coverage (`Without Reverb`
            // starts 0.2 pt before the end of `SIG ↑` on its left).
            let covered: Vec<usize> = (0..ncols)
                .filter(|&c| l < ext[c].1 - tol && ext[c].0 + tol < r)
                .collect();
            let (c, d) = match (covered.first(), covered.last()) {
                (Some(&lo), Some(&hi)) if lo < hi => {
                    let ruled = |g: (usize, usize)| {
                        rules.segments_between(row.baseline, sub_base).any(|s| {
                            (s.0 - ext[g.0].0).abs() <= RULE_ALIGN * size
                                && (s.1 - ext[g.1].1).abs() <= RULE_ALIGN * size
                        })
                    };
                    let g = group_of(&ext, (l, r), (lo, hi), size, ruled)?;
                    // Every spanned column has its own sub-label.
                    if (g.0..=g.1).any(|c| sub.get(c).is_none_or(Vec::is_empty)) {
                        return None;
                    }
                    spans = true;
                    g
                }
                (Some(&c), _) => (c, c),
                // In a gutter: the column of its centre.
                _ => {
                    let c = bounds.iter().take_while(|&&b| (l + r) / 2.0 > b).count();
                    (c, c)
                }
            };
            let claim = taken.get_mut(c..=d)?;
            if claim.iter().any(|&t| t) {
                return None;
            }
            claim.iter_mut().for_each(|t| *t = true);
            out.push(SpanCell {
                row: i,
                col: c,
                row_span: 1,
                col_span: d - c + 1,
                content: vec![run],
            });
        }
    }
    spans.then_some(out)
}

/// The group of columns (first, last) of a label over the columns `covered`: among the
/// groups containing them, the one whose content centre is closest to the label's,
/// within [`CENTER_TOL`], or underlined by a rule (`ruled`).
fn group_of(
    ext: &[(f32, f32)],
    label: (f32, f32),
    covered: (usize, usize),
    size: f32,
    ruled: impl Fn((usize, usize)) -> bool,
) -> Option<(usize, usize)> {
    let centre = (label.0 + label.1) / 2.0;
    let mut best: Option<((usize, usize), f32)> = None;
    for c in 0..=covered.0 {
        for d in covered.1..ext.len() {
            let off = ((ext[c].0 + ext[d].1) / 2.0 - centre).abs();
            let ok = off <= CENTER_TOL * size || ruled((c, d));
            // The narrowest group wins: a symmetric table puts the centre of the whole
            // table on the centre of its middle group too (arXiv 2509.23299: columns
            // 2–10 and 5–7 are both centred under `Without Reverb`).
            let better = best.is_none_or(|((bc, bd), o)| (d - c, off) < (bd - bc, o));
            if ok && better {
                best = Some(((c, d), off));
            }
        }
    }
    best.map(|(g, _)| g)
}

// ---------------------------------------------------------------- page breaks

/// How far apart (em) the left edges of two parts of one table may be, and the word
/// starts of a repeated header row. Parts of one table sit at the same x on both pages
/// (LaTeX `longtable`, Chrome: 0.00 pt, achado 027); the tolerance only absorbs
/// rounding.
pub const PART_X_TOL: f32 = 0.5;

/// One page's part of a table cut by page breaks, in the joined coordinates: rows whose
/// baseline is at or below `from` come from this part, and `offset` was added to their
/// y coordinates so the part continues the one above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shift {
    pub from: f32,
    pub offset: f32,
    /// The part opened with the table's header again (Chrome `thead`, `longtable`), which
    /// the join dropped. Without it the part's page has no header of its own.
    pub repeats_header: bool,
}

/// A table joined across page breaks (achado 027).
#[derive(Clone, Debug, PartialEq)]
pub struct Joined {
    pub body: Body,
    /// One per part after the first, in page order.
    pub shifts: Vec<Shift>,
}

/// The part (0 = the first page) a word of [`Joined::body`] comes from, and the word
/// back in its page's coordinates.
pub fn locate(shifts: &[Shift], w: &Word) -> (usize, Word) {
    let k = shifts.iter().take_while(|s| w.baseline >= s.from).count();
    let mut w = w.clone();
    if let Some(s) = k.checked_sub(1).and_then(|i| shifts.get(i)) {
        shift_word(&mut w, -s.offset);
    }
    (k, w)
}

fn shift_word(w: &mut Word, dy: f32) {
    w.baseline += dy;
    w.bbox.top += dy;
    w.bbox.bottom += dy;
}

fn shift_line(l: &mut crate::layout::Line, dy: f32) {
    l.baseline += dy;
    l.bbox.top += dy;
    l.bbox.bottom += dy;
    l.words.iter_mut().for_each(|w| shift_word(w, dy));
}

/// The lines of a table, owned, with block ids made unique across pages.
fn table_lines(page: &Page, t: &Table, base: usize) -> Vec<(usize, crate::layout::Line)> {
    t.blocks
        .iter()
        .filter_map(|&b| page.blocks.get(b).map(|blk| (b, blk)))
        .flat_map(|(b, blk)| blk.lines.iter().map(move |l| (base + b, l.clone())))
        .collect()
}

fn row_text(r: &Phys) -> String {
    r.words
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn left_edge(rows: &[Phys]) -> Option<f32> {
    rows.iter()
        .flat_map(|r| &r.words)
        .map(|w| w.bbox.left)
        .reduce(f32::min)
}

/// Leading rows of `next` that repeat the leading rows of `first` (a header repeated
/// on the new page): same text, words starting at the same x. One of the rows needs two
/// words at least, so a lone word cannot pass for a header; a lone word is fine inside
/// a longer header (LaTeX T3: `Indicador`, centred on its two header rows, is a physical
/// row of its own between them).
fn repeated_header(first: &[Phys], next: &[Phys], tol: f32) -> usize {
    let k = first
        .iter()
        .zip(next)
        .take_while(|(a, b)| {
            a.words.len() == b.words.len()
                && row_text(a) == row_text(b)
                && a.words
                    .iter()
                    .zip(&b.words)
                    .all(|(x, y)| (x.bbox.left - y.bbox.left).abs() <= tol)
        })
        .count();
    if first[..k].iter().any(|r| r.words.len() >= 2) {
        k
    } else {
        0
    }
}

/// Same columns: as many empty stripes, each overlapping its counterpart.
fn same_gutters(a: &[Phys], b: &[Phys], size: f32) -> bool {
    let (ga, gb) = (gutters(a, MIN_GUTTER * size), gutters(b, MIN_GUTTER * size));
    !ga.is_empty()
        && ga.len() == gb.len()
        && ga.iter().zip(&gb).all(|(x, y)| x.0 < y.1 && y.0 < x.1)
}

/// Joins the parts of a table cut by page breaks, one per page in page order. The
/// caller checks the placement (each part ends its page, the next one opens the
/// following page); this checks that every part continues the table:
///
/// - its leading rows repeat the table's leading rows (header repeated on each page:
///   pandoc's `longtable`, Chrome's `thead`); those rows are dropped; or
/// - without a repeated header, it has the same empty stripes (columns) as the table so
///   far;
///
/// and in both cases its left edge is within [`PART_X_TOL`] of the table's. Each part
/// is moved below the previous one (by the step between its header and its first row,
/// or the largest row step of the table) and the whole is analysed again, so a part too
/// short to be a grid on its own (Chrome T5: header and one row) joins the grid.
///
/// `None` when a part does not continue the table, when the whole is not a table, or
/// when a part was a grid and the whole is not one with the same columns (better two
/// right tables than one wrong).
pub fn join(parts: &[(&Page, &Table)]) -> Option<Joined> {
    let (&(p0, t0), rest) = parts.split_first()?;
    if rest.is_empty() {
        return None;
    }
    if let Some(j) = tagged::join(parts) {
        return Some(j);
    }
    let mut base = p0.blocks.len();
    let mut acc = table_lines(p0, t0, 0);
    let mut shifts = Vec::new();
    for &(p, t) in rest {
        let refs = |v: &[(usize, crate::layout::Line)]| -> Vec<Phys> {
            let r: Vec<(usize, &crate::layout::Line)> = v.iter().map(|(b, l)| (*b, l)).collect();
            phys_rows(&r)
        };
        let first = refs(&acc);
        let mut lines = table_lines(p, t, base);
        base += p.blocks.len();
        let next = refs(&lines);
        let size = dominant_size(&first);
        if size <= 0.0 {
            return None;
        }
        let tol = PART_X_TOL * size;
        let (Some(l0), Some(l1)) = (left_edge(&first), left_edge(&next)) else {
            return None;
        };
        if (l0 - l1).abs() > tol {
            return None;
        }
        let k = repeated_header(&first, &next, tol);
        if k == 0 && !same_gutters(&first, &next, size) {
            return None;
        }
        // The first row kept, and the step that puts it below the table so far.
        let kept = next.get(k)?;
        let step = match k.checked_sub(1).and_then(|i| next.get(i)) {
            Some(h) => kept.baseline - h.baseline,
            None => first
                .windows(2)
                .chain(next.windows(2))
                .map(|w| w[1].baseline - w[0].baseline)
                .reduce(f32::max)
                .unwrap_or(0.0)
                .max(MIN_STEP * size),
        };
        let last = first.last()?.baseline;
        let offset = last + step - kept.baseline;
        // Drop the header lines: everything on the header's baselines.
        let cut = kept.baseline - BASELINE_TOL * size;
        lines.retain(|(_, l)| l.baseline >= cut);
        lines.iter_mut().for_each(|(_, l)| shift_line(l, offset));
        shifts.push(Shift {
            from: last + step - BASELINE_TOL * size,
            offset,
            repeats_header: k > 0,
        });
        acc.extend(lines);
    }
    let refs: Vec<(usize, &crate::layout::Line)> = acc.iter().map(|(b, l)| (*b, l)).collect();
    // Rules are per page and the parts were moved: none are used here.
    let body = analyze(&refs, &[])?;
    let cols = |b: &Body| match b {
        Body::Grid { align, .. } => Some(align.len()),
        Body::Layout { .. } => None,
    };
    let joined = cols(&body);
    for &(_, t) in parts {
        if let Some(n) = cols(&t.body)
            && joined != Some(n)
        {
            return None;
        }
    }
    Some(Joined { body, shifts })
}

/// Moves a vertically merged label into the first row it spans, so a layout block reads
/// `Margem  21,0 …` / `18,4 …` instead of putting the label below the values (Chrome)
/// or after the last row on the page (LaTeX, the table cut by a page break).
///
/// A row is such a label when every word of it lies left of every word of the row above
/// (the row above has an empty first column), it is at most [`MERGED_LABEL_STEP`] below
/// that row, and the row below, if any, also leaves the label's x-range empty. Anything
/// else (a wrapped first cell under a filled one, a label a full pitch down) stays.
fn attach_merged_labels(rows: &mut Vec<Vec<Word>>, size: f32) {
    let left = |r: &[Word]| r.iter().map(|w| w.bbox.left).reduce(f32::min);
    let right = |r: &[Word]| r.iter().map(|w| w.bbox.right).reduce(f32::max);
    let base = |r: &[Word]| r.first().map(|w| w.baseline);
    let mut i = 1;
    while i < rows.len() {
        let label = &rows[i];
        let above = &rows[i - 1];
        let fits = (|| {
            let (lr, ab) = (right(label)?, left(above)?);
            let step = base(label)? - base(above)?;
            let below_clear = rows
                .get(i + 1)
                .is_none_or(|b| left(b).is_some_and(|bl| bl > lr));
            Some(lr < ab && (0.0..=MERGED_LABEL_STEP * size).contains(&step) && below_clear)
        })()
        .unwrap_or(false);
        if fits {
            let mut label = rows.remove(i);
            label.append(&mut rows[i - 1]);
            rows[i - 1] = label;
        } else {
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Line, Rect, Region, Style, TagCell};

    const SIZE: f32 = 10.0;

    /// Words of `text` from `x` on `base`: glyphs 0.5 em wide, spaces 0.25 em.
    fn words(text: &str, x: f32, base: f32) -> Vec<Word> {
        let mut out = Vec::new();
        let mut x = x;
        for t in text.split(' ') {
            let w = 0.5 * SIZE * t.chars().count() as f32;
            out.push(Word {
                text: t.into(),
                bbox: Rect::new(x, base - 0.9 * SIZE, x + w, base + 0.25 * SIZE),
                baseline: base,
                size: SIZE,
                font: "Serif".into(),
                style: Style::default(),
                glued: false,
                len: t.chars().count(),
                chars: 0..0,
                figure: None,
                flat: false,
            });
            x += w + 0.25 * SIZE;
        }
        out
    }

    /// A laid-flat header (turned text) is no alignment evidence: its x-extent depends
    /// on the substituted font's ascent and descent, which differ between platforms
    /// (achado 047). The same column with an ordinary header 0.9 pt off is not aligned.
    #[test]
    fn a_flat_header_does_not_break_column_alignment() {
        let cell = |text: &str, x: f32, flat: bool| -> Cell {
            let mut ws = words(text, x, 100.0);
            ws.iter_mut().for_each(|w| w.flat = flat);
            vec![ws]
        };
        let body = |x: f32| vec![cell("0,71", x, false)];
        let col = |head: Cell| vec![vec![head], body(222.0), body(222.0), body(222.0)];
        assert!(alignment(&col(cell("Pr", 222.9, true)), 0, ALIGN_MIN_PT).left);
        assert!(!alignment(&col(cell("Pr", 222.9, false)), 0, ALIGN_MIN_PT).left);
    }

    fn line(text: &str, x: f32, base: f32) -> Line {
        let ws = words(text, x, base);
        let bbox = ws.iter().skip(1).fold(ws[0].bbox, |a, w| a.union(&w.bbox));
        Line {
            words: ws,
            bbox,
            baseline: base,
            size: SIZE,
            style: Style::default(),
        }
    }

    /// A block from (text, x, baseline) lines.
    fn block(lines: &[(&str, f32, f32)]) -> Block {
        let lines: Vec<Line> = lines.iter().map(|&(t, x, b)| line(t, x, b)).collect();
        let bbox = lines
            .iter()
            .skip(1)
            .fold(lines[0].bbox, |a, l| a.union(&l.bbox));
        Block {
            lines,
            bbox,
            size: SIZE,
            style: Style::default(),
            region: 0,
        }
    }

    fn page(blocks: Vec<Block>) -> Page {
        Page {
            number: 1,
            width: 600.0,
            height: 800.0,
            regions: vec![Region {
                rect: Rect::new(50.0, 50.0, 550.0, 750.0),
                band: 0,
                column: 0,
                columns: 1,
            }],
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            tag_cells: Vec::new(),
            frame: crate::layout::frame::Frame::upright(600.0, 800.0),
        }
    }

    fn texts(cell: &Cell) -> String {
        cell.iter()
            .flatten()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// x of a right-aligned text ending at `right`.
    fn r(text: &str, right: f32) -> f32 {
        right - 0.5 * SIZE * text.chars().count() as f32
    }

    /// Rows 12 pt apart (1.2 em, the LaTeX pitch), from y = 100.
    fn y(i: usize) -> f32 {
        100.0 + 12.0 * i as f32
    }

    fn grid(t: &Table) -> (&[Align], Vec<Vec<String>>) {
        match &t.body {
            Body::Grid { align, rows, .. } => (
                align,
                rows.iter()
                    .map(|row| row.iter().map(texts).collect())
                    .collect(),
            ),
            Body::Layout { .. } => panic!("expected a grid, got a layout"),
        }
    }

    fn column(v: &[&str], x: impl Fn(&str) -> f32) -> Block {
        let ls: Vec<(&str, f32, f32)> = v
            .iter()
            .enumerate()
            .map(|(i, t)| (*t, x(t), y(i)))
            .collect();
        block(&ls)
    }

    /// GPO Economic Indicators p. 14: the column header (words, side by side) ends 2.2 em
    /// above the first data row (numbers), farther than [`MERGE_GAP`], and the two
    /// came out as two layout blocks.
    fn header_and_data(gap_rows: f32, data_rows: usize) -> Page {
        let head = |t: &str, x: f32| block(&[(t, x, 100.0), ("workers", x, 112.0)]);
        let num = |x: f32, base: f32| {
            let ls: Vec<(String, f32, f32)> = (0..data_rows)
                .map(|i| (format!("{}.{}", 3 + i, i), x, base + 12.0 * i as f32))
                .collect();
            block(
                &ls.iter()
                    .map(|(t, x, b)| (t.as_str(), *x, *b))
                    .collect::<Vec<_>>(),
            )
        };
        let base = 112.0 + gap_rows;
        page(vec![
            head("Period", 50.0),
            head("Men", 150.0),
            head("Women", 250.0),
            num(50.0, base),
            num(150.0, base),
            num(250.0, base),
        ])
    }

    fn layout_pair() -> Vec<Table> {
        let layout = |blocks: Vec<usize>| Table {
            blocks,
            body: Body::Layout { rows: Vec::new() },
        };
        vec![layout(vec![0, 1, 2]), layout(vec![3, 4, 5])]
    }

    #[test]
    fn a_header_only_layout_joins_the_data_below_it() {
        let p = header_and_data(33.0, 4);
        let out = join_header_data(&p, layout_pair());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].blocks, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn header_and_data_stay_apart_when_far_or_when_the_data_is_one_row() {
        // 8 em of white space: another table.
        let p = header_and_data(100.0, 4);
        assert_eq!(join_header_data(&p, layout_pair()).len(), 2);
        // One row of numbers under words (the axis of a chart): not a table's data.
        let p = header_and_data(33.0, 1);
        assert_eq!(join_header_data(&p, layout_pair()).len(), 2);
    }

    #[test]
    fn a_grid_below_a_header_is_left_alone() {
        let p = header_and_data(33.0, 4);
        let mut t = layout_pair();
        t[1].body = Body::Grid {
            align: vec![Align::Left],
            rows: Vec::new(),
            header: 1,
        };
        assert_eq!(join_header_data(&p, t).len(), 2);
    }

    #[test]
    fn three_columns_left_right_left() {
        // Name | number (right-aligned) | note, one block per column, as grouping
        // makes them.
        let p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita", "Tijolo"], |_| 50.0),
            column(&["Qtd", "120", "18", "22", "9.500"], |t| r(t, 200.0)),
            column(&["Unidade", "sacos", "m3", "m3", "unidades"], |_| 220.0),
        ]);
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        assert_eq!(ts[0].blocks, vec![0, 1, 2]);
        let (align, rows) = grid(&ts[0]);
        assert_eq!(align, [Align::Left, Align::Right, Align::Left]);
        assert_eq!(rows[0], ["Item", "Qtd", "Unidade"]);
        assert_eq!(rows[4], ["Tijolo", "9.500", "unidades"]);
    }

    /// Two label rows with dot leaders and their values in one block (IRS 1040-ES
    /// 2026 p. 2, the leader 0.7 em after the label): a table although it has fewer than [`MIN_MULTI_ROWS`] rows; the
    /// same rows without leaders are not.
    #[test]
    fn two_rows_with_dot_leaders_are_a_table() {
        let dots = ". . . . . . . . . .";
        let blocks = |leader: &str| {
            let mut bs = vec![
                block(&[("65 or older or blind", 50.0, y(0))]),
                block(&[("$2,050", 300.0, y(0)), ("$4,100", 300.0, y(1))]),
                block(&[(format!("65 or older and blind {leader}").trim(), 50.0, y(1))]),
            ];
            if !leader.is_empty() {
                bs.insert(1, block(&[(dots, 147.0, y(0))]));
            }
            page(bs)
        };
        let ts = detect(&blocks(dots), |_| true);
        assert_eq!(ts.len(), 1);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(rows.len(), 2);
        assert!(rows[0][0].starts_with("65 or older or blind"), "{rows:?}");
        assert_eq!(
            rows[1].last().map(String::as_str),
            Some("$4,100"),
            "{rows:?}"
        );
        assert!(detect(&blocks(""), |_| true).is_empty());
    }

    #[test]
    fn justified_paragraph_is_not_a_table() {
        let p = page(vec![block(&[
            (
                "Responsabilidades extraordinariamente desproporcionais",
                50.0,
                y(0),
            ),
            (
                "inconstitucionalidades procedimentos administrativos",
                50.0,
                y(1),
            ),
            (
                "otorrinolaringologista paralelepipedos desenvolvimento",
                50.0,
                y(2),
            ),
            ("superintendencia regional fundamentalmente", 50.0, y(3)),
        ])]);
        assert!(detect(&p, |_| true).is_empty());
    }

    #[test]
    fn fragments_split_off_prose_lines_are_not_a_table() {
        // Full lines with a word split off at a wide justified gap on three rows, at
        // different x: the splits fall in no empty stripe (arXiv references).
        let bs = vec![
            block(&[
                ("aaaa bbbb cccc dddd", 50.0, y(0)),
                ("aaaa bbbb cccc dddd eeee ffff gggg hhhh", 50.0, y(1)),
                ("aaaa bbbb", 50.0, y(2)),
                ("aaaa bbbb cccc dddd eeee ffff gggg hhhh", 50.0, y(3)),
                ("aaaa bbbb cccc", 50.0, y(4)),
            ]),
            block(&[("xx", 170.0, y(0))]),
            block(&[("yy", 120.0, y(2))]),
            block(&[("zz", 140.0, y(4))]),
        ];
        assert!(detect(&page(bs), |_| true).is_empty());
    }

    #[test]
    fn continuation_rows_join_but_empty_first_cells_with_numbers_do_not() {
        // Uniform pitch (LaTeX, LibreOffice). The `Goias` row has an empty first cell
        // and a number: a row of its own. The `x` row only has text under a filled
        // cell of the row above: a continuation.
        let p = page(vec![
            block(&[
                ("Regiao", 50.0, y(0)),
                ("Sul", 50.0, y(1)),
                ("Norte", 50.0, y(4)),
            ]),
            block(&[
                ("Estado", 120.0, y(0)),
                ("Parana", 120.0, y(1)),
                ("Goias", 120.0, y(2)),
                ("Bahia", 120.0, y(4)),
            ]),
            block(&[
                ("Total", r("Total", 260.0), y(0)),
                ("10", r("10", 260.0), y(1)),
                ("20", r("20", 260.0), y(2)),
                ("40", r("40", 260.0), y(4)),
            ]),
            block(&[
                ("Nota", 280.0, y(0)),
                ("Documento de", 280.0, y(1)),
                ("escritorio", 280.0, y(2)),
                ("x", 280.0, y(3)),
                ("fim", 280.0, y(4)),
            ]),
        ]);
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[2], ["", "Goias", "20", "escritorio x"]);
        assert_eq!(rows[3], ["Norte", "Bahia", "40", "fim"]);
    }

    #[test]
    fn wrapped_cells_with_a_smaller_pitch_make_one_row() {
        // Chrome: lines inside a cell 13.5 pt apart, rows 30 pt apart, the short cells
        // centred vertically on the wrapped one (half a line off its baselines).
        let first = block(&[
            ("Etapa", 50.0, 100.0),
            ("1", 50.0, 136.75),
            ("2", 50.0, 170.0),
            ("3", 50.0, 200.0),
        ]);
        let second = block(&[
            ("Descricao", 100.0, 100.0),
            ("Levantamento dos", 100.0, 130.0),
            ("documentos antigos", 100.0, 143.5),
            ("Digitalizacao", 100.0, 170.0),
            ("Publicacao", 100.0, 200.0),
        ]);
        let third = block(&[
            ("Prazo", 250.0, 100.0),
            ("15 dias", 250.0, 136.75),
            ("30 dias", 250.0, 170.0),
            ("5 dias", 250.0, 200.0),
        ]);
        let ts = detect(&page(vec![first, second, third]), |_| true);
        assert_eq!(ts.len(), 1);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(rows.len(), 4);
        assert_eq!(
            rows[1],
            ["1", "Levantamento dos documentos antigos", "15 dias"]
        );
    }

    #[test]
    fn a_cell_spanning_a_boundary_gives_a_layout() {
        // `sem investimento` covers the gutter between two number columns: that stripe
        // is gone, and the other rows hide a cell gap inside one column.
        let a = |t: &str| r(t, 150.0);
        let b = |t: &str| r(t, 210.0);
        let p = page(vec![
            column(
                &["Indicador", "Receita", "Despesa", "Investimento", "Margem"],
                |_| 50.0,
            ),
            block(&[("2023", a("2023"), y(0)), ("1.240,5", a("1.240,5"), y(1))]),
            block(&[("2024", b("2024"), y(0)), ("1.318,2", b("1.318,2"), y(1))]),
            block(&[("980,1", a("980,1"), y(2))]),
            block(&[("1.002,7", b("1.002,7"), y(2))]),
            block(&[("sem investimento", b("sem investimento"), y(3))]),
            block(&[("21,0", a("21,0"), y(4))]),
            block(&[("23,9", b("23,9"), y(4))]),
        ]);
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        let Body::Layout { rows } = &ts[0].body else {
            panic!("expected a layout");
        };
        assert_eq!(rows.len(), 5);
        assert_eq!(ts[0].blocks.len(), 8);
    }

    #[test]
    fn merged_labels_join_the_first_row_they_span() {
        let row = |t: &str, x: f32, b: f32| words(t, x, b);
        // Chrome: `Margem` 0.75 em below `21,0 …`, the second row 0.75 em further.
        let mut rows = vec![
            row("Receita 1,0", 10.0, 100.0),
            row("21,0 23,9", 100.0, 115.0),
            row("Margem", 10.0, 122.5),
            row("18,4 19,2", 100.0, 130.0),
        ];
        attach_merged_labels(&mut rows, SIZE);
        let text = |r: &Vec<Word>| r.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
        assert_eq!(rows.len(), 3);
        assert_eq!(text(&rows[1]), ["Margem", "21,0", "23,9"]);
        // LaTeX: the label is the last row on the page.
        let mut rows = vec![row("21,0 23,9", 100.0, 115.0), row("Margem", 10.0, 121.0)];
        attach_merged_labels(&mut rows, SIZE);
        assert_eq!(rows.len(), 1);
        // A full pitch down: a row of its own.
        let mut rows = vec![row("21,0 23,9", 100.0, 115.0), row("Total", 10.0, 127.0)];
        attach_merged_labels(&mut rows, SIZE);
        assert_eq!(rows.len(), 2);
        // The row below has a first cell: not a merged label.
        let mut rows = vec![
            row("21,0 23,9", 100.0, 115.0),
            row("Margem", 10.0, 121.0),
            row("Lucro 18,4", 10.0, 127.0),
        ];
        attach_merged_labels(&mut rows, SIZE);
        assert_eq!(rows.len(), 3);
    }

    #[test]
    fn ineligible_blocks_are_left_alone() {
        let p = page(vec![
            column(&["a", "b", "c"], |_| 50.0),
            column(&["1", "2", "3"], |_| 100.0),
        ]);
        assert_eq!(detect(&p, |_| true).len(), 1);
        assert!(detect(&p, |i| i != 1).is_empty());
    }

    /// A 3-column table page: header (if any) then rows, from row `from` of `y`.
    fn part(header: bool, items: &[(&str, &str, &str)], left: f32) -> Page {
        let mut rows: Vec<(&str, &str, &str)> = Vec::new();
        if header {
            rows.push(("Item", "Qtd", "Unidade"));
        }
        rows.extend_from_slice(items);
        let names: Vec<&str> = rows.iter().map(|r| r.0).collect();
        let qtys: Vec<&str> = rows.iter().map(|r| r.1).collect();
        let units: Vec<&str> = rows.iter().map(|r| r.2).collect();
        page(vec![
            column(&names, |_| left),
            column(&qtys, |t| r(t, left + 150.0)),
            column(&units, |_| left + 170.0),
        ])
    }

    fn only_table(p: &Page) -> Table {
        let mut ts = detect(p, |_| true);
        assert_eq!(ts.len(), 1);
        ts.remove(0)
    }

    #[test]
    fn a_repeated_header_is_dropped_when_parts_join() {
        let a = part(
            true,
            &[("Cimento", "120", "sacos"), ("Areia", "18", "m3")],
            50.0,
        );
        let b = part(
            true,
            &[("Brita", "22", "m3"), ("Tijolo", "9.500", "unidades")],
            50.0,
        );
        let (ta, tb) = (only_table(&a), only_table(&b));
        let j = join(&[(&a, &ta), (&b, &tb)]).expect("joined");
        let t = Table {
            blocks: Vec::new(),
            body: j.body.clone(),
        };
        let (align, rows) = grid(&t);
        assert_eq!(align, [Align::Left, Align::Right, Align::Left]);
        let firsts: Vec<&str> = rows.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(firsts, ["Item", "Cimento", "Areia", "Brita", "Tijolo"]);
        // Words of the second part go back to their page and coordinates.
        assert_eq!(j.shifts.len(), 1);
        let Body::Grid { rows: cells, .. } = &j.body else {
            unreachable!()
        };
        let brita = &cells[3][0][0][0];
        let (k, w) = locate(&j.shifts, brita);
        assert_eq!((k, w.baseline), (1, y(1)));
        let (k, w) = locate(&j.shifts, &cells[1][0][0][0]);
        assert_eq!((k, w.baseline), (0, y(1)));
    }

    #[test]
    fn without_a_header_parts_join_only_with_the_same_columns() {
        let a = part(
            true,
            &[("Cimento", "120", "sacos"), ("Areia", "18", "m3")],
            50.0,
        );
        let rows = [
            ("Brita", "22", "m3"),
            ("Tijolo", "9.500", "unidades"),
            ("Telha", "800", "unidades"),
        ];
        let b = part(false, &rows, 50.0);
        let (ta, tb) = (only_table(&a), only_table(&b));
        let j = join(&[(&a, &ta), (&b, &tb)]).expect("same columns");
        let t = Table {
            blocks: Vec::new(),
            body: j.body,
        };
        assert_eq!(grid(&t).1.len(), 6);
        // Other columns (the third one 40 pt further right): two tables.
        let mut c = part(false, &rows, 50.0);
        for l in &mut c.blocks[2].lines {
            shift_x(l, 40.0);
        }
        let tc = only_table(&c);
        assert!(join(&[(&a, &ta), (&c, &tc)]).is_none());
    }

    #[test]
    fn parts_at_another_x_do_not_join() {
        let a = part(
            true,
            &[("Cimento", "120", "sacos"), ("Areia", "18", "m3")],
            50.0,
        );
        let b = part(
            true,
            &[("Brita", "22", "m3"), ("Tijolo", "9.500", "unidades")],
            60.0,
        );
        let (ta, tb) = (only_table(&a), only_table(&b));
        assert!(join(&[(&a, &ta), (&b, &tb)]).is_none());
        assert!(join(&[(&a, &ta)]).is_none());
    }

    fn shift_x(l: &mut Line, dx: f32) {
        l.bbox.left += dx;
        l.bbox.right += dx;
        for w in &mut l.words {
            w.bbox.left += dx;
            w.bbox.right += dx;
        }
    }

    /// A group label centred across the column gutter, between the rows it groups,
    /// becomes a full-width row in place (NOAA KLM guide p. 4); a label
    /// above the first row stays out.
    #[test]
    fn a_group_label_between_rows_is_a_full_width_row() {
        let rows = [
            ("Yaw", "0"),
            ("Roll", "38"),
            ("Duration", "1.0"),
            ("Rate", "39"),
        ];
        let mut blocks = Vec::new();
        for (k, (a, b)) in rows.iter().enumerate() {
            let base = 100.0 + 11.0 * (k + usize::from(k >= 2)) as f32;
            blocks.push(block(&[(a, 80.0, base)]));
            blocks.push(block(&[(b, 260.0, base)]));
        }
        // Centred over the value column, wide enough to cover the gutter.
        blocks.push(block(&[("Data Sample Pulse", 185.0, 122.0)]));
        let title = blocks.len();
        blocks.push(block(&[("Heading", 80.0, 60.0)]));
        let p = page(blocks);
        let label = |i: usize| i >= title - 1;
        let ts = detect_labeled(&p, |i| i < title - 1, |_| false, label);
        assert_eq!(ts.len(), 1);
        assert!(ts[0].blocks.contains(&(title - 1)));
        assert!(!ts[0].blocks.contains(&title));
        let (_, g) = grid(&ts[0]);
        assert_eq!(g.len(), 5);
        assert_eq!(g[2], ["Data Sample Pulse", "Data Sample Pulse"]);
        assert_eq!(g[3], ["Duration", "1.0"]);
        // Without the label hook the label stays out of the table.
        let plain = detect_labeled(&p, |i| i < title - 1, |_| false, |_| false);
        assert_eq!(grid(&plain[0]).1.len(), 4);
    }

    #[test]
    fn a_monospace_cell_inside_a_table_joins_it() {
        let mut p = part(
            true,
            &[
                ("Cimento", "120", "sacos"),
                ("Areia", "18", "m3"),
                ("Brita", "22", "m3"),
            ],
            50.0,
        );
        // `cargo` in the unit column of row 2 is a code block of its own.
        let mut code = block(&[("cargo", 220.0, y(2))]);
        code.style.mono = true;
        for w in &mut code.lines[0].words {
            w.style.mono = true;
        }
        for l in &mut p.blocks[2].lines {
            if l.baseline == y(2) {
                l.words.clear();
            }
        }
        p.blocks[2].lines.retain(|l| !l.words.is_empty());
        p.blocks.push(code);
        let mono = |i: usize| p.blocks[i].style.mono;
        let ts = detect_with(&p, |i| !mono(i), mono);
        assert_eq!(ts.len(), 1);
        assert_eq!(ts[0].blocks, vec![0, 1, 2, 3]);
        assert_eq!(grid(&ts[0]).1[2], ["Areia", "18", "cargo"]);
        // Never a seed: code blocks side by side are not a table.
        let q = page(vec![
            {
                let mut b = column(&["a", "b", "c"], |_| 50.0);
                b.style.mono = true;
                b
            },
            {
                let mut b = column(&["1", "2", "3"], |_| 100.0);
                b.style.mono = true;
                b
            },
        ]);
        assert!(detect_with(&q, |_| false, |_| true).is_empty());
    }

    #[test]
    fn flatten_repeats_merged_cells_except_down_the_header() {
        let c = |row, col, row_span, col_span, t: &str| SpanCell {
            row,
            col,
            row_span,
            col_span,
            content: t.to_string(),
        };
        // hard-tables T3, without the middle rows.
        let cells = [
            c(0, 0, 2, 1, "Indicador"),
            c(0, 1, 1, 2, "1º sem."),
            c(1, 1, 1, 1, "2023"),
            c(1, 2, 1, 1, "2024"),
            c(2, 0, 1, 1, "Investimento"),
            c(2, 1, 1, 2, "sem"),
            c(3, 0, 2, 1, "Margem"),
            c(3, 1, 1, 1, "21,0"),
            c(3, 2, 1, 1, "23,9"),
            c(4, 1, 1, 1, "18,4"),
        ];
        let flat = flatten(5, 3, 2, &cells).expect("a grid");
        assert_eq!(flat[0], ["Indicador", "1º sem.", "1º sem."]);
        assert_eq!(flat[1], ["", "2023", "2024"]);
        assert_eq!(flat[2], ["Investimento", "sem", "sem"]);
        assert_eq!(flat[3], ["Margem", "21,0", "23,9"]);
        // The uncovered slot stays empty.
        assert_eq!(flat[4], ["Margem", "18,4", ""]);
        let headers: Vec<String> = (0..3)
            .map(|k| header_text(&[flat[0][k].as_str(), flat[1][k].as_str()]))
            .collect();
        assert_eq!(headers, ["Indicador", "1º sem. / 2023", "1º sem. / 2024"]);
        // Not a grid: overlap, outside, zero span.
        assert!(flatten(5, 3, 2, &[c(0, 0, 1, 2, "a"), c(0, 1, 1, 1, "b")]).is_none());
        assert!(flatten(2, 2, 1, &[c(1, 1, 2, 1, "a")]).is_none());
        assert!(flatten(2, 2, 1, &[c(0, 0, 0, 1, "a")]).is_none());
    }

    /// Gives every word of `p` one char carrying the tag cell `f` assigns it.
    fn tag(p: &mut Page, f: impl Fn(&Word) -> Option<TagCell>) {
        let mut chars = Vec::new();
        for b in &mut p.blocks {
            for l in &mut b.lines {
                for w in &mut l.words {
                    w.chars = chars.len()..chars.len() + 1;
                    chars.push(crate::layout::Char {
                        ch: 'x',
                        bbox: w.bbox,
                        ink: None,
                        baseline: w.baseline,
                        size: w.size,
                        font: w.font.clone(),
                        style: w.style,
                        generated: false,
                        kind: Default::default(),
                        source: crate::layout::CharSource {
                            struct_cell: f(w),
                            ..Default::default()
                        },
                        direction: Default::default(),
                    });
                }
            }
        }
        p.chars = chars;
    }

    type Tags = Vec<(&'static str, u32, u32, u32, u32)>;

    /// The page of `a_cell_spanning_a_boundary_gives_a_layout` plus a second `Margem`
    /// row, and the tag cell of each word: (text, row, cell, row span, col span).
    fn merged_page() -> (Page, Tags) {
        let a = |t: &str| r(t, 150.0);
        let b = |t: &str| r(t, 210.0);
        let p = page(vec![
            column(
                &["Indicador", "Receita", "Despesa", "Investimento", "Margem"],
                |_| 50.0,
            ),
            block(&[("2023", a("2023"), y(0)), ("1.240,5", a("1.240,5"), y(1))]),
            block(&[("2024", b("2024"), y(0)), ("1.318,2", b("1.318,2"), y(1))]),
            block(&[("980,1", a("980,1"), y(2))]),
            block(&[("1.002,7", b("1.002,7"), y(2))]),
            block(&[("sem investimento", b("sem investimento"), y(3))]),
            block(&[("21,0", a("21,0"), y(4)), ("18,4", a("18,4"), y(5))]),
            block(&[("23,9", b("23,9"), y(4)), ("19,2", b("19,2"), y(5))]),
        ]);
        let tags = vec![
            ("Indicador", 0, 0, 1, 1),
            ("2023", 0, 1, 1, 1),
            ("2024", 0, 2, 1, 1),
            ("Receita", 1, 0, 1, 1),
            ("1.240,5", 1, 1, 1, 1),
            ("1.318,2", 1, 2, 1, 1),
            ("Despesa", 2, 0, 1, 1),
            ("980,1", 2, 1, 1, 1),
            ("1.002,7", 2, 2, 1, 1),
            ("Investimento", 3, 0, 1, 1),
            ("sem", 3, 1, 1, 2),
            ("investimento", 3, 1, 1, 2),
            ("Margem", 4, 0, 2, 1),
            ("21,0", 4, 1, 1, 1),
            ("23,9", 4, 2, 1, 1),
            ("18,4", 5, 0, 1, 1),
            ("19,2", 5, 1, 1, 1),
        ];
        (p, tags)
    }

    fn cell_from(tags: &Tags, w: &Word) -> Option<TagCell> {
        let &(_, row, cell, row_span, col_span) = tags.iter().find(|t| t.0 == w.text)?;
        Some(TagCell {
            table: 0,
            row,
            cell,
            col_span,
            row_span,
            header: row == 0,
        })
    }

    fn is_layout(p: &Page) -> bool {
        matches!(detect(p, |_| true)[0].body, Body::Layout { .. })
    }

    #[test]
    fn tags_with_merged_cells_rebuild_the_grid() {
        let (mut p, tags) = merged_page();
        // Without tags: a layout block, as before.
        assert!(is_layout(&p));
        tag(&mut p, |w| cell_from(&tags, w));
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        let Body::Grid {
            align,
            rows,
            header,
        } = &ts[0].body
        else {
            panic!("expected a grid");
        };
        assert_eq!(*header, 1);
        assert_eq!(align, &[Align::Left, Align::Right, Align::Right]);
        let text: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(texts).collect()).collect();
        assert_eq!(
            text[3],
            ["Investimento", "sem investimento", "sem investimento"]
        );
        assert_eq!(text[4], ["Margem", "21,0", "23,9"]);
        assert_eq!(text[5], ["Margem", "18,4", "19,2"]);
    }

    #[test]
    fn tags_that_disagree_with_the_page_are_ignored() {
        // Cells of a row in the reverse order of the page.
        let (mut p, mut tags) = merged_page();
        for t in tags.iter_mut().filter(|t| t.1 == 1) {
            t.2 = 2 - t.2;
        }
        tag(&mut p, |w| cell_from(&tags, w));
        assert!(is_layout(&p));
        // A word outside any cell.
        let (mut p, tags) = merged_page();
        tag(&mut p, |w| {
            if w.text == "Receita" {
                None
            } else {
                cell_from(&tags, w)
            }
        });
        assert!(is_layout(&p));
        // No merged cell: the tags cannot explain why the geometry gave up.
        let (mut p, tags) = merged_page();
        tag(&mut p, |w| {
            cell_from(&tags, w).map(|mut c| {
                c.row_span = 1;
                c.col_span = 1;
                c
            })
        });
        assert!(is_layout(&p));
    }

    #[test]
    fn tags_without_empty_cells_confirm_the_geometric_grid() {
        // The tree has no element for an empty cell (Chrome; PDFium's per-page tree for
        // Typst and LibreOffice): a short row is placed by x.
        let grid_rows = [
            ["Estado", "Soja", "Feijão"],
            ["MT", "39", "512"],
            ["GO", "17", ""],
            ["MS", "13", "7"],
            ["PR", "21", "701"],
            ["RS", "18", "120"],
        ];
        let build = |skip: &[&str]| {
            let col = |k: usize| -> Vec<&str> {
                grid_rows
                    .iter()
                    .map(|r| r[k])
                    .filter(|t| !t.is_empty() && !skip.contains(t))
                    .collect()
            };
            // Rows keep their y even when a cell above is empty.
            let blk = |k: usize, x: &dyn Fn(&str) -> f32| {
                let lines: Vec<(&str, f32, f32)> = grid_rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| col(k).contains(&r[k]))
                    .map(|(i, r)| (r[k], x(r[k]), y(i)))
                    .collect();
                block(&lines)
            };
            page(vec![
                blk(0, &|_| 50.0),
                blk(1, &|t| r(t, 150.0)),
                blk(2, &|t| r(t, 210.0)),
            ])
        };
        let cell_of = |w: &Word| {
            let row = grid_rows
                .iter()
                .position(|r| r.contains(&w.text.as_str()))?;
            let cell = grid_rows[row]
                .iter()
                .filter(|t| !t.is_empty())
                .position(|t| *t == w.text)?;
            Some(TagCell {
                table: 0,
                row: row as u32,
                cell: cell as u32,
                col_span: 1,
                row_span: 1,
                header: row == 0,
            })
        };
        let mut p = build(&[]);
        let before = detect(&p, |_| true);
        tag(&mut p, cell_of);
        let after = detect(&p, |_| true);
        assert_eq!(grid(&before[0]).1, grid(&after[0]).1);
        assert_eq!(grid(&after[0]).1[2], ["GO", "17", ""]);
        // A short row whose only value is in the last column: it goes there.
        let mut q = build(&["13"]);
        let before = detect(&q, |_| true);
        tag(&mut q, |w| {
            cell_of(w).map(|mut c| {
                if w.text == "7" {
                    c.cell = 1;
                }
                c
            })
        });
        let after = detect(&q, |_| true);
        assert_eq!(grid(&before[0]).1, grid(&after[0]).1);
        assert_eq!(grid(&after[0]).1[3], ["MS", "", "7"]);
    }

    // ------------------------------------------------------------ achado 043

    /// A tagged table page: one block per cell, the cell's lines 12 pt apart, rows 40 pt
    /// apart from y = 100, columns at x = 50, 150, 300. `rows[r][c]` are the lines of a
    /// cell (none: an empty cell, present in the tree but with no word). Every cell is
    /// `TH` when `head(r)`; words are unique, so they find their cell by text.
    fn tagged_page(rows: &[Vec<Vec<&str>>], head: impl Fn(usize) -> bool) -> Page {
        const XS: [f32; 3] = [50.0, 150.0, 300.0];
        let mut blocks = Vec::new();
        let mut cells = Vec::new();
        for (r, row) in rows.iter().enumerate() {
            for (c, lines) in row.iter().enumerate() {
                cells.push(TagCell {
                    table: 0,
                    row: r as u32,
                    cell: c as u32,
                    col_span: 1,
                    row_span: 1,
                    header: head(r),
                });
                if lines.is_empty() {
                    continue;
                }
                let ls: Vec<(&str, f32, f32)> = lines
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (*t, XS[c], 100.0 + 40.0 * r as f32 + 12.0 * i as f32))
                    .collect();
                blocks.push(block(&ls));
            }
        }
        let mut p = page(blocks);
        let by_text = cells.clone();
        let spec: Vec<(String, usize)> = rows
            .iter()
            .enumerate()
            .flat_map(|(r, row)| {
                row.iter().enumerate().flat_map(move |(c, ls)| {
                    ls.iter()
                        .flat_map(|l| l.split(' '))
                        .map(move |w| (w.to_string(), r * 10 + c))
                })
            })
            .collect();
        tag(&mut p, |w| {
            let (_, key) = spec.iter().find(|(t, _)| *t == w.text)?;
            by_text
                .iter()
                .find(|t| (t.row * 10 + t.cell) as usize == *key)
                .copied()
        });
        p.tag_cells = cells;
        p
    }

    fn cell_texts(t: &Table) -> Vec<Vec<String>> {
        grid(t).1
    }

    #[test]
    fn an_empty_tag_cell_still_makes_the_grid_complete() {
        // A colour column: its cells have no words, only the header has.
        let rows = vec![
            vec![vec!["Nivel"], vec!["Cor"], vec!["Uso"]],
            vec![vec!["N0"], vec![], vec!["Urgente"]],
            vec![vec!["N1"], vec![], vec!["Data", "fixa"]],
            vec![vec!["N2"], vec![], vec!["Padrao"]],
        ];
        let p = tagged_page(&rows, |r| r == 0);
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        let (align, cells) = grid(&ts[0]);
        assert_eq!(align.len(), 3);
        assert_eq!(cells[0], ["Nivel", "Cor", "Uso"]);
        assert_eq!(cells[1], ["N0", "", "Urgente"]);
        assert_eq!(cells[2], ["N1", "", "Data fixa"]);
        // The empty column has no numbers to lean on.
        assert_eq!(align[1], Align::Left);
    }

    #[test]
    fn tagged_parts_join_by_rows_and_keep_wrapped_lines_in_their_cell() {
        let first = tagged_page(
            &[
                vec![vec!["Nivel"], vec!["Cor"], vec!["Uso"]],
                vec![vec!["N0"], vec![], vec!["Urgente"]],
                vec![vec!["N1"], vec![], vec!["Data", "fixa", "marcada"]],
            ],
            |r| r == 0,
        );
        // The next page repeats the header; its rows wrap at the pitch of the rows.
        let second = tagged_page(
            &[
                vec![vec!["Nivel"], vec!["Cor"], vec!["Uso"]],
                vec![vec!["N2"], vec![], vec!["Padrao", "geral"]],
                vec![vec!["N3"], vec![], vec!["Sem", "prazo"]],
            ],
            |r| r == 0,
        );
        let (t1, t2) = (detect(&first, |_| true), detect(&second, |_| true));
        let (t1, t2) = (&t1[0], &t2[0]);
        let j = join(&[(&first, t1), (&second, t2)]).expect("joined");
        let Body::Grid { rows, header, .. } = &j.body else {
            panic!("expected a grid");
        };
        assert_eq!(*header, 1);
        let text: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(texts).collect()).collect();
        assert_eq!(
            text,
            [
                ["Nivel", "Cor", "Uso"],
                ["N0", "", "Urgente"],
                ["N1", "", "Data fixa marcada"],
                ["N2", "", "Padrao geral"],
                ["N3", "", "Sem prazo"],
            ]
        );
        // The words of the second part are told apart and come back in page coordinates.
        assert_eq!(j.shifts.len(), 1);
        let w = &rows[3][0][0][0];
        let (part, back) = locate(&j.shifts, w);
        assert_eq!(part, 1);
        assert!((back.baseline - 100.0 - 40.0).abs() < 1e-3, "{back:?}");
        assert_eq!(locate(&j.shifts, &rows[2][0][0][0]).0, 0);
    }

    #[test]
    fn a_part_without_the_repeated_header_continues_the_table() {
        let first = tagged_page(
            &[
                vec![vec!["Nivel"], vec!["Cor"], vec!["Uso"]],
                vec![vec!["N0"], vec![], vec!["Urgente"]],
                vec![vec!["N1"], vec![], vec!["Normal"]],
            ],
            |r| r == 0,
        );
        // Google Docs does not repeat the header: the page starts on data rows.
        let second = tagged_page(
            &[
                vec![vec!["N2"], vec![], vec!["Padrao", "geral"]],
                vec![vec!["N3"], vec![], vec!["Sem", "prazo"]],
                vec![vec!["N4"], vec![], vec!["Ultimo"]],
            ],
            |_| false,
        );
        let (t1, t2) = (detect(&first, |_| true), detect(&second, |_| true));
        let j = join(&[(&first, &t1[0]), (&second, &t2[0])]).expect("joined");
        let Body::Grid { rows, header, .. } = &j.body else {
            panic!("expected a grid");
        };
        assert_eq!((rows.len(), *header), (6, 1));
        assert_eq!(texts(&rows[3][2]), "Padrao geral");
    }

    #[test]
    fn a_part_with_another_header_or_other_columns_is_not_joined_by_tags() {
        let first = tagged_page(
            &[
                vec![vec!["Nivel"], vec!["Cor"], vec!["Uso"]],
                vec![vec!["N0"], vec![], vec!["Urgente"]],
                vec![vec!["N1"], vec![], vec!["Normal"]],
            ],
            |r| r == 0,
        );
        let other = tagged_page(
            &[
                vec![vec!["Item"], vec!["Qtd"], vec!["Nota"]],
                vec![vec!["a"], vec!["1"], vec!["x"]],
                vec![vec!["b"], vec!["2"], vec!["y"]],
            ],
            |r| r == 0,
        );
        let (t1, t2) = (detect(&first, |_| true), detect(&other, |_| true));
        assert!(tagged::join(&[(&first, &t1[0]), (&other, &t2[0])]).is_none());
    }

    #[test]
    fn rows_of_a_part_are_not_rows_of_another_table() {
        // Two tables of the same page keep their own tag table: nothing outside the part.
        let first = tagged_page(
            &[
                vec![vec!["A"], vec!["B"], vec!["C"]],
                vec![vec!["a1"], vec!["b1"], vec!["c1"]],
                vec![vec!["a2"], vec!["b2"], vec!["c2"]],
            ],
            |r| r == 0,
        );
        let ts = detect(&first, |_| true);
        assert_eq!(cell_texts(&ts[0]).len(), 3);
        assert!(tagged::join(&[(&first, &ts[0])]).is_none());
    }

    // ------------------------------------------------------------ achado 030

    // ------------------------------------------------------------ achado 050

    #[test]
    fn leader_dot_columns_leave_the_grid() {
        // Form 1040-ES due dates: each dot of the leader is a word placed like a column.
        let cell = |t: &str, x: f32, y: f32| -> Cell {
            if t.is_empty() {
                Vec::new()
            } else {
                vec![words(t, x, y)]
            }
        };
        let row = |label: &str, dots: [&str; 2], date: &str, y: f32| {
            vec![
                cell(label, 0.0, y),
                cell(dots[0], 60.0, y),
                cell(dots[1], 70.0, y),
                cell(date, 90.0, y),
            ]
        };
        let mut body = Body::Grid {
            align: vec![Align::Left; 4],
            header: 1,
            rows: vec![
                row("1st payment", [".", "."], "April 15", 10.0),
                row("2nd payment", ["", "."], "June 15", 20.0),
                row("3rd payment", [".", "."], "Sept. 15", 30.0),
            ],
        };
        drop_leader_columns(&mut body);
        let Body::Grid { align, rows, .. } = &body else {
            panic!()
        };
        assert_eq!(align.len(), 2);
        assert_eq!(texts(&rows[2][1]), "Sept. 15");

        // A column of "." under a header label is data ("not available"): it stays.
        let mut stats = Body::Grid {
            align: vec![Align::Left; 3],
            header: 1,
            rows: vec![
                vec![
                    cell("Year", 0.0, 10.0),
                    cell("Exports", 50.0, 10.0),
                    cell("Imports", 90.0, 10.0),
                ],
                vec![
                    cell("2020", 0.0, 20.0),
                    cell(".", 50.0, 20.0),
                    cell("12", 90.0, 20.0),
                ],
            ],
        };
        let before = stats.clone();
        drop_leader_columns(&mut stats);
        assert_eq!(stats, before);
    }

    #[test]
    fn full_width_rows_leave_the_grid() {
        // Census Table A-4b: a caption cell and a notes cell over every column, a
        // section label in the body; flattened, each repeats in all three slots.
        let cell = |t: &str, x: f32, y: f32| -> Cell { vec![words(t, x, y)] };
        let caption = cell("Table A-4b. Measures", 0.0, 10.0);
        let label = cell("ALL RACES", 0.0, 40.0);
        let notes = cell("Footnotes at end", 0.0, 70.0);
        let mut body = Body::Grid {
            align: vec![Align::Left; 3],
            header: 2,
            rows: vec![
                vec![caption.clone(), caption.clone(), caption.clone()],
                vec![
                    cell("Year", 0.0, 20.0),
                    cell("Gini", 50.0, 20.0),
                    cell("Mean", 90.0, 20.0),
                ],
                vec![label.clone(), label.clone(), label.clone()],
                vec![
                    cell("1996", 0.0, 50.0),
                    cell("0.455", 50.0, 50.0),
                    cell("0", 90.0, 50.0),
                ],
                // Equal values in different places are data, not a spanning cell.
                vec![
                    cell("0", 0.0, 60.0),
                    cell("0", 50.0, 60.0),
                    cell("0", 90.0, 60.0),
                ],
                vec![notes.clone(), notes.clone(), notes.clone()],
            ],
        };
        let (above, below) = lift_full_width(&mut body);
        assert_eq!(above, vec![caption]);
        assert_eq!(below, vec![notes]);
        let Body::Grid { rows, header, .. } = &body else {
            panic!("grid");
        };
        assert_eq!(*header, 1);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[1], vec![label, Vec::new(), Vec::new()]);
        assert_eq!(rows[3].iter().filter(|c| !c.is_empty()).count(), 3);
    }

    #[test]
    fn a_lone_header_row_spanning_the_table_stays() {
        // With one header row, taking it out would turn the first data row into the
        // header.
        let cell = |t: &str, x: f32| -> Cell { vec![words(t, x, 10.0)] };
        let title = cell("Results", 0.0);
        let mut body = Body::Grid {
            align: vec![Align::Left; 2],
            header: 1,
            rows: vec![
                vec![title.clone(), title],
                vec![cell("a", 0.0), cell("b", 50.0)],
            ],
        };
        let before = body.clone();
        assert_eq!(lift_full_width(&mut body), (Vec::new(), Vec::new()));
        assert_eq!(body, before);
    }

    #[test]
    fn a_caption_in_one_cell_of_the_top_row_is_lifted() {
        // NOAA KLM guide p. 18: the structure tree puts the centred caption in the last
        // cell; the header is the next row.
        let cell = |t: &str, x: f32, y: f32| -> Cell { vec![words(t, x, y)] };
        let caption = cell("Table 3.2.1.4-3. HIRS/3 Functions.", 50.0, 0.0);
        let mut body = Body::Grid {
            align: vec![Align::Left; 2],
            header: 1,
            rows: vec![
                vec![Vec::new(), caption.clone()],
                vec![cell("Element", 0.0, 20.0), cell("Function", 50.0, 20.0)],
                vec![cell("0", 0.0, 30.0), cell("Channel 1", 50.0, 30.0)],
            ],
        };
        let (above, _) = lift_full_width(&mut body);
        assert_eq!(above, vec![caption]);
        let Body::Grid { rows, header, .. } = &body else {
            panic!("grid");
        };
        assert_eq!((*header, rows.len()), (1, 2));
        // A top row that is not a caption stays.
        let mut other = Body::Grid {
            align: vec![Align::Left; 2],
            header: 1,
            rows: vec![
                vec![Vec::new(), cell("Table 2 shows", 50.0, 0.0)],
                vec![cell("a", 0.0, 20.0), cell("b", 50.0, 20.0)],
                vec![cell("c", 0.0, 30.0), cell("d", 50.0, 30.0)],
            ],
        };
        let before = other.clone();
        lift_full_width(&mut other);
        assert_eq!(other, before);
    }

    #[test]
    fn flatten_repeats_spanning_values() {
        let c = |row, col, row_span, col_span, t: &str| SpanCell {
            row,
            col,
            row_span,
            col_span,
            content: vec![words(t, 0.0, 0.0)],
        };
        let cells = [
            c(0, 0, 2, 1, "Indicador"),
            c(0, 1, 1, 2, "1o"),
            c(1, 1, 1, 1, "2023"),
            c(1, 2, 1, 1, "2024"),
        ];
        // No header rows: the row span is repeated down.
        let g = flatten(2, 3, 0, &cells).expect("a grid");
        let t: Vec<Vec<String>> = g.iter().map(|r| r.iter().map(texts).collect()).collect();
        assert_eq!(
            t,
            [["Indicador", "1o", "1o"], ["Indicador", "2023", "2024"]]
        );
        let empty: [SpanCell<Cell>; 0] = [];
        assert_eq!(
            flatten(1, 2, 1, &empty),
            Some(vec![vec![Cell::new(), Cell::new()]])
        );
    }

    /// The header row of a grid's rendered rows, as the emitters build it.
    fn joined(rows: &[Vec<String>]) -> Vec<String> {
        let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
        (0..ncols)
            .map(|c| {
                let col: Vec<&str> = rows
                    .iter()
                    .map(|r| r.get(c).map_or("", String::as_str))
                    .collect();
                header_text(&col)
            })
            .collect()
    }

    #[test]
    fn header_rows_join_with_a_slash() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let rows = [
            s(&["", "With Reverb", "With Reverb"]),
            s(&["System", "", ""]),
            s(&["System", "SIG", "BAK"]),
        ];
        assert_eq!(
            joined(&rows),
            ["System", "With Reverb / SIG", "With Reverb / BAK"]
        );
        assert!(joined(&[]).is_empty());
    }

    /// Group labels on row 0 (`label_a` over columns 1–2, `Grupo dois` over 3–4),
    /// sub-labels on row 1, four body rows. Columns are left-aligned at 150, 200, 250
    /// and 300 (content 15 pt wide), the first one at 50.
    fn grouped(label_a: (&str, f32)) -> Page {
        let mut bs = vec![
            block(&[(label_a.0, label_a.1, y(0))]),
            block(&[("Grupo dois", 258.75, y(0))]),
            column(&["Nome", "a", "b", "c", "d"], |_| 50.0),
        ];
        // `column` starts at y(0): move the first column one row down.
        for l in &mut bs[2].lines {
            shift_y(l, 12.0);
        }
        for (i, x) in [150.0, 200.0, 250.0, 300.0].into_iter().enumerate() {
            let sub = ["SIG", "BAK", "SIG", "BAK"][i];
            let vals = ["1.0", "2.0", "3.0", "4.0"];
            let mut ls = vec![(sub, x, y(1))];
            ls.extend(vals.iter().enumerate().map(|(k, v)| (*v, x, y(k + 2))));
            bs.push(block(&ls));
        }
        page(bs)
    }

    fn shift_y(l: &mut Line, dy: f32) {
        l.baseline += dy;
        l.bbox.top += dy;
        l.bbox.bottom += dy;
        for w in &mut l.words {
            w.baseline += dy;
            w.bbox.top += dy;
            w.bbox.bottom += dy;
        }
    }

    #[test]
    fn centred_group_labels_make_a_joined_header() {
        // `Grupo um` (37.5 pt) centred on 150–215.
        let p = grouped(("Grupo um", 163.75));
        let ts = detect(&p, |_| true);
        assert_eq!(ts.len(), 1);
        let Body::Grid { header, .. } = &ts[0].body else {
            panic!("expected a grid: {:?}", ts[0].body);
        };
        assert_eq!(*header, 2);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(rows.len(), 6);
        assert_eq!(
            joined(&rows[..2]),
            [
                "Nome",
                "Grupo um / SIG",
                "Grupo um / BAK",
                "Grupo dois / SIG",
                "Grupo dois / BAK"
            ]
        );
        assert_eq!(rows[2], ["a", "1.0", "1.0", "1.0", "1.0"]);
    }

    #[test]
    fn an_off_centre_group_label_needs_a_rule() {
        // `Grupo xxxxx` (52.5 pt) ends with column 2: 0.63 em off the group's centre.
        let mut p = grouped(("Grupo xxxxx", 162.5));
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
        // A `\cmidrule` under it, over columns 1–2, between the label and sub-label rows.
        p.rules = vec![Rect::new(149.0, 105.5, 216.0, 106.0)];
        let ts = detect(&p, |_| true);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(
            joined(&rows[..2])[1..3],
            ["Grupo xxxxx / SIG", "Grupo xxxxx / BAK"]
        );
        // A rule elsewhere (under columns 3–4 only) does not help.
        p.rules = vec![Rect::new(249.0, 105.5, 316.0, 106.0)];
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
    }

    /// Three columns; the third holds its header and one value, so variant C rejects that
    /// boundary (two rows with text on both sides).
    fn sparse_table() -> Page {
        page(vec![
            column(&["Produtor", "LaTeX", "Typst", "Chrome"], |_| 50.0),
            column(&["Tags", "nao", "sim", "sim"], |_| 150.0),
            column(&["Resultado"], |_| 250.0),
            block(&[("ok", 250.0, y(3))]),
        ])
    }

    /// Two rule rows split at `joints` (Chrome draws one segment per column).
    fn partitioned(joints: &[f32]) -> Vec<Rect> {
        let mut xs = vec![45.0];
        xs.extend_from_slice(joints);
        xs.push(320.0);
        [93.0, 103.0]
            .iter()
            .flat_map(|&yy| {
                xs.windows(2)
                    .map(move |w| Rect::new(w[0], yy, w[1], yy + 0.8))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// achado 059: a column with its label and no value, in the middle and at the end
    /// (`images`, LaTeX: the cells of the last one are icons).
    #[test]
    fn a_column_with_only_its_label_is_a_column() {
        let p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita"], |_| 50.0),
            column(&["Lacre"], |_| 120.0),
            column(&["Qtd", "120", "18", "22"], |t| r(t, 200.0)),
            column(&["Unidade", "sacos", "m3", "m3"], |_| 220.0),
            column(&["Visto"], |_| 290.0),
        ]);
        let ts = detect(&p, |_| true);
        let (align, rows) = grid(&ts[0]);
        assert_eq!(align.len(), 5);
        assert_eq!(rows[0], ["Item", "Lacre", "Qtd", "Unidade", "Visto"]);
        assert_eq!(rows[1], ["Cimento", "", "120", "sacos", ""]);
        assert_eq!(rows.len(), 4);
    }

    /// The columns with values on the two sides of a blank one still have to be aligned.
    #[test]
    fn a_blank_column_does_not_support_its_neighbours() {
        let xs = |t: &str| match t {
            "Qtd" => 200.0,
            "120" => 207.0,
            "18" => 213.0,
            _ => 203.0,
        };
        let p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita"], |_| 50.0),
            column(&["Lacre"], |_| 120.0),
            column(&["Qtd", "120", "18", "22"], xs),
        ]);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
    }

    /// Text at the end of the first row is a column only under a full header, and only a
    /// cell gap away from the label beside it.
    #[test]
    fn a_stray_word_in_the_first_row_is_not_a_column() {
        // The second column has no label: the first row is not a header.
        let p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita"], |_| 50.0),
            block(&[
                ("120", 150.0, y(1)),
                ("18", 150.0, y(2)),
                ("22", 150.0, y(3)),
            ]),
            column(&["(cont.)"], |_| 250.0),
        ]);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
        // `Valor` and `pago` 0.8 em apart: one label.
        let p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita"], |_| 50.0),
            column(&["Valor", "12000", "18000", "22000"], |_| 150.0),
            column(&["pago"], |_| 183.0),
        ]);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
    }

    #[test]
    fn partitioned_rules_confirm_a_boundary() {
        let mut p = sparse_table();
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
        p.rules = partitioned(&[145.0, 245.0]);
        let ts = detect(&p, |_| true);
        let (_, rows) = grid(&ts[0]);
        assert_eq!(rows[0], ["Produtor", "Tags", "Resultado"]);
        assert_eq!(rows[1], ["LaTeX", "nao", ""]);
        assert_eq!(rows[3], ["Chrome", "sim", "ok"]);
        // One rule row is not enough.
        p.rules.truncate(3);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
    }

    #[test]
    fn partitioned_rules_deny_a_stripe_they_cross() {
        let mut p = page(vec![
            column(&["Item", "Cimento", "Areia", "Brita"], |_| 50.0),
            column(&["Qtd", "120", "18", "22"], |t| r(t, 200.0)),
            column(&["Unidade", "sacos", "m3", "m3"], |_| 220.0),
        ]);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Grid { .. }));
        // The rules break only between the first two columns: the stripe at 200–220
        // is crossed by both rows.
        p.rules = partitioned(&[120.0]);
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Layout { .. }));
        // Rules without joints (booktabs) say nothing about columns.
        p.rules = vec![
            Rect::new(45.0, 93.0, 320.0, 93.8),
            Rect::new(45.0, 103.0, 320.0, 103.8),
        ];
        assert!(matches!(detect(&p, |_| true)[0].body, Body::Grid { .. }));
    }

    /// A ruled grid with padded one-line rows (Google Docs, achado 039): rows 2.85 em
    /// apart, 1.95 em between line cores, a 0.2 em rule between every two rows.
    fn padded_rows(ruled: &[usize]) -> Page {
        let rows = [
            ("Sigla", "Grupo", "Nota"),
            ("[A]", "Alfa", "Primeira nota"),
            ("[B]", "Beta", "Segunda nota"),
            ("[C]", "Gama", "Terceira nota"),
        ];
        let pitch = 2.85 * SIZE;
        let mut blocks = Vec::new();
        for (i, (a, b, c)) in rows.iter().enumerate() {
            let base = 100.0 + pitch * i as f32;
            blocks.push(block(&[(a, 60.0, base)]));
            blocks.push(block(&[(b, 120.0, base)]));
            blocks.push(block(&[(c, 220.0, base)]));
        }
        let mut p = page(blocks);
        // Rule k sits above row k (k = rows.len(): under the last row).
        p.rules = ruled
            .iter()
            .map(|&k| {
                let y = 100.0 + pitch * k as f32 - 0.5 * pitch - 0.4 * SIZE;
                Rect::new(50.0, y, 400.0, y + 2.0)
            })
            .collect();
        p
    }

    #[test]
    fn boxed_padded_rows_are_one_table() {
        let p = padded_rows(&[0, 1, 2, 3, 4]);
        let t = detect(&p, |_| true);
        assert_eq!(t.len(), 1);
        let (_, rows) = grid(&t[0]);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3], ["[C]", "Gama", "Terceira nota"]);
    }

    #[test]
    fn padded_rows_without_rules_stay_apart() {
        // No rules: each row is a group of its own, below `MIN_MULTI_ROWS`.
        assert!(detect(&padded_rows(&[]), |_| true).is_empty());
        // One rule in each gap but none under the last row: not boxed (booktabs bottom
        // rule between two tables, tables-ii LaTeX).
        assert!(detect(&padded_rows(&[1, 2, 3]), |_| true).is_empty());
    }

    #[test]
    fn padded_rows_in_one_tagged_table_need_only_the_gap_rules() {
        // Tags vouch for the rows: the rules in the gaps are enough.
        let mut p = padded_rows(&[1, 2, 3]);
        tag(&mut p, |w| {
            // Row from the baseline, cell from x (the layout of `padded_rows`).
            let row = ((w.baseline - 100.0) / (2.85 * SIZE)).round() as u32;
            let cell = if w.bbox.left < 110.0 {
                0
            } else if w.bbox.left < 210.0 {
                1
            } else {
                2
            };
            Some(TagCell {
                table: 0,
                row,
                cell,
                col_span: 1,
                row_span: 1,
                header: row == 0,
            })
        });
        let t = detect(&p, |_| true);
        assert_eq!(t.len(), 1);
        assert_eq!(grid(&t[0]).1.len(), 4);
    }
}
