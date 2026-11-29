//! Layout stages of the pipeline (docs/arquitetura.md, part 2, stages 2 and 3):
//! characters → words → lines → blocks.
//!
//! - [`extract`] turns PDFium characters into our own [`Char`] values (the only part
//!   that touches PDFium).
//! - [`group`] holds the grouping heuristics as pure functions over these types, so
//!   they can be unit-tested with synthetic characters.
//! - [`columns`] finds column gutters on the words (before lines are formed) and
//!   splits the page into regions in reading order.
//! - [`furniture`] finds running headers, footers and page numbers across pages and
//!   takes them out before column detection.
//!
//! All coordinates are PDF points with the origin at the TOP-left of the page
//! (y grows downwards), the same convention as `pdfsift dump`.

pub mod columns;
pub mod extract;
pub mod furniture;
pub mod group;

pub use columns::Region;

use pdfium_render::prelude::PdfDocument;

/// Runs extraction and grouping for every page of the document, with page
/// furniture (running headers, footers, page numbers) detected across pages and
/// kept apart in [`Page::furniture`].
pub fn analyze_document(doc: &PdfDocument) -> Vec<Page> {
    let pages = doc
        .pages()
        .iter()
        .map(|page| group::PagePrimitives {
            width: page.width().value,
            height: page.height().value,
            chars: extract::page_chars(&page),
            path_marks: extract::page_path_marks(&page),
        })
        .collect();
    group::layout_document(pages)
}

/// Axis-aligned rectangle, top-origin coordinates (`top <= bottom`, `left <= right`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect {
    pub fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Rect {
            left: left.min(right),
            top: top.min(bottom),
            right: left.max(right),
            bottom: top.max(bottom),
        }
    }

    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    pub fn height(&self) -> f32 {
        self.bottom - self.top
    }

    pub fn center_x(&self) -> f32 {
        (self.left + self.right) / 2.0
    }

    pub fn union(&self, o: &Rect) -> Rect {
        Rect {
            left: self.left.min(o.left),
            top: self.top.min(o.top),
            right: self.right.max(o.right),
            bottom: self.bottom.max(o.bottom),
        }
    }

    /// Length of the overlap of the two horizontal extents (0 when disjoint).
    pub fn h_overlap(&self, o: &Rect) -> f32 {
        (self.right.min(o.right) - self.left.max(o.left)).max(0.0)
    }
}

/// Typographic style derived from the font (name first, descriptor flags second;
/// never from the reported weight, see docs/achados/001-kitchen-sink.md, finding 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

impl Style {
    /// Short label for debug output: `regular`, `bold`, `bold+italic+mono`, …
    pub fn label(&self) -> String {
        let mut parts = Vec::new();
        if self.bold {
            parts.push("bold");
        }
        if self.italic {
            parts.push("italic");
        }
        if self.mono {
            parts.push("mono");
        }
        if parts.is_empty() {
            "regular".into()
        } else {
            parts.join("+")
        }
    }
}

/// One character as PDFium reports it, in our own types.
#[derive(Clone, Debug, PartialEq)]
pub struct Char {
    pub ch: char,
    /// Loose box: advance width horizontally, font ascent..descent vertically.
    pub bbox: Rect,
    /// y of the glyph origin (the baseline), top-origin.
    pub baseline: f32,
    /// Effective font size in points (includes vertical scaling of the text matrix).
    pub size: f32,
    /// Font name without the `ABCDEF+` subset prefix.
    pub font: String,
    pub style: Style,
    /// PDFium synthesized this character (spaces and line breaks it infers from gaps);
    /// it is not in the content stream.
    pub generated: bool,
}

/// A run of characters with no gap and one font/size. Words split at a style change
/// without a space (`negrito` + `,`) are marked `glued`, so text can be rebuilt exactly.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub bbox: Rect,
    pub baseline: f32,
    pub size: f32,
    pub font: String,
    pub style: Style,
    /// No whitespace separates this word from the previous one in the same line.
    pub glued: bool,
    /// Number of characters (for weighting dominant size/style).
    pub len: usize,
}

/// Words that share a baseline (superscripts and subscripts included), left to right.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub words: Vec<Word>,
    pub bbox: Rect,
    /// Baseline of the dominant (main-size) words.
    pub baseline: f32,
    /// Dominant font size (weighted by characters).
    pub size: f32,
    /// Dominant style (weighted by characters).
    pub style: Style,
}

impl Line {
    /// The line's text: words joined by one space unless glued.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for (i, w) in self.words.iter().enumerate() {
            if i > 0 && !w.glued {
                s.push(' ');
            }
            s.push_str(&w.text);
        }
        s
    }
}

/// Consecutive lines that belong together (a paragraph, a heading, a list item, …).
/// No classification yet: that is the next stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub lines: Vec<Line>,
    pub bbox: Rect,
    pub size: f32,
    pub style: Style,
    /// Index into [`Page::regions`] (the column or full-width band the block is in).
    pub region: usize,
}

/// One page after grouping.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    /// 1-based page number.
    pub number: usize,
    pub width: f32,
    pub height: f32,
    /// Regions in reading order (full-width bands and columns, see [`columns`]).
    pub regions: Vec<Region>,
    /// Blocks in reading order: region by region, top to bottom inside a region.
    pub blocks: Vec<Block>,
    /// Running headers, footers and page numbers, taken out of `blocks` (stage 5,
    /// [`furniture`]), top to bottom.
    pub furniture: Vec<furniture::Furniture>,
}
