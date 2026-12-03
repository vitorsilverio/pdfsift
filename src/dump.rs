//! `pdfsift dump`: prints the raw primitives PDFium extracts, in content-stream order.
//!
//! Coordinates are in PDF points (1/72 inch) with the origin at the TOP-left of the page
//! (PDF itself uses bottom-left; we flip y so that reading top-to-bottom is natural).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result, bail};
use pdfium_render::prelude::*;

use crate::convert::{MAX_OUTLINE_DEPTH, MAX_OUTLINE_ENTRIES};
use crate::layout::frame::Frame;
use crate::{engine, layout, tags};

pub struct Options {
    /// 0-based page indices; None = all.
    pub pages: Option<Vec<PdfPageIndex>>,
    pub paths: bool,
    pub tags: bool,
    /// Print the character level (`PdfPageText::chars()`) after the objects.
    pub chars: bool,
    /// Restrict `--chars` to this region (top-origin points).
    pub region: Option<Region>,
    /// Show marked-content marks (name and params such as MCID, ActualText, Alt, E) per
    /// object, a per-page summary of ActualText/Alt/E values, and, with `chars`, the object
    /// and ActualText each char comes from.
    pub marks: bool,
    /// List image objects with what PDFium reports about them (achado 015) and a
    /// document-wide summary of repeated image data.
    pub images: bool,
    /// `--password` for an encrypted PDF.
    pub password: Option<String>,
}

/// Axis-aligned rectangle in the dump's coordinates: x from the left, y from the TOP.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Region {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// Parses `x,y,w,h` (points, y measured from the top of the page).
pub fn parse_region(spec: Option<&str>) -> Result<Option<Region>> {
    let Some(spec) = spec else { return Ok(None) };
    let v: Vec<f32> = spec
        .split(',')
        .map(|p| p.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .with_context(|| format!("invalid region {spec:?}: expected x,y,w,h in points"))?;
    match v[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 && v.iter().all(|n| n.is_finite()) => {
            Ok(Some(Region { x, y, w, h }))
        }
        _ => bail!("invalid region {spec:?}: expected x,y,w,h with w > 0 and h > 0"),
    }
}

/// Parses `"3"`, `"2-4"`, `"1,5-7"` into 0-based page indices. The error is the plain
/// reason (what is wrong with which part), for the caller to put after its own prefix
/// (`--pages` on the command line, `"pages"` over MCP); no parser internals.
pub fn parse_pages(spec: Option<&str>) -> Result<Option<Vec<PdfPageIndex>>> {
    let Some(spec) = spec else { return Ok(None) };
    let mut out = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        let number = |s: &str| {
            s.trim()
                .parse::<PdfPageIndex>()
                .map_err(|_| anyhow::anyhow!("\"{part}\" is not a page number or a range like 2-4"))
        };
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (number(a)?, number(b)?),
            None => {
                let n = number(part)?;
                (n, n)
            }
        };
        if a < 1 {
            bail!("\"{part}\": pages start at 1");
        }
        if b < a {
            bail!("\"{part}\": the range runs backwards (write {b}-{a})");
        }
        out.extend((a - 1)..b);
    }
    Ok(Some(out))
}

pub fn run(file: &Path, opts: &Options) -> Result<()> {
    let pdfium = engine::load()?;
    let opened = engine::open(pdfium, file, opts.password.as_deref())?;
    let (doc, raw) = (&opened.doc, &opened.raw);

    // ---- document ----
    outln!("== document: {}", file.display());
    outln!("version:  {:?}", doc.version());
    outln!("pages:    {}", doc.pages().len());
    let sec = opened.security;
    match sec.revision {
        None => outln!("security: none"),
        Some(r) => outln!(
            "security: standard handler R{r}; permissions {:#010x} (as written {:#010x}){}",
            sec.permissions,
            sec.user_permissions,
            if opened.needs_password {
                "; user password needed"
            } else {
                ""
            }
        ),
    }
    for (label, tag) in [
        ("title", PdfDocumentMetadataTagType::Title),
        ("author", PdfDocumentMetadataTagType::Author),
        ("creator", PdfDocumentMetadataTagType::Creator),
        ("producer", PdfDocumentMetadataTagType::Producer),
    ] {
        if let Some(t) = doc.metadata().get(tag) {
            outln!("{label:<9} {:?}", t.value());
        }
    }
    let tagged = raw.as_ref().map(|r| r.is_tagged());
    outln!(
        "tagged:   {}",
        tagged.map_or("unknown".into(), |t| t.to_string())
    );

    outln!("outline:");
    match doc.bookmarks().root() {
        Some(root) => print_bookmarks(root, 1, &mut HashSet::new()),
        None => outln!("  (none)"),
    }

    // ---- pages ----
    let indices: Vec<PdfPageIndex> = match &opts.pages {
        Some(p) => p.clone(),
        None => (0..doc.pages().len()).collect(),
    };
    let mut seen: Vec<SeenImage> = Vec::new();
    for idx in indices {
        crate::watchdog::tick(usize::try_from(idx).ok().map(|i| i + 1));
        let page = match doc.pages().get(idx) {
            Ok(p) => p,
            Err(_) => {
                outln!("\n== page {} does not exist", idx + 1);
                continue;
            }
        };
        let raw_page = raw.as_ref().and_then(|r| r.page(idx));
        dump_page(&page, idx, raw_page.as_ref(), opts);
        if opts.images {
            if let (Some(r), Some(rp)) = (raw.as_ref(), raw_page.as_ref()) {
                dump_images(
                    r,
                    rp,
                    idx,
                    &layout::extract::reading_frame(&page),
                    &mut seen,
                );
            }
        }
    }
    if opts.images {
        dump_image_summary(&seen);
    }
    Ok(())
}

/// Prints the outline with the same guards as [`crate::convert::outline`]: `/Next` and
/// `/First` links can form cycles (achado 035: a cyclic outline overflowed the stack here),
/// so every node is printed once, at most `MAX_OUTLINE_ENTRIES` in all and down to
/// `MAX_OUTLINE_DEPTH` levels.
fn print_bookmarks<'a>(first: PdfBookmark<'a>, depth: usize, seen: &mut HashSet<PdfBookmark<'a>>) {
    let mut next = Some(first);
    while let Some(bm) = next {
        // The set is only queried, never iterated: the order stays the outline's.
        if seen.len() >= MAX_OUTLINE_ENTRIES || !seen.insert(bm.clone()) {
            if seen.len() >= MAX_OUTLINE_ENTRIES {
                outln!("{}(outline truncated)", "  ".repeat(depth));
            }
            return;
        }
        let page = bm
            .destination()
            .and_then(|d| d.page_index().ok())
            .map_or("?".to_string(), |i| (i + 1).to_string());
        outln!(
            "{}- {:?} (p{page})",
            "  ".repeat(depth),
            bm.title().unwrap_or_default()
        );
        if depth < MAX_OUTLINE_DEPTH
            && let Some(child) = bm.first_child()
        {
            print_bookmarks(child, depth + 1, seen);
        }
        next = bm.next_sibling();
    }
}

struct Ctx<'a> {
    frame: Frame,
    opts: &'a Options,
    path_count: usize,
    path_area: BTreeMap<&'static str, usize>,
    /// (mark name, param key, value) -> count, for the `--marks` summary.
    mark_values: BTreeMap<(String, String, String), usize>,
}

fn dump_page(page: &PdfPage, idx: PdfPageIndex, raw: Option<&tags::RawPage>, opts: &Options) {
    let (w, h) = (page.width().value, page.height().value);
    let rot = page
        .rotation()
        .map(|r| format!("{r:?}"))
        .unwrap_or_default();
    // Every position below is in the reading frame (achado 037): from the page box's
    // corner, after /Rotate and the turn that makes most of the text upright.
    let frame = layout::extract::reading_frame(page);
    outln!(
        "\n== page {} ({w:.0} x {h:.0} pt, rotation {rot}; page box from {:.0},{:.0}, read turned {}°)",
        idx + 1,
        frame.left,
        frame.bottom,
        frame.rotation
    );

    let mcids = raw.map(|r| r.object_mcids()).unwrap_or_default();
    let marks = if opts.marks {
        raw.map(|r| r.object_marks()).unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut ctx = Ctx {
        mark_values: BTreeMap::new(),
        frame,
        opts,
        path_count: 0,
        path_area: BTreeMap::new(),
    };

    outln!("-- objects (content-stream order; y measured from top)");
    for (i, obj) in page.objects().iter().enumerate() {
        let mcid = mcids.get(i).copied().filter(|m| *m >= 0);
        dump_object(&obj, &format!("{i:>4}"), 0, mcid, marks.get(i), &mut ctx);
    }
    if !opts.paths && ctx.path_count > 0 {
        let sizes: Vec<String> = ctx
            .path_area
            .iter()
            .map(|(k, v)| format!("{v} {k}"))
            .collect();
        outln!(
            "     paths: {} total ({})  [use --paths to list]",
            ctx.path_count,
            sizes.join(", ")
        );
    }
    if opts.marks && !ctx.mark_values.is_empty() {
        outln!(
            "-- marked-content text params (objects, incl. form children; mark/key = value: count)"
        );
        for ((name, key, value), n) in &ctx.mark_values {
            outln!("     {name}/{key} = {value}: {n}");
        }
    }

    let links: Vec<_> = page.links().iter().collect();
    if !links.is_empty() {
        outln!("-- links");
        for link in links {
            let target = link
                .action()
                .and_then(|a| a.as_uri_action().and_then(|u| u.uri().ok()))
                .or_else(|| {
                    link.destination()
                        .and_then(|d| d.page_index().ok())
                        .map(|p| format!("page {}", p + 1))
                })
                .unwrap_or_else(|| "?".into());
            let r = link
                .rect()
                .map(|r| fmt_rect(&r, &ctx.frame))
                .unwrap_or_default();
            outln!("     {r}  -> {target}");
        }
    }

    if opts.chars {
        let char_marks = if opts.marks {
            raw.map(|r| (r.char_objects(), &marks))
        } else {
            None
        };
        dump_chars(page, &ctx.frame, opts.region, char_marks);
    }

    if opts.tags {
        if let Some(raw) = raw {
            let tree = raw.structure();
            if !tree.is_empty() {
                outln!("-- structure tree");
                for e in &tree {
                    print_elem(e, 1);
                }
            }
        }
    }
}

/// Form XObjects can draw themselves; PDFium cuts the cycle only after many levels, and
/// the recursive dump overflowed the stack on such a file (achado 035). Same limit as the
/// extraction (`layout::extract`, `tags`).
const MAX_FORM_DEPTH: usize = 64;

fn dump_object(
    obj: &PdfPageObject,
    id: &str,
    depth: usize,
    mcid: Option<i32>,
    marks: Option<&tags::ObjMarks>,
    ctx: &mut Ctx,
) {
    let indent = "  ".repeat(depth);
    let bbox = obj
        .bounds()
        .map(|q| fmt_rect(&q.to_rect(), &ctx.frame))
        .unwrap_or_default();
    let mut mc = mcid.map(|m| format!(" mcid={m}")).unwrap_or_default();
    if let Some(m) = marks.filter(|m| !m.marks.is_empty()) {
        mc.push_str(&format!(" marks=[{}]", fmt_marks(&m.marks)));
        for mark in &m.marks {
            for key in TEXT_PARAMS {
                if let Some(v) = mark.str_param(key) {
                    *ctx.mark_values
                        .entry((mark.name.clone(), key.to_string(), format!("{v:?}")))
                        .or_default() += 1;
                }
            }
        }
    }

    match obj.object_type() {
        PdfPageObjectType::Text => {
            let t = obj.as_text_object().unwrap();
            let font = t.font();
            let weight = font.weight().ok().map(weight_value);
            let name = font.name();
            let mut flags = Vec::new();
            if font.is_bold_reenforced() || name.contains("Bold") {
                flags.push("bold");
            }
            if font.is_italic() || name.contains("Italic") || name.contains("Oblique") {
                flags.push("italic");
            }
            if font.is_fixed_pitch() {
                flags.push("mono");
            }
            let mode = t.render_mode();
            let mode = if matches!(mode, PdfPageTextRenderMode::FilledUnstroked) {
                String::new()
            } else {
                format!(" mode={mode:?}")
            };
            outln!(
                "{id} {indent}T {bbox}  {:.1}pt w{} {:?}{}{mode}{mc}  {:?}",
                t.scaled_font_size().value,
                weight.map_or("?".into(), |w| w.to_string()),
                name,
                if flags.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", flags.join(","))
                },
                truncate(&t.text(), 240),
            );
        }
        PdfPageObjectType::Image => {
            let img = obj.as_image_object().unwrap();
            let px = match (img.width(), img.height()) {
                (Ok(w), Ok(h)) => format!("{w}x{h}px"),
                _ => "?px".into(),
            };
            let filters: Vec<String> = img.filters().iter().map(|f| f.name().to_string()).collect();
            let cs = img
                .color_space()
                .map(|c| format!("{c:?}"))
                .unwrap_or_default();
            let bpp = img
                .bits_per_pixel()
                .map(|b| b.to_string())
                .unwrap_or_default();
            outln!(
                "{id} {indent}I {bbox}  {px} filters=[{}] colorspace={cs} bpp={bpp}{mc}",
                filters.join(",")
            );
        }
        PdfPageObjectType::Path => {
            ctx.path_count += 1;
            if ctx.opts.paths {
                outln!("{id} {indent}P {bbox}{mc}");
            } else if let Ok(q) = obj.bounds() {
                let r = q.to_rect();
                let (w, h) = (r.width().value, r.height().value);
                let kind = if w < 1.5 || h < 1.5 {
                    "line-like"
                } else if w * h < 400.0 {
                    "small"
                } else {
                    "large"
                };
                *ctx.path_area.entry(kind).or_default() += 1;
            }
        }
        PdfPageObjectType::XObjectForm => {
            let form = obj.as_x_object_form_object().unwrap();
            outln!(
                "{id} {indent}F {bbox}  form xobject, {} objects{mc}",
                form.len()
            );
            if depth >= MAX_FORM_DEPTH {
                outln!("{id} {indent}  (forms nested deeper than {MAX_FORM_DEPTH} not shown)");
                return;
            }
            for (j, child) in form.iter().enumerate() {
                let child_marks = marks.and_then(|m| m.children.get(j));
                dump_object(
                    &child,
                    &format!("{id}.{j}"),
                    depth + 1,
                    None,
                    child_marks,
                    ctx,
                );
            }
        }
        other => outln!("{id} {indent}? {bbox}  {other:?}{mc}"),
    }
}

/// Same-baseline tolerance for the gap column, relative to font size. Baselines of chars in
/// one line differ only by float noise unless there is a super/subscript (footnote calls are
/// raised by ~0.3 size, see achado 001), so 0.1 keeps those out of the gap computation.
const SAME_BASELINE_TOL: f32 = 0.1;

/// Last real (non-generated) char seen, for gap computation.
struct PrevChar {
    baseline: f32,
    loose_right: f32,
    tight_right: f32,
}

/// Prints one line per character of the page text layer.
///
/// Bounds: `loose` comes from FPDFText_GetLooseCharBox (glyph advance width horizontally,
/// font ascent/descent vertically), so loose boxes of consecutive glyphs touch when the
/// producer adds no extra spacing. `tight` comes from FPDFText_GetCharBox (the ink box of the
/// glyph shape), narrower and degenerate for blank glyphs. We print the full loose box (what
/// layout grouping should use) and only the x-extent of the tight box, plus both gaps.
/// Mark params that carry replacement or alternate text (ISO 32000-1 §14.9).
const TEXT_PARAMS: [&str; 3] = ["ActualText", "Alt", "E"];

/// Marks as `Name(key=value …)`, outermost first, separated by ` > `.
fn fmt_marks(marks: &[tags::Mark]) -> String {
    marks
        .iter()
        .map(|m| {
            if m.params.is_empty() {
                return m.name.clone();
            }
            let ps: Vec<String> = m
                .params
                .iter()
                .map(|(k, v)| match v {
                    tags::MarkValue::Int(i) => format!("{k}={i}"),
                    tags::MarkValue::Num(f) => format!("{k}={f}"),
                    tags::MarkValue::Str(s) => format!("{k}={:?}", truncate(s, 60)),
                    tags::MarkValue::Name(n) => format!("{k}=/{n}"),
                    tags::MarkValue::Other(t) => format!("{k}=<{t}>"),
                })
                .collect();
            format!("{}({})", m.name, ps.join(" "))
        })
        .collect::<Vec<_>>()
        .join(" > ")
}

/// Marks of the object at `path` (top-level index, then form children).
fn marks_at<'m>(marks: &'m [tags::ObjMarks], path: &[usize]) -> Option<&'m tags::ObjMarks> {
    let (first, rest) = path.split_first()?;
    let mut cur = marks.get(*first)?;
    for j in rest {
        cur = cur.children.get(*j)?;
    }
    Some(cur)
}

/// Char-level view of marks: for each char index, the object path and its marks.
type CharMarks<'a> = (Vec<Option<Vec<usize>>>, &'a Vec<tags::ObjMarks>);

fn dump_chars(page: &PdfPage, fr: &Frame, region: Option<Region>, marks: Option<CharMarks>) {
    let text = match page.text() {
        Ok(t) => t,
        Err(e) => {
            outln!("-- chars: text layer unavailable ({e:?})");
            return;
        }
    };
    let chars = text.chars();
    let total = chars.len();
    match region {
        Some(r) => outln!(
            "-- chars ({total} on page; region x={} y={} w={} h={}, by loose-box center)",
            r.x,
            r.y,
            r.w,
            r.h
        ),
        None => outln!("-- chars ({total} on page)"),
    }
    if let Some((objs, _)) = &marks {
        // The char -> object map comes from a second text page on the raw handle; it lines
        // up with this one only if both have the same chars.
        if objs.len() != total {
            outln!(
                "     (warning: raw text page has {} chars, not {total}; obj= may be off)",
                objs.len()
            );
        }
        outln!(
            "     (--marks: obj= is the source object, '-' = none, e.g. generated; text params from its innermost marks)"
        );
    }
    outln!(
        "     idx  char      g  loose: x      y     w     h | tight x0-x1   | orig x  base y | size font                   | gapL  gapT  gapL/size"
    );
    let mut prev: Option<PrevChar> = None;
    let mut shown = 0usize;
    // Iterate by index: the crate's iterator stops at the first char it fails to read.
    for i in 0..total {
        let Ok(c) = chars.get(i) else {
            outln!("  {i:>6}  (unreadable)");
            continue;
        };
        let generated = c.is_generated().unwrap_or(false);
        // Display frame (achado 037): top-origin, after /Rotate and the CropBox offset.
        let disp = |r: PdfRect| {
            fr.rect(
                r.left().value,
                r.bottom().value,
                r.right().value,
                r.top().value,
            )
        };
        let loose = c.loose_bounds().ok().map(disp);
        let tight = c.tight_bounds().ok().map(disp);
        let origin = c.origin().ok().map(|(x, y)| fr.point(x.value, y.value));
        // Size across the baseline, as extraction computes it (turned glyphs included).
        let size = c.matrix().map_or(c.scaled_font_size().value, |m| {
            c.unscaled_font_size().value * layout::frame::across_scale(m.a(), m.b(), m.c(), m.d())
        });
        let baseline = origin.map(|(_, y)| y);

        // Gap to the previous visible char on the same baseline. Whitespace (generated or
        // real) is skipped as "previous", so the gap is the distance between glyphs whether
        // or not the producer emitted a space glyph there (LaTeX never does; Typst, LibreOffice
        // and Chrome do inside a cell). Computed before region filtering, so the first char
        // inside the region still gets its gap.
        let blank =
            crate::layout::extract::unicode_at(&chars, i, &c).is_none_or(char::is_whitespace);
        let mut gap = None;
        if !generated && !blank {
            if let (Some(l), Some(b)) = (loose, baseline) {
                if let Some(p) = &prev {
                    if (p.baseline - b).abs() <= SAME_BASELINE_TOL * size.max(1.0) {
                        let gl = l.left - p.loose_right;
                        let gt = tight.map(|t| t.left - p.tight_right);
                        gap = Some((gl, gt));
                    }
                }
                prev = Some(PrevChar {
                    baseline: b,
                    loose_right: l.right,
                    tight_right: tight.map_or(l.right, |t| t.right),
                });
            }
        }

        if let Some(r) = region {
            let inside = loose.is_some_and(|l| {
                let cx = l.center_x();
                let cy = (l.top + l.bottom) / 2.0;
                r.contains(cx, cy)
            });
            if !inside {
                continue;
            }
        }
        shown += 1;

        let ch = match crate::layout::extract::unicode_at(&chars, i, &c) {
            Some(ch) => format!("{ch:?}"),
            None => format!("U+{:04X}", c.unicode_value()),
        };
        let loose_s = loose.map_or("?".into(), |l| {
            format!(
                "{:>6.2} {:>6.2} {:>5.2} {:>5.2}",
                l.left,
                l.top,
                l.width(),
                l.height()
            )
        });
        let tight_s = tight.map_or("?".into(), |t| format!("{:>6.2}-{:>6.2}", t.left, t.right));
        let origin_s = origin.map_or("?".into(), |(x, y)| format!("{x:>6.2} {y:>7.2}"));
        let gap_s = match gap {
            Some((gl, gt)) => format!(
                "{gl:>5.2} {} {:>5.2}",
                gt.map_or("    ?".into(), |g| format!("{g:>5.2}")),
                if size > 0.0 { gl / size } else { 0.0 }
            ),
            None => String::new(),
        };
        let mut extra = Vec::new();
        if let Ok(a) = c.angle_degrees() {
            if a.abs() > 0.01 {
                extra.push(format!("angle={a:.1}"));
            }
        }
        if let Some((objs, obj_marks)) = &marks {
            match objs.get(i).and_then(|p| p.as_ref()) {
                Some(path) => {
                    let p: Vec<String> = path.iter().map(|n| n.to_string()).collect();
                    extra.push(format!("obj={}", p.join(".")));
                    // Innermost mark carrying each text param is the one that applies.
                    if let Some(m) = marks_at(obj_marks, path) {
                        for key in TEXT_PARAMS {
                            if let Some(v) = m.marks.iter().rev().find_map(|mk| mk.str_param(key)) {
                                extra.push(format!("{key}={:?}", truncate(v, 40)));
                            }
                        }
                    }
                }
                None => extra.push("obj=-".into()),
            }
        }
        if c.is_hyphen().unwrap_or(false) {
            extra.push("hyphen".into());
        }
        // pdfium-render 0.9.6 inverts FPDFText_HasUnicodeMapError (PDFium returns 1 when the
        // char HAS a map error; the crate maps 1 to `false`). Every char of every corpus PDF
        // came back `true`, so we negate here. Revisit when upgrading the crate (achado 002).
        if !c.has_unicode_map_error().unwrap_or(true) {
            extra.push("unicode-map-error".into());
        }
        outln!(
            "  {i:>6}  {ch:<8}  {}  {loose_s} | {tight_s} | {origin_s} | {size:>4.1} {:<22} | {gap_s}{}",
            if generated { "G" } else { "." },
            truncate(strip_subset(&c.font_name()), 22),
            if extra.is_empty() {
                String::new()
            } else {
                format!("  [{}]", extra.join(","))
            },
        );
    }
    if region.is_some() {
        outln!("     ({shown} chars in region)");
    }
}

/// Drops the `ABCDEF+` subset prefix, which only adds noise in the per-char listing.
fn strip_subset(name: &str) -> &str {
    match name.split_once('+') {
        Some((p, rest)) if p.len() == 6 && p.bytes().all(|b| b.is_ascii_uppercase()) => rest,
        _ => name,
    }
}

fn print_elem(e: &tags::Elem, depth: usize) {
    let mut line = format!("{}{}", "  ".repeat(depth), e.kind);
    // -1 entries are kids that are structure elements, not marked content.
    let ids: Vec<String> = e
        .mcids
        .iter()
        .filter(|m| **m >= 0)
        .map(|m| m.to_string())
        .collect();
    if !ids.is_empty() {
        line.push_str(&format!(" mcid={}", ids.join(",")));
    }
    if let Some(a) = &e.alt {
        line.push_str(&format!(" alt={:?}", truncate(a, 60)));
    }
    if let Some(a) = &e.actual_text {
        line.push_str(&format!(" actual={:?}", truncate(a, 60)));
    }
    if let Some(a) = &e.expansion {
        line.push_str(&format!(" e={:?}", truncate(a, 60)));
    }
    for a in &e.attrs {
        let v = match &a.value {
            tags::MarkValue::Int(v) => v.to_string(),
            tags::MarkValue::Num(v) => v.to_string(),
            tags::MarkValue::Str(s) => format!("{:?}", truncate(s, 40)),
            tags::MarkValue::Name(n) => format!("/{n}"),
            tags::MarkValue::Other(t) => format!("<{t}>"),
        };
        let owner = a.owner.as_deref().unwrap_or("?");
        line.push_str(&format!(" {owner}:{}={v}", a.key));
    }
    outln!("{line}");
    for c in &e.children {
        print_elem(c, depth + 1);
    }
}

fn fmt_rect(r: &PdfRect, fr: &Frame) -> String {
    let d = fr.rect(
        r.left().value,
        r.bottom().value,
        r.right().value,
        r.top().value,
    );
    format!(
        "x={:>5.1} y={:>5.1} w={:>5.1} h={:>4.1}",
        d.left,
        d.top,
        d.width(),
        d.height()
    )
}

fn weight_value(w: PdfFontWeight) -> u32 {
    match w {
        PdfFontWeight::Weight100 => 100,
        PdfFontWeight::Weight200 => 200,
        PdfFontWeight::Weight300 => 300,
        PdfFontWeight::Weight400Normal => 400,
        PdfFontWeight::Weight500 => 500,
        PdfFontWeight::Weight600 => 600,
        PdfFontWeight::Weight700Bold => 700,
        PdfFontWeight::Weight800 => 800,
        PdfFontWeight::Weight900 => 900,
        PdfFontWeight::Custom(v) => v,
    }
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max).collect();
        t.push('…');
        t
    }
}

/// One image object, for the document-wide repetition summary of `--images`.
struct SeenImage {
    page: PdfPageIndex,
    path: String,
    key: (u64, usize),
    pixels: Option<(u32, u32)>,
    size: (f32, f32),
}

const COLORSPACES: [&str; 12] = [
    "Unknown",
    "DeviceGray",
    "DeviceRGB",
    "DeviceCMYK",
    "CalGray",
    "CalRGB",
    "Lab",
    "ICCBased",
    "Separation",
    "DeviceN",
    "Indexed",
    "Pattern",
];

/// Innermost structure element that owns `mcid`, with the kinds of its ancestors.
fn elem_for_mcid<'e>(
    elems: &'e [tags::Elem],
    mcid: i32,
    trail: &mut Vec<&'e str>,
) -> Option<&'e tags::Elem> {
    for e in elems {
        trail.push(&e.kind);
        if let Some(found) = elem_for_mcid(&e.children, mcid, trail) {
            return Some(found);
        }
        if e.mcids.contains(&mcid) {
            return Some(e);
        }
        trail.pop();
    }
    None
}

fn dump_images(
    raw: &tags::RawDoc,
    page: &tags::RawPage,
    idx: PdfPageIndex,
    fr: &Frame,
    seen: &mut Vec<SeenImage>,
) {
    let images = raw.page_images(page);
    if images.is_empty() {
        return;
    }
    let marks = page.object_marks();
    let tree = page.structure();
    outln!(
        "-- images ({}; y from top; dpi = native pixels / displayed inches; alpha = pixels with alpha < 255 / = 0 after FPDFImageObj_GetRenderedBitmap)",
        images.len()
    );
    for im in &images {
        let id: Vec<String> = im.path.iter().map(|n| n.to_string()).collect();
        let id = id.join(".");
        let d = im.bounds.map(|[l, b, r, t]| fr.rect(l, b, r, t));
        let rect = d.map_or("?".into(), |d| {
            format!(
                "x={:>5.1} y={:>5.1} w={:>5.1} h={:>5.1}",
                d.left,
                d.top,
                d.width(),
                d.height()
            )
        });
        let px = im
            .pixels
            .map_or("?px".into(), |(pw, ph)| format!("{pw}x{ph}px"));
        let cs = COLORSPACES
            .get(im.colorspace.max(0) as usize)
            .copied()
            .unwrap_or("?");
        let magic: String = im.raw_magic.iter().map(|b| format!("{b:02x}")).collect();
        outln!(
            "  {id:<8} {rect}  {px} dpi={:.0}x{:.0} bpp={} cs={cs} filters=[{}]",
            im.dpi.0,
            im.dpi.1,
            im.bits_per_pixel,
            im.filters.join(",")
        );
        let matrix = im.matrix.map_or("?".into(), |m| {
            let v: Vec<String> = m.iter().map(|x| format!("{x:.2}")).collect();
            format!("[{}]", v.join(" "))
        });
        outln!(
            "           data: raw={}B decoded={}B hash={:016x} magic={magic}  matrix={matrix}",
            im.raw_len,
            im.decoded_len,
            im.raw_hash
        );
        let bitmap = im
            .bitmap
            .map_or("none".into(), |(f, bw, bh)| format!("{f} {bw}x{bh}"));
        let rendered = im
            .rendered
            .map_or("none".into(), |(f, rw, rh, partial, clear)| {
                let n = (rw.max(0) * rh.max(0)).max(1) as f32;
                format!(
                    "{f} {rw}x{rh} alpha={partial}/{clear} ({:.1}%/{:.1}%)",
                    100.0 * partial as f32 / n,
                    100.0 * clear as f32 / n
                )
            });
        outln!(
            "           bitmap: {bitmap}  rendered: {rendered}  transparency={}",
            im.transparency
        );
        // Marks along the path: the object's own and those of the forms around it.
        let mut names = Vec::new();
        for depth in 1..=im.path.len() {
            if let Some(m) = marks_at(&marks, &im.path[..depth]) {
                names.extend(m.marks.iter().map(|mk| mk.name.clone()));
            }
        }
        let mut line = format!(
            "           marks=[{}] mcid={}",
            names.join(" > "),
            im.mcid.map_or("-".into(), |m| m.to_string())
        );
        if let Some(m) = im.mcid {
            let mut trail = Vec::new();
            if let Some(e) = elem_for_mcid(&tree, m, &mut trail) {
                line.push_str(&format!(" struct={}", trail.join(">")));
                if let Some(a) = &e.alt {
                    line.push_str(&format!(" alt={:?}", truncate(a, 70)));
                }
            }
        }
        outln!("{line}");
        seen.push(SeenImage {
            page: idx,
            path: id,
            key: (im.raw_hash, im.raw_len),
            pixels: im.pixels,
            size: d.map_or((0.0, 0.0), |d| (d.width(), d.height())),
        });
    }
}

/// Image data drawn more than once (same stored bytes), across the dumped pages.
fn dump_image_summary(seen: &[SeenImage]) {
    let mut groups: BTreeMap<(u64, usize), Vec<&SeenImage>> = BTreeMap::new();
    for s in seen {
        groups.entry(s.key).or_default().push(s);
    }
    outln!(
        "
== images: {} objects, {} distinct data (hash of the stored stream bytes)",
        seen.len(),
        groups.len()
    );
    for ((hash, len), list) in &groups {
        if list.len() < 2 {
            continue;
        }
        let px = list[0]
            .pixels
            .map_or("?".into(), |(w, h)| format!("{w}x{h}px"));
        let uses: Vec<String> = list
            .iter()
            .map(|s| {
                format!(
                    "p{}:{} {:.0}x{:.0}pt",
                    s.page + 1,
                    s.path,
                    s.size.0,
                    s.size.1
                )
            })
            .collect();
        outln!(
            "  {hash:016x} {len}B {px} drawn {} times: {}",
            list.len(),
            uses.join(", ")
        );
    }
}
