//! `pdfsift <file.pdf>`: the PDFium side of the conversion (open the file, read the
//! outline, run the layout pipeline) and the output. The Markdown itself is built by
//! the pure [`crate::markdown::render`].

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use pdfium_render::prelude::*;

use crate::assets::{self, Assets, Target};
use crate::images::{self, Stats};
use crate::markdown::{self, HeadingSource, OutlineEntry};
use crate::{engine, layout, tags};

pub struct Options {
    /// 0-based page indices; None = all.
    pub pages: Option<Vec<PdfPageIndex>>,
    pub output: Option<PathBuf>,
    pub page_markers: bool,
    pub quiet: bool,
    pub heading_source: HeadingSource,
    /// Write images (`Some`, with an optional `--assets` directory) or not (`--no-images`).
    pub images: Option<Option<PathBuf>>,
    /// Debug: print image counts to stderr (hidden `--image-stats`).
    pub image_stats: bool,
}

/// Outline depth guard: a malicious outline can be arbitrarily deep or cyclic.
const MAX_OUTLINE_DEPTH: usize = 16;
const MAX_OUTLINE_ENTRIES: usize = 10_000;

fn outline(doc: &PdfDocument) -> Vec<OutlineEntry> {
    fn walk(first: &PdfBookmark, depth: usize, out: &mut Vec<OutlineEntry>) {
        // iter_siblings() does not include the node itself.
        for bm in std::iter::once(first.clone()).chain(first.iter_siblings()) {
            if out.len() >= MAX_OUTLINE_ENTRIES {
                return;
            }
            let page = bm
                .destination()
                .and_then(|d| d.page_index().ok())
                .and_then(|i| usize::try_from(i).ok());
            if let Some(i) = page {
                out.push(OutlineEntry {
                    title: bm.title().unwrap_or_default(),
                    level: depth,
                    page: i + 1,
                });
            }
            if depth < MAX_OUTLINE_DEPTH
                && let Some(child) = bm.first_child()
            {
                walk(&child, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(root) = doc.bookmarks().root() {
        walk(&root, 1, &mut out);
    }
    out
}

pub fn run(file: &Path, opts: &Options) -> Result<()> {
    let pdfium = engine::load()?;
    let doc = pdfium.load_pdf_from_file(file, None).with_context(|| {
        format!(
            "cannot open {} (is it a PDF? encrypted PDFs are not supported yet)",
            file.display()
        )
    })?;
    let raw_doc = tags::RawDoc::open(doc.bindings(), &file.to_string_lossy());
    let pages = layout::analyze_document(&doc, raw_doc.as_ref());
    let selected: Option<BTreeSet<usize>> = opts.pages.as_ref().map(|p| {
        p.iter()
            .filter_map(|&i| usize::try_from(i).ok())
            .map(|i| i + 1)
            .collect()
    });
    let mut warnings = Vec::new();
    let mut assets = match &opts.images {
        None => None,
        Some(dir) => {
            let target = match &opts.output {
                Some(p) => Target::File(p),
                None => Target::Stdout,
            };
            Some(Assets::resolve(file, target, dir.as_deref())?)
        }
    };
    let (found, stats) = collect_images(
        &doc,
        raw_doc.as_ref(),
        &pages,
        selected.as_ref(),
        assets.as_mut(),
        &mut warnings,
    );
    if opts.image_stats {
        let written = assets.as_ref().map_or(0, Assets::written);
        let jpeg = found.iter().filter(|i| i.1 == images::Format::Jpeg).count();
        eprintln!(
            "images: found={} placed={} written={written} deduped={} skipped_small={} failed={} capped={} jpeg={jpeg} png={}",
            stats.found,
            found.len(),
            if assets.is_some() {
                found.len() - written
            } else {
                0
            },
            stats.skipped_small,
            stats.failed,
            stats.capped,
            found.len() - jpeg,
        );
    }
    let mopts = markdown::Options {
        source_name: file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        pages: selected,
        page_markers: opts.page_markers,
        heading_source: opts.heading_source,
        images_dir: assets
            .as_ref()
            .filter(|a| a.written() > 0)
            .map(|a| a.display_dir().to_string()),
        images: found.into_iter().map(|i| i.0).collect(),
    };
    let out = markdown::render(&pages, &outline(&doc), &mopts);
    if !opts.quiet {
        for w in warnings.iter().chain(&out.warnings) {
            eprintln!("warning: {w}");
        }
    }
    match &opts.output {
        Some(path) => std::fs::write(path, out.markdown.as_bytes())
            .with_context(|| format!("cannot write {}", path.display())),
        None => write_stdout(out.markdown.as_bytes()),
    }
}

/// Finds, writes and names the images of the selected pages (achado 016). Names follow
/// the reading order of the page (`p003-01` is the first image read on page 3); bytes
/// already written under another name are referenced again (dedupe by content).
fn collect_images(
    doc: &PdfDocument,
    raw: Option<&tags::RawDoc>,
    pages: &[layout::Page],
    selected: Option<&BTreeSet<usize>>,
    mut assets: Option<&mut Assets>,
    warnings: &mut Vec<String>,
) -> (Vec<(markdown::Image, images::Format)>, Stats) {
    let mut stats = Stats::default();
    let mut budget = images::MAX_IMAGES;
    let mut out = Vec::new();
    for (i, page) in doc.pages().iter().enumerate() {
        let number = i + 1;
        if selected.is_some_and(|s| !s.contains(&number)) {
            continue;
        }
        let Some(lp) = pages.get(i) else { continue };
        let rp = PdfPageIndex::try_from(i)
            .ok()
            .and_then(|i| raw.and_then(|r| r.page(i)));
        let found = images::page_images(
            doc,
            &page,
            rp.as_ref(),
            &mut budget,
            &mut stats,
            warnings,
            number,
        );
        // Images of one figure form are placed together, at the form's bounds.
        let rects: Vec<layout::Rect> = found
            .iter()
            .map(|f| f.figure.map_or(f.rect, |(_, r)| r))
            .collect();
        let slots = markdown::place_images(lp, &rects);
        let mut order: Vec<usize> = (0..found.len()).collect();
        order.sort_by(|&a, &b| {
            slots[a]
                .cmp(&slots[b])
                .then(rects[a].top.total_cmp(&rects[b].top))
                .then(rects[a].left.total_cmp(&rects[b].left))
                .then(found[a].rect.top.total_cmp(&found[b].rect.top))
                .then(found[a].rect.left.total_cmp(&found[b].rect.left))
        });
        let mut prev: Option<(usize, String)> = None;
        for (n, &k) in order.iter().enumerate() {
            let img = &found[k];
            // Several images of one figure share its alt text: say it once.
            let mut alt = img.alt.clone().unwrap_or_default();
            let key = img.figure.map(|(g, _)| (g, alt.clone()));
            if key.is_some() && key == prev {
                alt.clear();
            }
            prev = key;
            let name = format!("p{number:03}-{:02}.{}", n + 1, img.format.ext());
            let dest = match assets.as_deref_mut() {
                None => None,
                Some(a) => match a.write(&name, &img.bytes) {
                    Ok(link) => Some(assets::md_destination(&link)),
                    Err(e) => {
                        warnings.push(format!("page {number}: image not written: {e:#}"));
                        continue;
                    }
                },
            };
            out.push((
                markdown::Image {
                    page: number,
                    rect: rects[k],
                    dest,
                    alt,
                },
                img.format,
            ));
        }
    }
    (out, stats)
}

/// One line to stdout for the streaming debug commands (see the `outln!` macro). These
/// write as they go (a `--chars` dump can be large), so instead of threading a `Result`
/// through every printer, a closed pipe exits with status 0 (the reader is gone, which is
/// what `| head` means) and any other write error exits with status 1.
pub fn print_line(args: std::fmt::Arguments) {
    let mut so = io::stdout().lock();
    if let Err(e) = so.write_fmt(args).and_then(|()| {
        so.write_all(
            b"
",
        )
    }) {
        if e.kind() == io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
        eprintln!("error: cannot write to stdout: {e}");
        std::process::exit(1);
    }
}

/// Writes to stdout; a closed pipe (`pdfsift x.pdf | head`) is not an error.
pub fn write_stdout(bytes: &[u8]) -> Result<()> {
    let mut so = io::stdout().lock();
    match so.write_all(bytes).and_then(|()| so.flush()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        r => r.context("cannot write to stdout"),
    }
}
