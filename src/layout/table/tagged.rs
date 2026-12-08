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

use super::{
    ALIGN_EM, ALIGN_MIN_PT, Body, Cell, Joined, MIN_STEP, PART_X_TOL, Shift, SpanCell, Table,
    column_aligns, flatten, shift_word,
};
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

// ------------------------------------------------------------------ page breaks

/// Text of a cell, lines top to bottom, words left to right.
fn cell_text(f: &Found, size: f32) -> String {
    cell_lines(&f.words, size)
        .iter()
        .flatten()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

fn row_text(row: &[Found], size: f32) -> Vec<String> {
    row.iter().map(|f| cell_text(f, size)).collect()
}

/// Whether the x-ranges of the columns of two parts overlap, column by column, where
/// both have text (a column that is empty in a part says nothing).
fn same_columns(a: &[Vec<Found>], ca: &Placed, b: &[Vec<Found>], cb: &Placed) -> bool {
    let ranges = |rows: &[Vec<Found>], p: &Placed| {
        let mut r: Vec<Option<(f32, f32)>> = vec![None; p.ncols];
        for (row, rc) in rows.iter().zip(&p.cols) {
            for (f, &c) in row.iter().zip(rc) {
                if f.is_empty() || f.tag.col_span != 1 {
                    continue;
                }
                let e = r[c].get_or_insert((f.left(), f.right()));
                *e = (e.0.min(f.left()), e.1.max(f.right()));
            }
        }
        r
    };
    ranges(a, ca)
        .iter()
        .zip(ranges(b, cb))
        .all(|(x, y)| match (x, y) {
            (Some(x), Some(y)) => x.0 < y.1 && y.0 < x.1,
            _ => true,
        })
}

/// Joins the parts of a table cut by page breaks from the structure tree (achado 043):
/// every part is entirely one tag table (every word of its blocks is a cell of a single
/// `Table`, and no word of the page belongs to that table outside them), and the rows
/// are the `TR`s. The geometry cannot do this: it sees a cell wrapped over several lines
/// as rows of its own, and a part without the repeated header as a table with a different
/// header ([`super::join`] on the Google Docs export).
///
/// The parts must agree on the number of columns, sit at the same left edge
/// ([`PART_X_TOL`]) and have overlapping columns. A part that starts with header rows
/// (`TH` or `THead`) repeats the table's header, and its rows must read the same; they are
/// dropped. Parts that start with other header rows are not a continuation.
///
/// `None` when any part is not wholly tagged or does not continue the table; the caller
/// then tries the geometry.
pub(super) fn join(parts: &[(&Page, &Table)]) -> Option<Joined> {
    let mut rows: Vec<Vec<Found>> = Vec::new();
    let mut shifts = Vec::new();
    for (i, &(page, table)) in parts.iter().enumerate() {
        let (_, mut part) = collect(page, &table.blocks, |_| false)?;
        let part_placed = place(&part)?;
        // A row span cannot reach past the part's last row: the tree of a page holds only
        // the rows seen on it.
        let n = part.len();
        for (r, row) in part.iter_mut().enumerate() {
            for f in row {
                f.tag.row_span = spans(f, r, n).0 as u32;
            }
        }
        if i == 0 {
            rows = part;
            continue;
        }
        let placed = place(&rows)?;
        let size = median_size(&rows)?;
        if part_placed.ncols != placed.ncols {
            return None;
        }
        let tol = PART_X_TOL * size;
        let left = |rs: &[Vec<Found>]| {
            rs.iter()
                .flatten()
                .filter(|f| !f.is_empty())
                .map(Found::left)
                .reduce(f32::min)
        };
        if (left(&rows)? - left(&part)?).abs() > tol {
            return None;
        }
        // Repeated header: leading header rows that read like the table's own.
        let k = part
            .iter()
            .take_while(|row| row.iter().all(|f| f.tag.header))
            .count();
        for (r, row) in part.iter().take(k).enumerate() {
            let same = rows
                .get(r)
                .is_some_and(|head| row_text(head, size) == row_text(row, size));
            if !same {
                return None;
            }
        }
        if k == part.len() {
            return None;
        }
        // Rows left, with the columns of the table so far.
        let kept: Vec<Vec<Found>> = part.into_iter().skip(k).collect();
        let kept_placed = place(&kept)?;
        if kept_placed.ncols != placed.ncols || !same_columns(&rows, &placed, &kept, &kept_placed) {
            return None;
        }
        // Move the part below the table so far; the offset only needs to keep the rows
        // in order (the cells are built from tags), and `from` tells which words come
        // from the part ([`super::locate`]).
        let last = rows
            .iter()
            .flatten()
            .flat_map(|f| f.words.iter().map(|w| w.baseline))
            .fold(f32::NEG_INFINITY, f32::max);
        let first = kept
            .iter()
            .flatten()
            .flat_map(|f| f.words.iter().map(|w| w.baseline))
            .fold(f32::INFINITY, f32::min);
        if !last.is_finite() || !first.is_finite() {
            return None;
        }
        let offset = last + MIN_STEP * size - first;
        shifts.push(Shift {
            from: last + MIN_STEP * size / 2.0,
            offset,
            repeats_header: k > 0,
        });
        for mut row in kept {
            for f in &mut row {
                f.words.iter_mut().for_each(|w| shift_word(w, offset));
            }
            rows.push(row);
        }
    }
    if shifts.is_empty() {
        return None;
    }
    let placed = place(&rows)?;
    if !reads_in_order(&rows, &placed.cols) {
        return None;
    }
    let body = grid(&rows, &placed)?;
    // A part the geometry saw as a grid has no more columns than the whole; fewer is fine
    // (a column of empty cells leaves no stripe of its own on a page without its header).
    let Body::Grid { align, .. } = &body else {
        return None;
    };
    for &(_, t) in parts {
        if let Body::Grid { align: a, .. } = &t.body
            && a.len() > align.len()
        {
            return None;
        }
    }
    Some(Joined { body, shifts })
}
