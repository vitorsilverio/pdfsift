//! `pdfsift <file.pdf>`: the PDFium side of the conversion (open the file, read the
//! outline, run the layout pipeline) and the output. The Markdown itself is built by
//! the pure [`crate::markdown::render`] (or, with `--json`, [`crate::json::document`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use pdfium_render::prelude::*;

use crate::assets::{Assets, Target};
use crate::decorative::{self, Reason};
use crate::images::{self, Stats};

use crate::engine::PdfError;
use crate::markdown::{self, HeadingSource, OutlineEntry, ScanNote};
use crate::{engine, figures, json, layout, scanned, tags};

/// How the lines of a paragraph are emitted (`--line-breaks`, achado 053).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineBreaks {
    /// One line per paragraph (the 1.0 contract).
    #[default]
    Joined,
    /// One sentence per line, as soft line breaks. Markdown only.
    Sentence,
}

pub struct Options {
    /// Line breaks inside paragraphs (Markdown only; JSON is unaffected).
    pub line_breaks: LineBreaks,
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
    /// Emit the JSON document ([`crate::json`]) instead of Markdown.
    pub json: bool,
    /// `--password` for an encrypted PDF.
    pub password: Option<String>,
}

/// The converted text (Markdown, or JSON with [`Options::json`]) and every warning of
/// the conversion. Images are already written.
pub struct Converted {
    pub text: String,
    pub warnings: Vec<String>,
    /// No selected page has text (exit 4, decision 0007): the text is still complete,
    /// so the caller writes it and then reports this.
    pub no_text: Option<PdfError>,
    /// With [`Options::json`]: the document the text was serialized from, for callers
    /// that search it (`pdfsift find`).
    pub document: Option<json::Document>,
    /// The page number printed on each page, when one is known ([`crate::folio`]).
    pub printed: Vec<Option<String>>,
}

/// Outline guards: a malicious outline can be arbitrarily deep, long or cyclic.
pub(crate) const MAX_OUTLINE_DEPTH: usize = 16;
pub(crate) const MAX_OUTLINE_ENTRIES: usize = 10_000;

/// The outline, flattened in document order; entries without a page destination are
/// skipped (their children are kept). `/Next` and `/First` links can form cycles that
/// PDFium only breaks for a node pointing to itself, so every node is visited once
/// and at most [`MAX_OUTLINE_ENTRIES`] nodes are visited in all.
pub(crate) fn outline(doc: &PdfDocument) -> Vec<OutlineEntry> {
    fn walk<'a>(
        first: PdfBookmark<'a>,
        depth: usize,
        seen: &mut HashSet<PdfBookmark<'a>>,
        out: &mut Vec<OutlineEntry>,
    ) {
        let mut next = Some(first);
        while let Some(bm) = next {
            // The set is only queried, never iterated: the order stays the outline's.
            if seen.len() >= MAX_OUTLINE_ENTRIES || !seen.insert(bm.clone()) {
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
                walk(child, depth + 1, seen, out);
            }
            next = bm.next_sibling();
        }
    }
    let mut out = Vec::new();
    if let Some(root) = doc.bookmarks().root() {
        walk(root, 1, &mut HashSet::new(), &mut out);
    }
    out
}

/// Classifies the selected pages (achado 017) and writes the scanned ones through
/// `sink` (None with `--no-images`): the page's own JPEG when it is the whole page
/// ([`images::scan_jpeg`]), a rendered PNG otherwise. A page whose only visible text is page furniture (a stamped page number on a
/// scan: [`scanned::PageKind::Mixed`] with no body block) is a scan too.
pub(crate) fn scan_notes(
    doc: &PdfDocument,
    raw: Option<&tags::RawDoc>,
    pages: &[layout::Page],
    selected: Option<&BTreeSet<usize>>,
    mut sink: Option<&mut dyn scanned::AssetSink>,
) -> (BTreeMap<usize, ScanNote>, Vec<String>) {
    use scanned::PageKind;
    let mut notes = BTreeMap::new();
    let mut warnings = Vec::new();
    for (i, (page, p)) in doc.pages().iter().zip(pages).enumerate() {
        if selected.is_some_and(|s| !s.contains(&p.number)) {
            continue;
        }
        crate::watchdog::tick(Some(p.number));
        let mut facts = scanned::PageFacts::new(
            p.width,
            p.height,
            scanned::page_images(&page, &p.frame),
            &p.chars,
        );
        facts.content = scanned::content_area(pages, i);
        let note = match scanned::classify(&facts) {
            PageKind::Scanned => None,
            PageKind::Mixed if p.blocks.is_empty() => None,
            PageKind::ScannedWithOcr => Some(ScanNote::OcrLayer),
            PageKind::Text | PageKind::Mixed => Some(ScanNote::NotScanned),
        };
        let note = note.unwrap_or_else(|| {
            // --no-images: the page is reported, not rendered.
            let Some(sink) = sink.as_deref_mut() else {
                return ScanNote::Scanned { image: None };
            };
            // One upright JPEG and nothing else visible: copy it (achado 017).
            let jpeg = raw.and_then(|r| {
                let rp = r.page(PdfPageIndex::try_from(i).ok()?)?;
                images::scan_jpeg(r, &rp)
            });
            let image = match jpeg {
                Some(jpg) => sink.write(&scanned::page_image_name(p.number, "jpg"), &jpg),
                None => scanned::render_page_png(&page)
                    .and_then(|png| sink.write(&scanned::page_image_name(p.number, "png"), &png)),
            };
            match image {
                Ok(link) => ScanNote::Scanned { image: Some(link) },
                Err(e) => {
                    warnings.push(scan_not_saved_warning(p.number, &format!("{e:#}")));
                    ScanNote::Scanned { image: None }
                }
            }
        });
        notes.insert(p.number, note);
    }
    (notes, warnings)
}

/// `pdfsift <file.pdf>`: converts, prints the warnings (unless `--quiet`) and writes
/// the output to the `-o` file or stdout.
pub fn run(file: &Path, opts: &Options) -> Result<()> {
    let out = convert(file, opts)?;
    if !opts.quiet {
        for w in &out.warnings {
            eprintln!("warning: {w}");
        }
    }
    match &opts.output {
        Some(path) => {
            std::fs::write(path, out.text.as_bytes()).with_context(|| output_not_writable(path))?
        }
        None => write_stdout(out.text.as_bytes())?,
    }
    match out.no_text {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// Converts `file` without printing anything (`opts.output` and `opts.quiet` only
/// decide where images go and nothing else): for `run` and for callers that want the
/// text in memory.
pub fn convert(file: &Path, opts: &Options) -> Result<Converted> {
    let pdfium = engine::load()?;
    let password = opts.password.as_deref();
    let opened = engine::open(pdfium, file, password)?;
    let doc = &opened.doc;
    let raw_doc = &opened.raw;
    let count = usize::try_from(doc.pages().len()).unwrap_or(0);
    check_selection(file, count, opts.pages.as_deref())?;
    let (pages, labels) = layout::analyze_with_labels(doc, raw_doc.as_ref());
    let printed = crate::folio::printed(&pages, &labels);
    crate::watchdog::tick(None);
    let selected: Option<BTreeSet<usize>> = opts.pages.as_ref().map(|p| {
        p.iter()
            .filter_map(|&i| usize::try_from(i).ok())
            .map(|i| i + 1)
            .collect()
    });
    let mut warnings = opened.warnings.clone();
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
    let (scans, scan_warnings) = scan_notes(
        doc,
        raw_doc.as_ref(),
        &pages,
        selected.as_ref(),
        assets.as_mut().map(|a| a as &mut dyn scanned::AssetSink),
    );
    warnings.extend(scan_warnings);
    let (found, figure_labels, report) = collect_images(
        doc,
        raw_doc.as_ref(),
        &pages,
        selected.as_ref(),
        &scans,
        assets.as_mut(),
        &mut warnings,
    );
    if opts.image_stats {
        let s = &report.stats;
        eprintln!(
            "images: found={} placed={} written={} reused={} decorative={} (artifact={} \
             tiny={} rule={} repeated={}) failed={} capped={} jpeg={} png={} figures={} \
             merged={} labels={}",
            s.found,
            report.placed,
            assets.as_ref().map_or(0, Assets::written),
            report.reused,
            report.decorative.values().sum::<usize>(),
            report.decorative.get(&Reason::Artifact).unwrap_or(&0),
            report.decorative.get(&Reason::Tiny).unwrap_or(&0),
            report.decorative.get(&Reason::Rule).unwrap_or(&0),
            report.decorative.get(&Reason::Repeated).unwrap_or(&0),
            s.failed,
            s.capped,
            report.jpeg,
            report.png,
            report.figures,
            report.merged,
            report.labels,
        );
        for f in &report.figure_log {
            eprintln!("figure: {f}");
        }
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
        images: found,
        scans,
        figures: figure_labels,
        links: crate::links::document_links(doc, &pages),
        lang: raw_doc.as_ref().and_then(tags::RawDoc::language),
    };
    let (text, document) = if opts.json {
        let mut jdoc = json::document(&pages, &outline(doc), &mopts);
        warnings.append(&mut jdoc.warnings);
        jdoc.warnings = warnings.clone();
        (json::to_string(&jdoc), Some(jdoc))
    } else {
        let out = markdown::render(&pages, &outline(doc), &mopts);
        warnings.extend(out.warnings);
        (
            match opts.line_breaks {
                LineBreaks::Joined => out.markdown,
                LineBreaks::Sentence => crate::linebreaks::sentence_per_line(&out.markdown),
            },
            None,
        )
    };
    let no_text = no_text(file, &pages, mopts.pages.as_ref(), &mopts.scans);
    Ok(Converted {
        text,
        warnings,
        no_text,
        document,
        printed,
    })
}

/// `--pages` must name pages that exist: a usage error with the page count, so the
/// caller can fix the range in one step (decision 0007).
pub(crate) fn check_selection(
    file: &Path,
    count: usize,
    pages: Option<&[PdfPageIndex]>,
) -> Result<(), PdfError> {
    if count == 0 {
        return Err(PdfError::Damaged(
            file.to_path_buf(),
            "it has no pages".into(),
        ));
    }
    let Some(pages) = pages else { return Ok(()) };
    if pages.is_empty() {
        return Err(PdfError::Usage(
            "--pages selects no page; use e.g. --pages 1-3".into(),
        ));
    }
    let max = pages.iter().filter_map(|&i| usize::try_from(i).ok()).max();
    if let Some(max) = max.filter(|&m| m >= count) {
        let pages = if count == 1 { "page" } else { "pages" };
        return Err(PdfError::Usage(format!(
            "{}: --pages asks for page {}, but it has {count} {pages}; choose pages within \
             1-{count}",
            file.display(),
            max + 1,
        )));
    }
    Ok(())
}

/// Exit 4 (decision 0007): no selected page has text, so the Markdown holds only notes
/// and page images. Pages with an OCR layer have text.
fn no_text(
    file: &Path,
    pages: &[layout::Page],
    selected: Option<&BTreeSet<usize>>,
    scans: &BTreeMap<usize, ScanNote>,
) -> Option<PdfError> {
    let chosen: Vec<&layout::Page> = pages
        .iter()
        .filter(|p| selected.is_none_or(|s| s.contains(&p.number)))
        .collect();
    if chosen.is_empty() || chosen.iter().any(|p| !p.blocks.is_empty()) {
        return None;
    }
    let scanned = chosen
        .iter()
        .any(|p| matches!(scans.get(&p.number), Some(ScanNote::Scanned { .. })));
    Some(no_text_error(
        file,
        scanned,
        chosen.len() == 1,
        selected.is_some(),
    ))
}

/// The exit-4 error: what the pages are (`scanned`: scanned images, else blank or images
/// only), how many (`one`), and whether `--pages` chose them.
pub(crate) fn no_text_error(file: &Path, scanned: bool, one: bool, selected: bool) -> PdfError {
    let what = match (selected, one) {
        (true, true) => "the selected page is",
        (true, false) => "the selected pages are",
        (false, true) => "its only page is",
        (false, false) => "all its pages are",
    };
    // The output is written before this error, so the caller still gets the page
    // notes and images; the message says so to keep the output from being discarded.
    PdfError::NoText(if scanned {
        let scans = if one {
            "a scanned image"
        } else {
            "scanned images"
        };
        format!(
            "{}: no extractable text: {what} {scans} (the output written has only page \
             notes and images); run OCR, e.g. `ocrmypdf in.pdf out.pdf`, and convert its \
             output",
            file.display()
        )
    } else {
        format!(
            "{}: no extractable text: {what} blank or images only (the output was written \
             anyway); choose other pages with --pages, or run OCR if they show text",
            file.display()
        )
    })
}

/// What image export did, for `--image-stats` and the tests.
#[derive(Default)]
pub(crate) struct ImageReport {
    stats: Stats,
    /// Images placed in the Markdown (each reference counts).
    placed: usize,
    /// References to data already written (same [`images::Key`]).
    reused: usize,
    /// Images of the selected pages left out as decorative, per reason (achado 019).
    decorative: BTreeMap<Reason, usize>,
    jpeg: usize,
    png: usize,
    /// Figures rendered as one picture (achado 020), image objects merged into them,
    /// label blocks taken out of the text, and one line per figure for `--image-stats`.
    pub figures: usize,
    merged: usize,
    labels: usize,
    figure_log: Vec<String>,
    /// Distinct image data placed (decorative ones left out), for `pdfsift info`.
    pub distinct: BTreeSet<images::Key>,
}

/// One thing to place on a page: an image object or a figure region.
enum Entry<'a> {
    Image(&'a images::Candidate),
    Figure(&'a figures::Region),
}

/// Finds, writes and names the images of the selected pages (achado 016). Names follow
/// the reading order of the page (`p003-01` is the first image read on page 3); the same
/// data drawn again (achado 015, rule 4) refers to the file already written. Scanned
/// pages are skipped: the page itself is rendered (achado 017). Decorative images
/// (achado 019) are left out; repetition is judged over the whole document, whatever
/// `--pages` selects, so the decision does not depend on the selection.
pub(crate) fn collect_images(
    doc: &PdfDocument,
    raw: Option<&tags::RawDoc>,
    pages: &[layout::Page],
    selected: Option<&BTreeSet<usize>>,
    scans: &BTreeMap<usize, ScanNote>,
    mut assets: Option<&mut Assets>,
    warnings: &mut Vec<String>,
) -> (
    Vec<markdown::Image>,
    Vec<markdown::FigureLabels>,
    ImageReport,
) {
    let mut report = ImageReport::default();
    let mut out = Vec::new();
    let mut labels = Vec::new();
    let Some(raw) = raw else {
        return (out, labels, report);
    };
    // Pass 1: the candidates of every page (no decoding), for the decorative filter.
    let mut per_page: Vec<Vec<images::Candidate>> = Vec::with_capacity(pages.len());
    let mut texts: Vec<decorative::PageText> = Vec::with_capacity(pages.len());
    for (i, lp) in pages.iter().enumerate() {
        crate::watchdog::tick(Some(lp.number));
        let scanned = matches!(
            scans.get(&lp.number),
            Some(ScanNote::Scanned { .. } | ScanNote::OcrLayer)
        );
        texts.push(decorative::page_text(lp, !scanned));
        let rp = PdfPageIndex::try_from(i).ok().and_then(|i| raw.page(i));
        let found = match rp {
            Some(rp) if !scanned => {
                let mut scratch = Stats::default();
                let stats = if selected.is_none_or(|s| s.contains(&lp.number)) {
                    &mut report.stats
                } else {
                    &mut scratch
                };
                images::candidates(raw, &rp, &lp.frame, stats)
            }
            _ => Vec::new(),
        };
        per_page.push(found);
    }
    let occs: Vec<decorative::Occurrence> = per_page
        .iter()
        .enumerate()
        .flat_map(|(p, found)| {
            found.iter().map(move |c| decorative::Occurrence {
                page: p,
                rect: c.rect,
                key: c.key,
                pixels: (c.key.2, c.key.3),
                artifact: c.artifact,
                alt: c.alt.is_some(),
            })
        })
        .collect();
    let mut verdicts = decorative::classify(&occs, &texts, markdown::body_size(pages)).into_iter();

    // Pass 2: place, encode and name the rest, on the selected pages.
    let mut budget = images::MAX_IMAGES;
    let mut failures = ImageFailures::default();
    let mut written: BTreeMap<images::Key, String> = BTreeMap::new();
    for (i, (lp, all)) in pages.iter().zip(per_page).enumerate() {
        let number = lp.number;
        crate::watchdog::tick(Some(number));
        let wanted = selected.is_none_or(|s| s.contains(&number));
        let mut found = Vec::new();
        for c in all {
            match verdicts.next().flatten() {
                Some(reason) if wanted => *report.decorative.entry(reason).or_default() += 1,
                Some(_) => {}
                None => found.push(c),
            }
        }
        let scanned = matches!(
            scans.get(&number),
            Some(ScanNote::Scanned { .. } | ScanNote::OcrLayer)
        );
        if !wanted || scanned {
            continue;
        }
        let Some(rp) = PdfPageIndex::try_from(i).ok().and_then(|i| raw.page(i)) else {
            continue;
        };
        let page = PdfPageIndex::try_from(i)
            .ok()
            .and_then(|i| doc.pages().get(i).ok());
        // Figures rendered as one picture (achado 020); their image objects are merged.
        let regions = match &page {
            Some(page) => figures::detect(
                lp,
                &layout::extract::page_drawings(page, &rp.object_marks(), &lp.frame),
                &figures::figure_tags(&rp.structure()),
            ),
            None => Vec::new(),
        };
        let before = found.len();
        found.retain(|c| {
            let top = c.path.first().copied().unwrap_or(usize::MAX);
            !regions.iter().any(|r| r.holds_image(top, &c.rect))
        });
        report.merged += before - found.len();
        if found.is_empty() && regions.is_empty() {
            continue;
        }
        let entries: Vec<Entry> = found
            .iter()
            .map(Entry::Image)
            .chain(regions.iter().map(Entry::Figure))
            .collect();
        // Images of one figure form are placed together, at the form's bounds.
        let rects: Vec<layout::Rect> = entries
            .iter()
            .map(|e| match e {
                Entry::Image(f) => f.figure.map_or(f.rect, |(_, r)| r),
                Entry::Figure(r) => r.rect,
            })
            .collect();
        let own = |e: &Entry| match e {
            Entry::Image(f) => f.rect,
            Entry::Figure(r) => r.rect,
        };
        let slots = markdown::place_images(lp, &rects);
        let mut order: Vec<usize> = (0..entries.len()).collect();
        order.sort_by(|&a, &b| {
            slots[a]
                .cmp(&slots[b])
                .then(rects[a].top.total_cmp(&rects[b].top))
                .then(rects[a].left.total_cmp(&rects[b].left))
                .then(own(&entries[a]).top.total_cmp(&own(&entries[b]).top))
                .then(own(&entries[a]).left.total_cmp(&own(&entries[b]).left))
        });
        let mut n = 0;
        let mut prev: Option<(usize, String)> = None;
        for &k in &order {
            let c = match entries[k] {
                Entry::Image(c) => c,
                Entry::Figure(r) => {
                    prev = None;
                    // No picture (`--no-images`, the cap, a failed render): the
                    // placeholder and the labels as one comment (markdown).
                    let dest = match (assets.as_deref_mut(), &page) {
                        (Some(_), _) if budget == 0 => {
                            report.stats.capped += 1;
                            None
                        }
                        (Some(a), Some(page)) => {
                            let written =
                                figures::render_region_png(page, &r.rect).and_then(|png| {
                                    a.write(&figures::figure_name(number, n + 1), &png)
                                });
                            match written {
                                Ok(link) => {
                                    n += 1;
                                    budget -= 1;
                                    report.png += 1;
                                    Some(link)
                                }
                                Err(e) => {
                                    failures.figures.push((number, format!("{e:#}")));
                                    None
                                }
                            }
                        }
                        _ => None,
                    };
                    let rendered = dest.is_some();
                    report.figures += 1;
                    if rendered {
                        report.labels += r.blocks.len();
                    }
                    report.figure_log.push(format!(
                        "page {number} {:?} x={:.1} y={:.1} w={:.1} h={:.1} objects={} labels={}",
                        r.source,
                        r.rect.left,
                        r.rect.top,
                        r.rect.width(),
                        r.rect.height(),
                        r.objects.len(),
                        r.blocks.len()
                    ));
                    labels.push(markdown::FigureLabels {
                        page: number,
                        rect: r.rect,
                        blocks: r.blocks.clone(),
                        rendered,
                    });
                    report.placed += 1;
                    out.push(markdown::Image {
                        page: number,
                        rect: r.rect,
                        dest,
                        alt: r.alt.clone().unwrap_or_default(),
                    });
                    continue;
                }
            };
            let dest = match assets.as_deref_mut() {
                None => None,
                Some(_) if written.contains_key(&c.key) => {
                    report.reused += 1;
                    written.get(&c.key).cloned()
                }
                Some(a) => {
                    if budget == 0 {
                        report.stats.capped += 1;
                        continue;
                    }
                    let Some((format, bytes)) = images::encode(raw, &rp, c) else {
                        report.stats.failed += 1;
                        failures.decode.push(number);
                        continue;
                    };
                    budget -= 1;
                    n += 1;
                    let name = format!("p{number:03}-{n:02}.{}", format.ext());
                    match a.write(&name, &bytes) {
                        Ok(link) => {
                            match format {
                                images::Format::Jpeg => report.jpeg += 1,
                                images::Format::Png => report.png += 1,
                            }
                            written.insert(c.key, link.clone());
                            Some(link)
                        }
                        Err(e) => {
                            failures.write.push((number, format!("{e:#}")));
                            continue;
                        }
                    }
                }
            };
            // Several images of one figure share its alt text: say it once.
            let mut alt = c.alt.clone().unwrap_or_default();
            let key = c.figure.map(|(g, _)| (g, alt.clone()));
            if key.is_some() && key == prev {
                alt.clear();
            }
            prev = key;
            report.placed += 1;
            report.distinct.insert(c.key);
            out.push(markdown::Image {
                page: number,
                rect: rects[k],
                dest,
                alt,
            });
        }
    }
    warnings.extend(failures.warnings());
    if budget == 0 {
        warnings.push(too_many_images_warning());
    }
    (out, labels, report)
}

pub(crate) fn too_many_images_warning() -> String {
    format!(
        "more than {} images: the rest were not written; use --pages to convert the \
         document in parts",
        images::MAX_IMAGES
    )
}

/// The scanned page was found but its image file could not be written.
pub(crate) fn scan_not_saved_warning(page: usize, why: &str) -> String {
    format!(
        "page {page}: the scanned page could not be saved as an image ({why}); view the PDF \
         to see it"
    )
}

/// Image failures, gathered so that a document with many broken images gets one
/// warning per kind of failure instead of one per image.
#[derive(Default)]
pub(crate) struct ImageFailures {
    /// Pages of the images that could not be decoded (one entry per image).
    pub(crate) decode: Vec<usize>,
    /// Page and error of each image that could not be written.
    pub(crate) write: Vec<(usize, String)>,
    /// Page and error of each figure that could not be rendered.
    pub(crate) figures: Vec<(usize, String)>,
}

impl ImageFailures {
    pub(crate) fn warnings(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.decode.is_empty() {
            out.push(format!(
                "{} on {} could not be decoded and {} left out; view the PDF to see {}",
                count(self.decode.len(), "image"),
                pages_of(&self.decode),
                if self.decode.len() == 1 {
                    "was"
                } else {
                    "were"
                },
                if self.decode.len() == 1 { "it" } else { "them" },
            ));
        }
        if let Some((_, e)) = self.write.first() {
            let pages: Vec<usize> = self.write.iter().map(|(p, _)| *p).collect();
            out.push(format!(
                "{} on {} could not be written ({e}); check that the assets directory is \
                 writable, or pass --assets <dir> or --no-images",
                count(pages.len(), "image"),
                pages_of(&pages),
            ));
        }
        if let Some((_, e)) = self.figures.first() {
            let pages: Vec<usize> = self.figures.iter().map(|(p, _)| *p).collect();
            out.push(format!(
                "{} on {} could not be rendered ({e}); their labels are kept as text, \
                 view the PDF to see them",
                count(pages.len(), "figure"),
                pages_of(&pages),
            ));
        }
        out
    }
}

/// "1 image", "3 images".
fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// "page 3", "pages 3-5,8" (sorted, repeats removed).
fn pages_of(pages: &[usize]) -> String {
    let set: BTreeSet<usize> = pages.iter().copied().collect();
    let list: Vec<usize> = set.into_iter().collect();
    let word = if list.len() == 1 { "page" } else { "pages" };
    format!("{word} {}", markdown::page_ranges(&list))
}

/// The `-o` file cannot be written.
pub(crate) fn output_not_writable(path: &Path) -> String {
    format!(
        "{}: cannot write the output; check that the folder exists and is writable",
        path.display()
    )
}

/// Start of the error when stdout cannot be written (disk full, closed descriptor).
pub(crate) const STDOUT_FAILED: &str = "cannot write to stdout";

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
        eprintln!("error: {STDOUT_FAILED}: {e}");
        std::process::exit(1);
    }
}

/// Writes to stdout; a closed pipe (`pdfsift x.pdf | head`) is not an error.
pub fn write_stdout(bytes: &[u8]) -> Result<()> {
    let mut so = io::stdout().lock();
    match so.write_all(bytes).and_then(|()| so.flush()) {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        r => r.context(STDOUT_FAILED),
    }
}
