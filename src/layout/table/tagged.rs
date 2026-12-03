//! Tables from the structure tree (decision 0009, achado 029). Pure: it reads only the
//! [`TagCell`] that extraction put on each char.
//!
//! A table candidate found by the geometry (the parent module) is rebuilt from its tags
//! when every word of it belongs to a cell of one `Table` element and the tag grid agrees
//! with the geometry:
//!
//! - the geometry made a grid: the tags must give the same number of columns (rows are
//!   what tags know exactly and geometry guesses: a wrapped header line is a row to it);
//! - the geometry fell back to a layout block: the tags must hold a merged cell
//!   (`/ColSpan` or `/RowSpan` > 1), the reason geometry gives up (achado 006, finding 4),
//!   or every row must have a cell in every column (achado 039).
//!
//! Otherwise the geometric result stays. Placement follows the HTML table model (each
//! cell takes the next free slot of its row, after the slots taken by row spans from
//! above). PDFium's per-page tree has no empty cells (Typst, LibreOffice tagged) and
//! Chrome writes none, so a row that comes out shorter than the table is placed by x
//! instead: each cell goes to the free columns its words overlap most, the columns'
//! x-ranges being measured on the complete rows.

use std::collections::BTreeMap;

use super::{ALIGN_EM, ALIGN_MIN_PT, Body, Cell, SpanCell, column_aligns, flatten};
use crate::layout::group::BASELINE_TOL;
use crate::layout::{Page, TagCell, Word};

/// One tag cell with the words of it found on the page.
struct Found {
    tag: TagCell,
    words: Vec<Word>,
}

impl Found {
    /// A cell of the tree with no word on the page (achado 043).
    fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    fn left(&self) -> f32 {
        self.words
            .iter()
            .map(|w| w.bbox.left)
            .fold(f32::INFINITY, f32::min)
    }
    fn right(&self) -> f32 {
        self.words
            .iter()
            .map(|w| w.bbox.right)
            .fold(f32::NEG_INFINITY, f32::max)
    }
    fn centre(&self) -> f32 {
        (self.left() + self.right()) / 2.0
    }
    fn top_baseline(&self) -> f32 {
        self.words
            .iter()
            .map(|w| w.baseline)
            .fold(f32::INFINITY, f32::min)
    }
}

/// The table cell of a word: the first of its chars that has one.
fn cell_of(page: &Page, w: &Word) -> Option<TagCell> {
    page.chars
        .get(w.chars.clone())?
        .iter()
        .find_map(|c| c.source.struct_cell)
}

/// The tagged table holding every word of block `b`, if there is one.
pub(super) fn table_of_block(page: &Page, b: usize) -> Option<u32> {
    let mut table = None;
    for w in page
        .blocks
        .get(b)?
        .lines
        .iter()
        .flat_map(|l| l.words.iter())
    {
        let t = cell_of(page, w)?.table;
        if *table.get_or_insert(t) != t {
            return None;
        }
    }
    table
}

/// Rebuilds the candidate made of `blocks` from its tags. `geo` is what the geometry
/// made of it; `joinable(i)` tells whether block `i`, outside the candidate, may join the
/// table when all its words are cells of the same tag table (a centred row-spanning
/// label the candidate did not reach). Returns the blocks and the body, or `None` to keep
/// the geometric result.
pub(super) fn rebuild(
    page: &Page,
    blocks: &[usize],
    geo: &Body,
    joinable: impl Fn(usize) -> bool,
) -> Option<(Vec<usize>, Body)> {
    let (all, rows) = collect(page, blocks, joinable)?;
    let placed = place(&rows)?;
    let nrows = rows.len();
    let ncols = placed.ncols;
    if nrows < 2 || ncols < 2 {
        return None;
    }
    let consistent = match geo {
        // Same columns. Rows may differ: geometry counts the physical lines of a wrapped
        // or two-level header as rows of their own (tables-ii: Chrome T1 8 rows against
        // 7 `TR`, LibreOffice tagged T9 7 against 6), and puts two cells of a rowspan
        // in one (LibreOffice tagged T3: 6 against 7), achado 029.
        Body::Grid { align, .. } => align.len() == ncols,
        // A layout block, or a grid the tags fill completely: every row has a cell in
        // every column. Google Docs (achado 039) wraps cells at a pitch (1.72 em) close to
        // the padded row pitch, so the geometry cannot tell wrapped lines from rows; its
        // tags hold every cell, and since achado 043 the empty ones too (a colour column).
        Body::Layout { .. } => merged(&rows) || rows.iter().all(|row| row.len() == ncols),
    };
    if !consistent || !reads_in_order(&rows, &placed.cols) {
        return None;
    }
    Some((all, grid(&rows, &placed)?))
}

/// The cells of the tag table that holds the words of `blocks`, and the blocks of the
/// table (`blocks` plus the joinable ones outside), ascending. Rows are in tree order,
/// renumbered over the rows seen on this page; a cell the tree has without words on the
/// page is kept, empty (achado 043). `None` when a word of `blocks` is in no cell or in
/// several tables, or a block outside has only some of its words in the table.
fn collect(
    page: &Page,
    blocks: &[usize],
    joinable: impl Fn(usize) -> bool,
) -> Option<(Vec<usize>, Vec<Vec<Found>>)> {
    let words_of = |b: usize| {
        page.blocks
            .get(b)
            .into_iter()
            .flat_map(|blk| blk.lines.iter().flat_map(|l| l.words.iter()))
    };
    // Every word of the candidate is in a cell of one table.
    let mut table = None;
    for &b in blocks {
        for w in words_of(b) {
            let t = cell_of(page, w)?.table;
            if *table.get_or_insert(t) != t {
                return None;
            }
        }
    }
    let table = table?;
    // Blocks outside the candidate with words of that table join it whole, or nothing.
    let mut all = blocks.to_vec();
    for i in 0..page.blocks.len() {
        if blocks.contains(&i) {
            continue;
        }
        let tags: Vec<Option<TagCell>> = words_of(i).map(|w| cell_of(page, w)).collect();
        let ours = tags
            .iter()
            .filter(|t| t.is_some_and(|t| t.table == table))
            .count();
        if ours == 0 {
            continue;
        }
        if ours < tags.len() || !joinable(i) {
            return None;
        }
        all.push(i);
    }
    all.sort_unstable();

    let mut by_cell: BTreeMap<(u32, u32), Found> = BTreeMap::new();
    for &b in &all {
        for w in words_of(b) {
            let Some(tag) = cell_of(page, w) else {
                continue; // unreachable: checked above
            };
            by_cell
                .entry((tag.row, tag.cell))
                .or_insert_with(|| Found {
                    tag,
                    words: Vec::new(),
                })
                .words
                .push(w.clone());
        }
    }
    // The cells with no word on the page. Only those of rows that have words: a row the
    // tree lists without any word (every cell empty) is a row of the table too, but the
    // tree is trusted for it only between rows that have text, so a stray empty `TR` at
    // either end (a spacer) does not become a row of blanks.
    let (first, last) = (
        by_cell.keys().next().map(|k| k.0)?,
        by_cell.keys().next_back().map(|k| k.0)?,
    );
    for tag in page
        .tag_cells
        .iter()
        .filter(|t| t.table == table && (first..=last).contains(&t.row))
    {
        by_cell.entry((tag.row, tag.cell)).or_insert_with(|| Found {
            tag: *tag,
            words: Vec::new(),
        });
    }
    let mut rows: Vec<Vec<Found>> = Vec::new();
    let mut last_row = None;
    for ((row, _), f) in by_cell {
        if last_row != Some(row) {
            rows.push(Vec::new());
            last_row = Some(row);
        }
        if let Some(r) = rows.last_mut() {
            r.push(f);
        }
    }
    Some((all, rows))
}

/// Whether any cell of the rows spans more than one row or column.
fn merged(rows: &[Vec<Found>]) -> bool {
    let nrows = rows.len();
    rows.iter()
        .enumerate()
        .flat_map(|(r, row)| row.iter().map(move |f| (r, f)))
        .any(|(r, f)| spans(f, r, nrows) != (1, 1))
}

/// Row and column span of a cell of row `r` among `nrows`: the row span never passes
/// the last row.
fn spans(f: &Found, r: usize, nrows: usize) -> (usize, usize) {
    let rs = (f.tag.row_span as usize).clamp(1, nrows.saturating_sub(r).max(1));
    (rs, f.tag.col_span as usize)
}

/// The grid of placed tag rows: header rows, cells with their spans flattened, column
/// alignment. `None` when the cells do not make a grid.
fn grid(rows: &[Vec<Found>], placed: &Placed) -> Option<Body> {
    let nrows = rows.len();
    let ncols = placed.ncols;
    if nrows < 2 || ncols < 2 {
        return None;
    }
    let head = rows
        .iter()
        .take_while(|row| row.iter().all(|f| f.tag.header))
        .count()
        .clamp(1, nrows - 1);

    let size = median_size(rows)?;
    let tol = (ALIGN_EM * size).max(ALIGN_MIN_PT);
    let mut cells = Vec::new();
    // Alignment is measured on the cells of one column only (spanning cells would mix
    // the edges of two columns).
    let mut sparse: Vec<Vec<Cell>> = vec![vec![Cell::new(); ncols]; nrows];
    for (r, row) in rows.iter().enumerate() {
        for (f, &col) in row.iter().zip(&placed.cols[r]) {
            let (row_span, col_span) = spans(f, r, nrows);
            let content = cell_lines(&f.words, size);
            if col_span == 1 {
                sparse[r][col] = content.clone();
            }
            cells.push(SpanCell {
                row: r,
                col,
                row_span,
                col_span,
                content,
            });
        }
    }
    let flat = flatten(nrows, ncols, head, &cells)?;
    let align = column_aligns(&sparse, ncols, head, tol);
    Some(Body::Grid {
        align,
        rows: flat,
        header: head,
    })
}

/// Column of each cell, row by row, and the number of columns.
struct Placed {
    cols: Vec<Vec<usize>>,
    ncols: usize,
}

/// Slots taken so far, row by row.
struct Occupancy(Vec<Vec<bool>>);

impl Occupancy {
    fn new(nrows: usize) -> Self {
        Occupancy(vec![Vec::new(); nrows])
    }
    fn free(&self, r: usize, c: usize, rs: usize, cs: usize) -> bool {
        (r..r + rs).all(|i| {
            (c..c + cs).all(|k| {
                self.0
                    .get(i)
                    .is_none_or(|row| !row.get(k).copied().unwrap_or(false))
            })
        })
    }
    fn take(&mut self, r: usize, c: usize, rs: usize, cs: usize) {
        for row in self.0.iter_mut().skip(r).take(rs) {
            if row.len() < c + cs {
                row.resize(c + cs, false);
            }
            row[c..c + cs].iter_mut().for_each(|x| *x = true);
        }
    }
    fn width(&self, r: usize) -> usize {
        self.0
            .get(r)
            .map_or(0, |row| row.iter().filter(|x| **x).count())
    }
}

/// Largest column count a table may have (a sanity bound on spans from the file).
const MAX_COLS: usize = 1000;

/// Places the cells: HTML model on complete rows, x overlap on short rows (rows with
/// fewer slots than the table: their empty cells are missing from the tree).
fn place(rows: &[Vec<Found>]) -> Option<Placed> {
    let nrows = rows.len();
    let rs = |f: &Found, r: usize| (f.tag.row_span as usize).clamp(1, nrows - r);
    let cs = |f: &Found| f.tag.col_span as usize;
    // Pass 1: HTML model everywhere, to find the width and the complete rows.
    let mut occ = Occupancy::new(nrows);
    let mut cols: Vec<Vec<usize>> = Vec::with_capacity(nrows);
    for (r, row) in rows.iter().enumerate() {
        let mut at = 0;
        let mut rc = Vec::with_capacity(row.len());
        for f in row {
            while !occ.free(r, at, 1, 1) {
                at += 1;
            }
            if at + cs(f) > MAX_COLS {
                return None;
            }
            occ.take(r, at, rs(f, r), cs(f));
            rc.push(at);
            at += cs(f);
        }
        cols.push(rc);
    }
    let ncols = (0..nrows).map(|r| occ.0[r].len()).max()?;
    let complete: Vec<bool> = (0..nrows).map(|r| occ.width(r) == ncols).collect();
    if complete.iter().all(|c| *c) {
        return Some(Placed { cols, ncols });
    }
    // Column x-ranges from the single-column cells of the complete rows.
    let mut range: Vec<Option<(f32, f32)>> = vec![None; ncols];
    for (r, row) in rows.iter().enumerate().filter(|(r, _)| complete[*r]) {
        for (f, &c) in row.iter().zip(&cols[r]) {
            if cs(f) == 1 && !f.is_empty() {
                let e = range[c].get_or_insert((f.left(), f.right()));
                *e = (e.0.min(f.left()), e.1.max(f.right()));
            }
        }
    }
    let range: Vec<(f32, f32)> = range.into_iter().collect::<Option<_>>()?;
    // Pass 2: the same, with the short rows placed by x.
    let mut occ = Occupancy::new(nrows);
    let mut out = Vec::with_capacity(nrows);
    for (r, row) in rows.iter().enumerate() {
        let mut at = 0;
        let mut rc = Vec::with_capacity(row.len());
        for f in row {
            let (h, w) = (rs(f, r), cs(f));
            let col = if complete[r] || f.is_empty() {
                while !occ.free(r, at, 1, 1) {
                    at += 1;
                }
                at
            } else {
                (at..=ncols.checked_sub(w)?)
                    .filter(|&s| occ.free(r, s, h, w))
                    .map(|s| {
                        let (l, rr) = (range[s].0, range[s + w - 1].1);
                        (s, f.right().min(rr) - f.left().max(l))
                    })
                    .filter(|(_, o)| *o > 0.0)
                    // Most overlap; the leftmost on a tie.
                    .fold(None, |best: Option<(usize, f32)>, x| match best {
                        Some(b) if b.1 >= x.1 => Some(b),
                        _ => Some(x),
                    })?
                    .0
            };
            if col + w > ncols {
                return None;
            }
            occ.take(r, col, h, w);
            rc.push(col);
            at = col + w;
        }
        out.push(rc);
    }
    Some(Placed { cols: out, ncols })
}

/// The tag grid reads like the page: cells of a row left to right in column order, rows
/// top to bottom (first baseline of their single-row cells). A tree in another order
/// (InDesign's tags do not follow the reading order, achado 010) is not trusted.
fn reads_in_order(rows: &[Vec<Found>], cols: &[Vec<usize>]) -> bool {
    let mut prev_top = f32::NEG_INFINITY;
    for (row, rc) in rows.iter().zip(cols) {
        let mut order: Vec<(usize, f32)> = row
            .iter()
            .zip(rc)
            .filter(|(f, _)| !f.is_empty())
            .map(|(f, &c)| (c, f.centre()))
            .collect();
        order.sort_by_key(|x| x.0);
        if order.windows(2).any(|p| p[0].1 >= p[1].1) {
            return false;
        }
        let top = row
            .iter()
            .filter(|f| f.tag.row_span <= 1)
            .map(Found::top_baseline)
            .fold(f32::INFINITY, f32::min);
        if top.is_finite() {
            if top <= prev_top {
                return false;
            }
            prev_top = top;
        }
    }
    true
}

fn median_size(rows: &[Vec<Found>]) -> Option<f32> {
    let mut s: Vec<f32> = rows
        .iter()
        .flatten()
        .flat_map(|f| f.words.iter().map(|w| w.size))
        .filter(|s| s.is_finite() && *s > 0.0)
        .collect();
    s.sort_by(f32::total_cmp);
    s.get(s.len() / 2).copied()
}

/// A cell's words as lines: grouped by baseline (within `BASELINE_TOL`), top to bottom,
/// each left to right.
fn cell_lines(words: &[Word], size: f32) -> Cell {
    let mut ws: Vec<&Word> = words.iter().collect();
    ws.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let mut lines: Vec<Vec<Word>> = Vec::new();
    let mut base = f32::NEG_INFINITY;
    for w in ws {
        if w.baseline - base > BASELINE_TOL * size || lines.is_empty() {
            lines.push(Vec::new());
            base = w.baseline;
        }
        if let Some(l) = lines.last_mut() {
            l.push(w.clone());
        }
    }
    for l in &mut lines {
        l.sort_by(|a, b| a.bbox.left.total_cmp(&b.bbox.left));
    }
    lines
}
