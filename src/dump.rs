//! `pdfsift dump`: prints the raw primitives PDFium extracts, in content-stream order.
//!
//! Coordinates are in PDF points (1/72 inch) with the origin at the TOP-left of the page
//! (PDF itself uses bottom-left; we flip y so that reading top-to-bottom is natural).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use pdfium_render::prelude::*;

use crate::{engine, tags};

pub struct Options {
    /// 0-based page indices; None = all.
    pub pages: Option<Vec<PdfPageIndex>>,
    pub paths: bool,
    pub tags: bool,
}

pub fn parse_pages(spec: Option<&str>) -> Result<Option<Vec<PdfPageIndex>>> {
    let Some(spec) = spec else { return Ok(None) };
    let mut out = Vec::new();
    for part in spec.split(',') {
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (
                a.trim().parse::<PdfPageIndex>()?,
                b.trim().parse::<PdfPageIndex>()?,
            ),
            None => {
                let n = part.trim().parse::<PdfPageIndex>()?;
                (n, n)
            }
        };
        if a < 1 || b < a {
            bail!("invalid page range: {part}");
        }
        out.extend((a - 1)..b);
    }
    Ok(Some(out))
}

pub fn run(file: &Path, opts: &Options) -> Result<()> {
    let pdfium = engine::load()?;
    let doc = pdfium
        .load_pdf_from_file(file, None)
        .with_context(|| format!("cannot open {}", file.display()))?;
    let raw = tags::RawDoc::open(doc.bindings(), &file.to_string_lossy());

    // ---- document ----
    println!("== document: {}", file.display());
    println!("version:  {:?}", doc.version());
    println!("pages:    {}", doc.pages().len());
    for (label, tag) in [
        ("title", PdfDocumentMetadataTagType::Title),
        ("author", PdfDocumentMetadataTagType::Author),
        ("creator", PdfDocumentMetadataTagType::Creator),
        ("producer", PdfDocumentMetadataTagType::Producer),
    ] {
        if let Some(t) = doc.metadata().get(tag) {
            println!("{label:<9} {:?}", t.value());
        }
    }
    let tagged = raw.as_ref().map(|r| r.is_tagged());
    println!(
        "tagged:   {}",
        tagged.map_or("unknown".into(), |t| t.to_string())
    );

    println!("outline:");
    match doc.bookmarks().root() {
        Some(root) => print_bookmarks(&root, 1),
        None => println!("  (none)"),
    }

    // ---- pages ----
    let indices: Vec<PdfPageIndex> = match &opts.pages {
        Some(p) => p.clone(),
        None => (0..doc.pages().len()).collect(),
    };
    for idx in indices {
        let page = match doc.pages().get(idx) {
            Ok(p) => p,
            Err(_) => {
                println!("\n== page {} does not exist", idx + 1);
                continue;
            }
        };
        let raw_page = raw.as_ref().and_then(|r| r.page(idx));
        dump_page(&page, idx, raw_page.as_ref(), opts);
    }
    Ok(())
}

fn print_bookmarks(first: &PdfBookmark, depth: usize) {
    // iter_siblings() does not include the node itself.
    for bm in std::iter::once(first.clone()).chain(first.iter_siblings()) {
        let page = bm
            .destination()
            .and_then(|d| d.page_index().ok())
            .map_or("?".to_string(), |i| (i + 1).to_string());
        println!(
            "{}- {:?} (p{page})",
            "  ".repeat(depth),
            bm.title().unwrap_or_default()
        );
        if let Some(child) = bm.first_child() {
            print_bookmarks(&child, depth + 1);
        }
    }
}

struct Ctx<'a> {
    page_h: f32,
    opts: &'a Options,
    path_count: usize,
    path_area: BTreeMap<&'static str, usize>,
}

fn dump_page(page: &PdfPage, idx: PdfPageIndex, raw: Option<&tags::RawPage>, opts: &Options) {
    let (w, h) = (page.width().value, page.height().value);
    let rot = page
        .rotation()
        .map(|r| format!("{r:?}"))
        .unwrap_or_default();
    println!("\n== page {} ({w:.0} x {h:.0} pt, rotation {rot})", idx + 1);

    let mcids = raw.map(|r| r.object_mcids()).unwrap_or_default();
    let mut ctx = Ctx {
        page_h: h,
        opts,
        path_count: 0,
        path_area: BTreeMap::new(),
    };

    println!("-- objects (content-stream order; y measured from top)");
    for (i, obj) in page.objects().iter().enumerate() {
        let mcid = mcids.get(i).copied().filter(|m| *m >= 0);
        dump_object(&obj, &format!("{i:>4}"), 0, mcid, &mut ctx);
    }
    if !opts.paths && ctx.path_count > 0 {
        let sizes: Vec<String> = ctx
            .path_area
            .iter()
            .map(|(k, v)| format!("{v} {k}"))
            .collect();
        println!(
            "     paths: {} total ({})  [use --paths to list]",
            ctx.path_count,
            sizes.join(", ")
        );
    }

    let links: Vec<_> = page.links().iter().collect();
    if !links.is_empty() {
        println!("-- links");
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
            let r = link.rect().map(|r| fmt_rect(&r, h)).unwrap_or_default();
            println!("     {r}  -> {target}");
        }
    }

    if opts.tags {
        if let Some(raw) = raw {
            let tree = raw.structure();
            if !tree.is_empty() {
                println!("-- structure tree");
                for e in &tree {
                    print_elem(e, 1);
                }
            }
        }
    }
}

fn dump_object(obj: &PdfPageObject, id: &str, depth: usize, mcid: Option<i32>, ctx: &mut Ctx) {
    let indent = "  ".repeat(depth);
    let bbox = obj
        .bounds()
        .map(|q| fmt_rect(&q.to_rect(), ctx.page_h))
        .unwrap_or_default();
    let mc = mcid.map(|m| format!(" mcid={m}")).unwrap_or_default();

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
            println!(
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
            println!(
                "{id} {indent}I {bbox}  {px} filters=[{}] colorspace={cs} bpp={bpp}{mc}",
                filters.join(",")
            );
        }
        PdfPageObjectType::Path => {
            ctx.path_count += 1;
            if ctx.opts.paths {
                println!("{id} {indent}P {bbox}{mc}");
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
            println!(
                "{id} {indent}F {bbox}  form xobject, {} objects{mc}",
                form.len()
            );
            for (j, child) in form.iter().enumerate() {
                dump_object(&child, &format!("{id}.{j}"), depth + 1, None, ctx);
            }
        }
        other => println!("{id} {indent}? {bbox}  {other:?}{mc}"),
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
    println!("{line}");
    for c in &e.children {
        print_elem(c, depth + 1);
    }
}

fn fmt_rect(r: &PdfRect, page_h: f32) -> String {
    format!(
        "x={:>5.1} y={:>5.1} w={:>5.1} h={:>4.1}",
        r.left().value,
        page_h - r.top().value,
        r.width().value,
        r.height().value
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
