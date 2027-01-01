//! Figures rendered as one picture (achado 020): a figure form XObject holding several
//! images or images and labels (the USGS map), and vector figures without image objects
//! (bar charts, block diagrams). The figure's region of the page is rendered to one PNG;
//! the labels drawn inside it stop being paragraphs.
//!
//! Detection ([`detect`]) is pure geometry over [`Drawing`]s (top-level page objects,
//! read by [`crate::layout::extract::page_drawings`]) and the layout [`Page`]. Three
//! sources, most reliable first:
//!
//! 1. **Tagged `Figure`**: the objects whose MCID belongs to one `Figure` element
//!    (Chrome, Typst, LibreOffice tagged, USGS). Captions are not part of it (Chrome puts
//!    the `Caption` inside the outer `Figure`).
//! 2. **Figure form**: a top-level form XObject smaller than half the page (LaTeX's
//!    embedded PDF chart, the ICASSP and Word diagrams, the USGS map).
//! 3. **Vector cluster**: touching vector paths with at least [`MIN_INK_SHAPES`] filled
//!    shapes that hold no text (bars), for producers that neither tag nor wrap the
//!    drawing (LibreOffice untagged).
//!
//! Every source must pass the same content test ([`content_is_figure`]: two images, or
//! drawing plus labels) and the prose guard ([`PROSE_LINE_WORDS`]). A single image keeps
//! the native-pixel export of [`crate::images`].

use std::collections::{BTreeMap, BTreeSet};

use crate::layout::extract::FIGURE_MAX_PAGE_SHARE;
use crate::layout::{Block, Page, Rect};
use crate::tags::Elem;

// ---------------------------------------------------------------- tolerances

/// Vector figures need at least this many paths. Corpus figures: 9 (LaTeX chart form),
/// 10 (Chrome, Typst, LibreOffice charts), 117 (Word Fig. 2), 425 (ICASSP Fig. 1). A text
/// box framed by four rules has 4; the USGS shaded sidebars have 1.
pub const MIN_VECTOR_PATHS: usize = 6;
/// A line with at least this many words inside a candidate region is prose. Corpus labels
/// have at most 6 words ("National groundwater climate response network sites", "Valores
/// fictícios, só para o teste."); body lines have 10–17.
pub const PROSE_LINE_WORDS: usize = 8;
/// Prose lines are at least this share of the page's body size. Word Fig. 2 has labels
/// like "k=3, s=1, g 1 =g 2 =C out /2" at 3.9 pt on a 9 pt page: 11 words, subscripts
/// split off. Chart labels: 0.53–0.93 of the body size.
pub const PROSE_SIZE: f32 = 0.95;
/// A candidate with this many prose lines inside is a text box, not a figure.
pub const PROSE_MAX_LINES: usize = 2;
/// Paths closer than this (em of the page's body text) belong to one cluster: axis ticks
/// touch the axis, bars stand on it.
pub const CLUSTER_GAP: f32 = 0.5;
/// A path is a filled shape when both sides are at least this (em): chart bars measure
/// 2.7–8.3 em; rules, ticks and highlight boxes (one text line, ≤ 1.1 em) do not.
pub const SHAPE_MIN: f32 = 2.0;
/// A vector cluster needs this many shapes that hold no text. Bar charts: 4 bars (the
/// background holds the labels). Table backgrounds, row shading, code and highlight boxes
/// all hold text, so they count 0.
pub const MIN_INK_SHAPES: usize = 3;
/// A row of cell backgrounds (same top and bottom, each touching the next) is a table row
/// when at least this many of them hold text: its empty cells are not bars (achado 059, a
/// JasperReports statement: 16 or 17 of 18 cells of a data row hold text, 12 of 18 of the row of
/// totals). Bars of a chart stand apart or differ in height.
pub const MIN_ROW_CELLS: usize = 3;
/// Edges of two cell backgrounds of one row agree within this (pt); JasperReports: 0.0.
pub const CELL_EDGE_TOL: f32 = 1.0;
/// A text block is a label of the figure when at least this share of its box lies in
/// the figure's region.
pub const LABEL_OVERLAP: f32 = 0.5;
/// The rendered region is padded by this (em) so strokes on its edge are not cut.
pub const PAD: f32 = 0.2;
/// An image object belongs to a figure when its box is inside the region by this (pt).
pub const INSIDE_TOL: f32 = 1.0;
/// Resolution of the rendered figure (same as scanned pages, achado 017).
pub const RENDER_DPI: f32 = crate::scanned::RENDER_DPI;
/// Longest side of a rendered figure, in pixels (a half-page figure at 150 dpi is about
/// 1300 px wide on Letter; a hostile page could ask for far more).
pub const MAX_RENDER_SIDE: f32 = 2000.0;

// ---------------------------------------------------------------- types

/// What a top-level drawing holds (recursively for forms).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Content {
    pub images: usize,
    pub paths: usize,
    /// Text objects with an area (Chrome and Typst write one per glyph; empty ones, the
    /// spaces, are left out).
    pub texts: usize,
}

impl std::ops::AddAssign for Content {
    fn add_assign(&mut self, o: Content) {
        self.images += o.images;
        self.paths += o.paths;
        self.texts += o.texts;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawKind {
    Path,
    Image,
    Text,
    Form,
    /// Shadings and anything else.
    Other,
}

/// A top-level page object, as figure detection sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// Index of the object in the page's object list (`FPDFPage_GetObject`).
    pub index: usize,
    pub kind: DrawKind,
    /// Bounds on the page, top-origin. For forms, the union of the descendants that have
    /// an area (the empty child form of the USGS map stretches PDFium's bounds to the page
    /// corner, achado 015, item 5).
    pub rect: Rect,
    pub content: Content,
    /// MCIDs of the object, or of a form and its descendants.
    pub mcids: Vec<i32>,
    /// Inside an `/Artifact` mark: page decoration (the USGS header band).
    pub artifact: bool,
}

/// MCID → (index of the `Figure` element that owns it, its `/Alt`).
pub type FigureTags = BTreeMap<i32, (usize, Option<String>)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Tag,
    Form,
    Vector,
}

/// A figure to render as one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    /// Region of the page to render, top-origin, padded.
    pub rect: Rect,
    /// `/Alt` of the `Figure` element, never invented. The figure reaches the Markdown
    /// as a [`crate::markdown::Image`] with this rect, so `captions::find` (achado 018)
    /// gives it its caption as alt exactly as for image objects; the `/Alt` then stays
    /// only as the description when it says more.
    pub alt: Option<String>,
    pub source: Source,
    /// Top-level objects drawn in the figure (image objects among them are not exported
    /// on their own).
    pub objects: Vec<usize>,
    /// Blocks of [`Page::blocks`] that are labels of the figure.
    pub blocks: Vec<usize>,
}

impl Region {
    /// The image object at top-level index `top` with box `r` is part of this figure.
    pub fn holds_image(&self, top: usize, r: &Rect) -> bool {
        self.objects.contains(&top)
            || (r.left >= self.rect.left - INSIDE_TOL
                && r.right <= self.rect.right + INSIDE_TOL
                && r.top >= self.rect.top - INSIDE_TOL
                && r.bottom <= self.rect.bottom + INSIDE_TOL)
    }
}

// ---------------------------------------------------------------- tags

/// For each MCID owned by a `Figure` element (or a non-`Caption` descendant of one), the
/// innermost `Figure` and its `/Alt` (the nearest one up the tree when the innermost has
/// none). Chrome nests `Figure > (Figure, Caption)`: the caption is left out.
pub fn figure_tags(tree: &[Elem]) -> FigureTags {
    fn go(
        e: &Elem,
        current: Option<(usize, Option<&str>)>,
        next: &mut usize,
        out: &mut FigureTags,
        depth: usize,
    ) {
        let current = match e.kind.as_str() {
            "Figure" => {
                let id = *next;
                *next += 1;
                let own = e.alt.as_deref().map(str::trim).filter(|s| !s.is_empty());
                Some((id, own.or(current.and_then(|c| c.1))))
            }
            "Caption" => None,
            _ => current,
        };
        if let Some((id, alt)) = current {
            for m in &e.mcids {
                out.entry(*m).or_insert((id, alt.map(str::to_string)));
            }
        }
        if depth < 64 {
            for c in &e.children {
                go(c, current, next, out, depth + 1);
            }
        }
    }
    let mut out = BTreeMap::new();
    let mut next = 0;
    for e in tree {
        go(e, None, &mut next, &mut out, 0);
    }
    out
}

// ---------------------------------------------------------------- detection

/// Several images (the USGS map: 4), or drawing (an image, or [`MIN_VECTOR_PATHS`]
/// paths) with text labels. One image with a frame path stays an image object; paths
/// without any text (the USGS logo, shaded boxes behind text) are not rendered.
pub fn content_is_figure(c: Content) -> bool {
    c.images >= 2 || (c.texts >= 1 && (c.images >= 1 || c.paths >= MIN_VECTOR_PATHS))
}

/// Dominant font size of the page's body blocks (by characters); 10 when there is no text.
fn page_em(page: &Page) -> f32 {
    let mut sizes: BTreeMap<u32, usize> = BTreeMap::new();
    for w in page
        .blocks
        .iter()
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.words)
    {
        if w.size.is_finite() && w.size > 0.0 {
            *sizes.entry((w.size * 10.0).round() as u32).or_default() += w.len.max(1);
        }
    }
    sizes
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map_or(10.0, |(s, _)| s as f32 / 10.0)
}

fn area(r: &Rect) -> f32 {
    r.width().max(0.0) * r.height().max(0.0)
}

fn finite(r: &Rect) -> bool {
    [r.left, r.top, r.right, r.bottom]
        .iter()
        .all(|v| v.is_finite())
}

fn intersection(a: &Rect, b: &Rect) -> f32 {
    let w = a.right.min(b.right) - a.left.max(b.left);
    let h = a.bottom.min(b.bottom) - a.top.max(b.top);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

fn grow(r: &Rect, d: f32) -> Rect {
    Rect::new(r.left - d, r.top - d, r.right + d, r.bottom + d)
}

fn contains_point(r: &Rect, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

fn center(r: &Rect) -> (f32, f32) {
    (r.center_x(), (r.top + r.bottom) / 2.0)
}

/// Body-size lines of the page with at least [`PROSE_LINE_WORDS`] words centred in `r`.
fn prose_lines(page: &Page, r: &Rect, em: f32) -> usize {
    page.blocks
        .iter()
        .flat_map(|b| &b.lines)
        .filter(|l| l.size >= PROSE_SIZE * em)
        .filter(|l| {
            l.words
                .iter()
                .filter(|w| {
                    let (x, y) = center(&w.bbox);
                    contains_point(r, x, y)
                })
                .count()
                >= PROSE_LINE_WORDS
        })
        .count()
}

/// The shapes of `shapes` (box, holds text) that hold no text and are not a cell of a
/// table row ([`MIN_ROW_CELLS`]).
fn ink_shapes(shapes: &[(Rect, bool)]) -> usize {
    let near = |a: f32, b: f32| (a - b).abs() <= CELL_EDGE_TOL;
    let mut ink = 0;
    let mut all = shapes.to_vec();
    all.sort_by(|a, b| a.0.top.total_cmp(&b.0.top));
    for tops in all.chunk_by_mut(|a, b| near(a.0.top, b.0.top)) {
        tops.sort_by(|a, b| a.0.bottom.total_cmp(&b.0.bottom));
        for row in tops.chunk_by_mut(|a, b| near(a.0.bottom, b.0.bottom)) {
            row.sort_by(|a, b| a.0.left.total_cmp(&b.0.left));
            for cells in row.chunk_by(|a, b| near(a.0.right, b.0.left)) {
                let filled = cells.iter().filter(|c| c.1).count();
                if filled < MIN_ROW_CELLS {
                    ink += cells.len() - filled;
                }
            }
        }
    }
    ink
}

/// The form object every word of the block is drawn in (achado 012).
fn block_form(b: &Block) -> Option<u32> {
    let mut words = b.lines.iter().flat_map(|l| &l.words);
    let first = words.next()?.figure?;
    words
        .all(|w| w.figure.is_some_and(|f| f.object == first.object))
        .then_some(first.object)
}

struct Candidate {
    rect: Rect,
    alt: Option<String>,
    source: Source,
    objects: Vec<usize>,
}

/// Figures of one page, in no particular order (placement sorts them). Conservative:
/// a region that fails a test is left as it is today (images exported one by one, labels
/// as text).
pub fn detect(page: &Page, drawings: &[Drawing], tags: &FigureTags) -> Vec<Region> {
    let page_area = page.width * page.height;
    if !(page_area.is_finite() && page_area > 0.0) {
        return Vec::new();
    }
    let em = page_em(page);
    let small = |r: &Rect| finite(r) && area(r) < FIGURE_MAX_PAGE_SHARE * page_area;
    let mut used = vec![false; drawings.len()];
    let mut cands: Vec<Candidate> = Vec::new();

    // 1. Tagged figures: every object whose MCID a `Figure` owns.
    let mut groups: BTreeMap<usize, (Option<String>, Vec<usize>)> = BTreeMap::new();
    for (k, d) in drawings.iter().enumerate() {
        if d.artifact {
            continue;
        }
        if let Some((id, alt)) = d.mcids.iter().find_map(|m| tags.get(m)) {
            let g = groups
                .entry(*id)
                .or_insert_with(|| (alt.clone(), Vec::new()));
            g.1.push(k);
            used[k] = true;
        }
    }
    for (alt, members) in groups.into_values() {
        let mut content = Content::default();
        let mut rect: Option<Rect> = None;
        for &k in &members {
            let d = &drawings[k];
            content += d.content;
            if finite(&d.rect) && area(&d.rect) > 0.0 {
                rect = Some(rect.map_or(d.rect, |r| r.union(&d.rect)));
            }
        }
        if let Some(rect) = rect.filter(|r| small(r))
            && content_is_figure(content)
        {
            cands.push(Candidate {
                rect,
                alt,
                source: Source::Tag,
                objects: members.iter().map(|&k| drawings[k].index).collect(),
            });
        }
    }

    // 2. Figure forms.
    for (k, d) in drawings.iter().enumerate() {
        if used[k] || d.artifact || d.kind != DrawKind::Form {
            continue;
        }
        used[k] = true;
        if small(&d.rect) && area(&d.rect) > 0.0 && content_is_figure(d.content) {
            cands.push(Candidate {
                rect: d.rect,
                alt: None,
                source: Source::Form,
                objects: vec![d.index],
            });
        }
    }

    // 3. Vector clusters of top-level paths.
    let paths: Vec<usize> = (0..drawings.len())
        .filter(|&k| {
            let d = &drawings[k];
            !used[k] && !d.artifact && d.kind == DrawKind::Path && small(&d.rect)
        })
        .collect();
    let gap = CLUSTER_GAP * em;
    let mut parent: Vec<usize> = (0..paths.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    for a in 0..paths.len() {
        let ra = grow(&drawings[paths[a]].rect, gap);
        for b in a + 1..paths.len() {
            let rb = &drawings[paths[b]].rect;
            if ra.left <= rb.right
                && rb.left <= ra.right
                && ra.top <= rb.bottom
                && rb.top <= ra.bottom
            {
                let (x, y) = (root(&mut parent, a), root(&mut parent, b));
                if x != y {
                    parent[x.max(y)] = x.min(y);
                }
            }
        }
    }
    let mut comps: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, &k) in paths.iter().enumerate() {
        let r = root(&mut parent, i);
        comps.entry(r).or_default().push(k);
    }
    let word_centers: Vec<(f32, f32)> = page
        .blocks
        .iter()
        .flat_map(|b| &b.lines)
        .flat_map(|l| &l.words)
        .map(|w| center(&w.bbox))
        .collect();
    for members in comps.into_values() {
        if members.len() < MIN_VECTOR_PATHS {
            continue;
        }
        let rect = members
            .iter()
            .map(|&k| drawings[k].rect)
            .reduce(|a, b| a.union(&b));
        let Some(rect) = rect.filter(|r| small(r)) else {
            continue;
        };
        let shapes: Vec<(Rect, bool)> = members
            .iter()
            .map(|&k| drawings[k].rect)
            .filter(|r| r.width() >= SHAPE_MIN * em && r.height() >= SHAPE_MIN * em)
            .map(|r| {
                let text = word_centers.iter().any(|&(x, y)| contains_point(&r, x, y));
                (r, text)
            })
            .collect();
        let ink = ink_shapes(&shapes);
        let labels = word_centers
            .iter()
            .filter(|&&(x, y)| contains_point(&rect, x, y))
            .count();
        let content = Content {
            images: 0,
            paths: members.len(),
            texts: labels,
        };
        if ink >= MIN_INK_SHAPES && content_is_figure(content) {
            cands.push(Candidate {
                rect,
                alt: None,
                source: Source::Vector,
                objects: members.iter().map(|&k| drawings[k].index).collect(),
            });
        }
    }

    // Prose guard, then overlapping candidates merge (a tagged figure and its form).
    cands.retain(|c| prose_lines(page, &c.rect, em) < PROSE_MAX_LINES);
    let mut merged: Vec<Candidate> = Vec::new();
    for c in cands {
        if let Some(m) = merged
            .iter_mut()
            .find(|m| intersection(&m.rect, &c.rect) > 0.0)
        {
            m.rect = m.rect.union(&c.rect);
            m.objects.extend(c.objects);
            if m.alt.is_none() {
                m.alt = c.alt;
            }
        } else {
            merged.push(c);
        }
    }

    // Labels: blocks mostly inside the region, or drawn inside its form (Type3 glyphs
    // placed outside the form, achado 010).
    let pad = PAD * em;
    let page_rect = Rect::new(0.0, 0.0, page.width, page.height);
    let mut out = Vec::new();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    for mut c in merged {
        c.objects.sort_unstable();
        c.objects.dedup();
        let mut rect = c.rect;
        let mut blocks = Vec::new();
        for (bi, b) in page.blocks.iter().enumerate() {
            if taken.contains(&bi) {
                continue;
            }
            let own_form = block_form(b).is_some_and(|f| c.objects.contains(&(f as usize)));
            let inside = if area(&b.bbox) > 0.0 {
                intersection(&b.bbox, &c.rect) >= LABEL_OVERLAP * area(&b.bbox)
            } else {
                let (x, y) = center(&b.bbox);
                contains_point(&c.rect, x, y)
            };
            if inside {
                rect = rect.union(&b.bbox);
            }
            if inside || own_form {
                blocks.push(bi);
                taken.insert(bi);
            }
        }
        let rect = clip(&grow(&rect, pad), &page_rect);
        if area(&rect) <= 0.0 {
            continue;
        }
        out.push(Region {
            rect,
            alt: c.alt,
            source: c.source,
            objects: c.objects,
            blocks,
        });
    }
    out
}

fn clip(r: &Rect, to: &Rect) -> Rect {
    Rect {
        left: r.left.max(to.left),
        top: r.top.max(to.top),
        right: r.right.min(to.right),
        bottom: r.bottom.min(to.bottom),
    }
}

// ---------------------------------------------------------------- rendering

/// Pixel geometry of a rendered region: page size in pixels, the region's offset and
/// size. [`RENDER_DPI`], scaled down so the longer side fits [`MAX_RENDER_SIDE`]. None for
/// a degenerate region.
pub fn render_geometry(page: (f32, f32), r: &Rect) -> Option<RenderGeometry> {
    let ok = |v: f32| v.is_finite() && v > 0.0;
    if !(ok(page.0) && ok(page.1) && ok(r.width()) && ok(r.height()) && finite(r)) {
        return None;
    }
    let mut scale = RENDER_DPI / 72.0;
    let long = r.width().max(r.height()) * scale;
    if long > MAX_RENDER_SIDE {
        scale *= MAX_RENDER_SIDE / long;
    }
    let px = |v: f32| (v * scale).round();
    let (x0, y0) = (px(r.left), px(r.top));
    let (w, h) = ((px(r.right) - x0).max(1.0), (px(r.bottom) - y0).max(1.0));
    Some(RenderGeometry {
        page_w: px(page.0).max(1.0) as i32,
        page_h: px(page.1).max(1.0) as i32,
        x: x0 as i32,
        y: y0 as i32,
        w: w as i32,
        h: h as i32,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderGeometry {
    pub page_w: i32,
    pub page_h: i32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Renders `r` of the page to a PNG (white background, annotations left out).
/// Deterministic for one PDFium build. Page rotation is not handled (as in the layout).
pub fn render_region_png(
    page: &pdfium_render::prelude::PdfPage,
    r: &Rect,
) -> anyhow::Result<Vec<u8>> {
    use pdfium_render::prelude::*;
    let g = render_geometry((page.width().value, page.height().value), r)
        .ok_or_else(|| anyhow::anyhow!("the figure has no area"))?;
    let mut bitmap = PdfBitmap::empty(g.w as Pixels, g.h as Pixels, PdfBitmapFormat::BGRA)
        .map_err(|e| anyhow::anyhow!("not enough memory for the figure image: {e}"))?;
    // The page is laid out at its full pixel size and shifted so that the region's
    // corner lands on the bitmap's origin; PDFium clips to the bitmap.
    let config = PdfRenderConfig::new()
        .set_fixed_size(g.page_w as Pixels, g.page_h as Pixels)
        .set_origin(-g.x as Pixels, -g.y as Pixels)
        .set_format(PdfBitmapFormat::BGRA)
        .set_clear_color(PdfColor::WHITE)
        .render_annotations(false);
    page.render_into_bitmap_with_config(&mut bitmap, &config)
        .map_err(|e| anyhow::anyhow!("the PDF engine cannot draw the figure: {e}"))?;
    let (bw, bh) = (
        bitmap.width().max(0) as usize,
        bitmap.height().max(0) as usize,
    );
    let bytes = bitmap.as_raw_bytes();
    let stride = bytes.len().checked_div(bh).unwrap_or(0);
    crate::images::png_from_bgra(&bytes, bw, bh, stride)
        .ok_or_else(|| anyhow::anyhow!("the figure image cannot be encoded as PNG"))
}

/// File name of a rendered figure: the image naming of ADR 0004 (`p003-02.png`); the
/// number is shared with the page's image objects, in reading order.
pub fn figure_name(page: usize, n: usize) -> String {
    format!("p{page:03}-{n:02}.png")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Line, Style, Word};

    fn word(text: &str, x: f32, y: f32, size: f32) -> Word {
        let w = size * 0.5 * text.chars().count() as f32;
        Word {
            text: text.into(),
            bbox: Rect::new(x, y - size, x + w, y),
            baseline: y,
            size,
            font: "F".into(),
            style: Style::default(),
            glued: false,
            len: text.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A one-line block of space-separated words starting at (x, baseline y).
    fn block(text: &str, x: f32, y: f32, size: f32) -> Block {
        let mut words = Vec::new();
        let mut cx = x;
        for t in text.split(' ') {
            let w = word(t, cx, y, size);
            cx = w.bbox.right + size * 0.3;
            words.push(w);
        }
        let bbox = words
            .iter()
            .map(|w| w.bbox)
            .reduce(|a, b| a.union(&b))
            .unwrap();
        Block {
            lines: vec![Line {
                words,
                bbox,
                baseline: y,
                size,
                style: Style::default(),
            }],
            bbox,
            size,
            style: Style::default(),
            region: 0,
        }
    }

    fn page(blocks: Vec<Block>) -> Page {
        Page {
            number: 1,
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

    fn draw(index: usize, kind: DrawKind, r: (f32, f32, f32, f32), content: Content) -> Drawing {
        Drawing {
            index,
            kind,
            rect: Rect::new(r.0, r.1, r.2, r.3),
            content,
            mcids: Vec::new(),
            artifact: false,
        }
    }

    fn path(index: usize, r: (f32, f32, f32, f32)) -> Drawing {
        let c = Content {
            paths: 1,
            ..Content::default()
        };
        draw(index, DrawKind::Path, r, c)
    }

    const PROSE: &str = "this is a long line of body text that reads like prose";

    /// A LibreOffice-like bar chart: background, 4 bars, axis, labels.
    fn chart(at: f32) -> (Vec<Drawing>, Vec<Block>) {
        let mut d = vec![path(10, (100.0, at, 400.0, at + 200.0))];
        for (i, h) in [100.0, 80.0, 60.0, 40.0].iter().enumerate() {
            let x = 130.0 + 60.0 * i as f32;
            d.push(path(11 + i, (x, at + 170.0 - h, x + 40.0, at + 170.0)));
        }
        d.push(path(15, (120.0, at + 170.0, 380.0, at + 171.5)));
        d.push(path(16, (120.0, at + 40.0, 121.5, at + 171.5)));
        let blocks = vec![
            block("Pages per second", 130.0, at + 20.0, 11.0),
            block("42", 140.0, at + 65.0, 8.0),
            block("LaTeX", 130.0, at + 185.0, 8.0),
            block("Chrome", 310.0, at + 185.0, 8.0),
        ];
        (d, blocks)
    }

    #[test]
    fn untagged_bar_chart_is_one_figure_and_its_labels_leave_the_text() {
        let (d, mut blocks) = chart(300.0);
        blocks.insert(0, block(PROSE, 72.0, 100.0, 12.0));
        blocks.push(block(PROSE, 72.0, 600.0, 12.0));
        let p = page(blocks);
        let r = detect(&p, &d, &FigureTags::new());
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].source, Source::Vector);
        assert_eq!(r[0].blocks, vec![1, 2, 3, 4]);
        assert!(r[0].rect.top < 300.0 && r[0].rect.bottom > 500.0);
        assert_eq!(r[0].objects.len(), 7);
    }

    #[test]
    fn shaded_boxes_holding_text_are_not_figures() {
        // Zebra table: 6 row shadings, each holding its cells; plus rules.
        let mut d = Vec::new();
        let mut blocks = Vec::new();
        for i in 0..6 {
            let y = 100.0 + 30.0 * i as f32;
            d.push(path(i, (100.0, y, 400.0, y + 28.0)));
            blocks.push(block("cell value", 110.0, y + 18.0, 10.0));
        }
        for i in 0..4 {
            let y = 100.0 + 60.0 * i as f32;
            d.push(path(10 + i, (100.0, y, 400.0, y + 0.5)));
        }
        let p = page(blocks);
        assert!(detect(&p, &d, &FigureTags::new()).is_empty());
    }

    /// Rows of touching cell backgrounds, `text[row][col]` telling which hold text.
    fn cells(text: &[&[bool]]) -> (Vec<Drawing>, Vec<Block>) {
        let (mut d, mut blocks) = (Vec::new(), Vec::new());
        for (i, row) in text.iter().enumerate() {
            for (k, &t) in row.iter().enumerate() {
                let (x, y) = (100.0 + 50.0 * k as f32, 100.0 + 30.0 * i as f32);
                d.push(path(d.len(), (x, y, x + 50.0, y + 30.0)));
                if t {
                    blocks.push(block("42", x + 10.0, y + 18.0, 10.0));
                }
            }
        }
        (d, blocks)
    }

    /// achado 059: the empty cells of a table row (an empty column, a row of totals) are
    /// not bars.
    #[test]
    fn empty_cells_of_a_table_row_are_not_ink() {
        let t = true;
        let f = false;
        let column: &[&[bool]] = &[&[t, t, t, t], &[t, t, f, t], &[t, t, f, t], &[t, t, f, t]];
        let totals: &[&[bool]] = &[&[t, f, f, f, t, t, f]];
        for text in [column, totals] {
            let (d, blocks) = cells(text);
            assert!(detect(&page(blocks), &d, &FigureTags::new()).is_empty());
        }
        // Too few cells with text to be a row: shapes of a drawing, as before.
        let (d, blocks) = cells(&[&[t, f, f, f, t, f, f]]);
        assert_eq!(detect(&page(blocks), &d, &FigureTags::new()).len(), 1);
    }

    #[test]
    fn paths_without_labels_and_single_images_stay_as_they_are() {
        // A logo: many paths, no text (USGS, achado 015).
        let d: Vec<Drawing> = (0..20)
            .map(|i| {
                let x = 40.0 + 3.0 * i as f32;
                path(i, (x, 10.0, x + 40.0, 50.0))
            })
            .collect();
        let p = page(vec![block(PROSE, 72.0, 300.0, 12.0)]);
        assert!(detect(&p, &d, &FigureTags::new()).is_empty());
        // A tagged figure with one image and its frame: the image export handles it.
        let mut img = draw(
            1,
            DrawKind::Image,
            (100.0, 100.0, 300.0, 250.0),
            Content {
                images: 1,
                ..Content::default()
            },
        );
        let mut frame = path(2, (100.0, 100.0, 300.0, 250.0));
        img.mcids = vec![7];
        frame.mcids = vec![7];
        let tags = FigureTags::from([(7, (0, Some("Photo".into())))]);
        assert!(detect(&p, &[img, frame], &tags).is_empty());
    }

    #[test]
    fn a_form_with_images_and_a_legend_is_one_figure_with_the_tag_alt() {
        let mut form = draw(
            3,
            DrawKind::Form,
            (140.0, 500.0, 570.0, 760.0),
            Content {
                images: 4,
                paths: 3,
                texts: 8,
            },
        );
        form.mcids = vec![4];
        let tags = FigureTags::from([(4, (0, Some("Map showing sites".into())))]);
        let p = page(vec![
            block(PROSE, 72.0, 300.0, 12.0),
            block("EXPLANATION", 300.0, 700.0, 7.0),
        ]);
        let r = detect(&p, &[form], &tags);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].alt.as_deref(), Some("Map showing sites"));
        assert_eq!(r[0].blocks, vec![1]);
        assert!(r[0].holds_image(3, &Rect::new(0.0, 0.0, 1.0, 1.0)));
        assert!(r[0].holds_image(9, &Rect::new(200.0, 520.0, 300.0, 600.0)));
        assert!(!r[0].holds_image(9, &Rect::new(10.0, 520.0, 300.0, 600.0)));
    }

    #[test]
    fn a_text_box_is_not_a_figure() {
        // A sidebar form: frame drawn with many paths, prose inside.
        let d = vec![draw(
            9,
            DrawKind::Form,
            (90.0, 90.0, 510.0, 300.0),
            Content {
                images: 0,
                paths: 8,
                texts: 30,
            },
        )];
        let p = page(vec![
            block(PROSE, 110.0, 150.0, 12.0),
            block(PROSE, 110.0, 165.0, 12.0),
            block(PROSE, 110.0, 180.0, 12.0),
        ]);
        assert!(detect(&p, &d, &FigureTags::new()).is_empty());
    }

    #[test]
    fn artifacts_and_page_sized_forms_are_ignored() {
        let mut band = draw(
            0,
            DrawKind::Form,
            (0.0, 0.0, 600.0, 80.0),
            Content {
                images: 2,
                paths: 0,
                texts: 0,
            },
        );
        band.artifact = true;
        let wrapper = draw(
            1,
            DrawKind::Form,
            (0.0, 0.0, 600.0, 800.0),
            Content {
                images: 3,
                paths: 50,
                texts: 400,
            },
        );
        let p = page(vec![block("x", 72.0, 300.0, 12.0)]);
        assert!(detect(&p, &[band, wrapper], &FigureTags::new()).is_empty());
    }

    fn elem(kind: &str, alt: Option<&str>, mcids: Vec<i32>, children: Vec<Elem>) -> Elem {
        Elem {
            kind: kind.into(),
            alt: alt.map(Into::into),
            actual_text: None,
            expansion: None,
            mcids,
            children,
            attrs: Vec::new(),
        }
    }

    #[test]
    fn figure_tags_skip_captions_and_take_the_innermost_alt() {
        // Chrome: Figure > (Figure alt, Caption).
        let caption = elem(
            "Caption",
            None,
            vec![],
            vec![elem("NonStruct", None, vec![9], vec![])],
        );
        let inner = elem("Figure", Some("Chart"), vec![8], vec![]);
        let tree = vec![elem(
            "Document",
            None,
            vec![],
            vec![
                elem("Figure", None, vec![], vec![inner, caption]),
                elem("P", None, vec![10], vec![]),
            ],
        )];
        let t = figure_tags(&tree);
        assert_eq!(t.get(&8).map(|v| v.1.as_deref()), Some(Some("Chart")));
        assert!(!t.contains_key(&9));
        assert!(!t.contains_key(&10));
    }

    #[test]
    fn render_geometry_is_150_dpi_and_capped() {
        let g = render_geometry((612.0, 792.0), &Rect::new(72.0, 72.0, 144.0, 108.0)).unwrap();
        assert_eq!((g.x, g.y, g.w, g.h), (150, 150, 150, 75));
        assert_eq!((g.page_w, g.page_h), (1275, 1650));
        let big = render_geometry((5000.0, 5000.0), &Rect::new(0.0, 0.0, 4000.0, 1000.0)).unwrap();
        assert_eq!((big.w, big.h), (2000, 500));
        assert!(render_geometry((612.0, 792.0), &Rect::new(1.0, 1.0, 1.0, 9.0)).is_none());
        let nan = Rect {
            left: f32::NAN,
            top: 1.0,
            right: 5.0,
            bottom: 9.0,
        };
        assert!(render_geometry((612.0, 792.0), &nan).is_none());
    }
}
