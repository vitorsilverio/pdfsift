//! `pdfsift toc <file.pdf>`: the table of contents with the page range of each entry,
//! so an agent can convert only the section it needs (`pdfsift file.pdf --pages 5-9`).
//!
//! Sources, most reliable first: the outline (bookmarks: the author's own structure,
//! exact destinations), else the headings the conversion detects ([`crate::markdown`]:
//! tags, then typography). The outline is taken as is here: unlike the conversion,
//! which must find each title on the page, the table of contents only needs the
//! destinations.
//!
//! [`build`] and [`text`] are pure; [`toc`] is the PDFium side.

use std::path::Path;

use anyhow::Result;
use pdfium_render::prelude::*;
use serde::Serialize;

use crate::{convert, engine, layout, markdown, tags};

/// Version of the `toc --json` format (decision 0010; `docs/schema/pdfsift.schema.json#/$defs/toc`),
/// written as its first key `schema`. Its own counter, separate from the conversion's
/// ([`crate::json::SCHEMA`]): it goes up only on an incompatible change to this output.
pub const SCHEMA: u32 = 1;

/// Where the entries come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The PDF outline (bookmarks).
    Outline,
    /// The headings detected by the conversion (tags or typography).
    Headings,
    /// Neither: the PDF has no outline and no heading was detected.
    None,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Entry {
    /// 1 = top level (outline depth or heading level).
    pub level: u8,
    pub title: String,
    /// 1-based first page.
    pub page: usize,
    /// 1-based last page of the section: the page where the next entry of the same or
    /// a higher level starts (never before `page`), or the last page of the document.
    /// That page is shared: sections rarely end at a page break (see [`build`]).
    pub end_page: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Toc {
    pub source: Source,
    /// Pages in the document.
    pub pages: usize,
    pub entries: Vec<Entry>,
}

/// Outline titles may hold line breaks and control characters (they are PDF text
/// strings): one line, single spaces.
fn clean_title(s: &str) -> String {
    let t = s
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if t.is_empty() {
        "(untitled)".to_string()
    } else {
        t
    }
}

/// Builds the table of contents from `(level, title, page)` in document order.
/// Entries pointing outside the document are dropped (a broken destination).
///
/// A section ends on the page where the next one starts, not on the page before: in
/// the corpus the next heading is usually mid-page, below the end of the previous
/// section (kitchen-sink/chrome: the `Listas` items continue at the top of p. 2, above
/// `Tabelas`; arXiv 2502.12447: p. 4 opens with the end of section 3). "Next page - 1"
/// would cut those sections; sharing the page costs at most one page of extra reading
/// when a section does start at the top (book chapters).
pub fn build(source: Source, pages: usize, raw: &[(u8, String, usize)]) -> Toc {
    let kept: Vec<(u8, String, usize)> = raw
        .iter()
        .filter(|(_, _, p)| (1..=pages).contains(p))
        .map(|(l, t, p)| ((*l).max(1), clean_title(t), *p))
        .collect();
    let entries = kept
        .iter()
        .enumerate()
        .map(|(i, (level, title, page))| {
            // Outlines are not always in page order (an appendix bookmarked before the
            // body): the range never ends before it starts.
            let next = kept[i + 1..]
                .iter()
                .find(|(l, _, _)| l <= level)
                .map_or(pages, |(_, _, p)| *p);
            Entry {
                level: *level,
                title: title.clone(),
                page: *page,
                end_page: next.clamp(*page, pages),
            }
        })
        .collect::<Vec<_>>();
    let source = if entries.is_empty() {
        Source::None
    } else {
        source
    };
    Toc {
        source,
        pages,
        entries,
    }
}

/// The text form: a comment with the source and the page count, then one list item per
/// entry, indented 2 spaces per level below the shallowest one. Ranges use an ASCII
/// hyphen, the `--pages` syntax, so they can be copied as is.
pub fn text(toc: &Toc) -> String {
    let source = match toc.source {
        Source::Outline => "outline",
        Source::Headings => "headings",
        Source::None => "nothing (no outline, no heading detected)",
    };
    let mut out = format!(
        "<!-- toc from {source}; {} page{} -->\n",
        toc.pages,
        if toc.pages == 1 { "" } else { "s" }
    );
    let min = toc.entries.iter().map(|e| e.level).min().unwrap_or(1);
    for e in &toc.entries {
        out.push_str(&"  ".repeat(usize::from(e.level - min)));
        out.push_str("- ");
        out.push_str(&e.title);
        if e.end_page == e.page {
            out.push_str(&format!(" (p. {})\n", e.page));
        } else {
            out.push_str(&format!(" (pp. {}-{})\n", e.page, e.end_page));
        }
    }
    out
}

/// Reads the table of contents of `path`: the outline when it has an entry with a
/// destination, else the headings of the conversion pipeline.
pub fn toc(path: &Path, password: Option<&str>) -> Result<Toc> {
    let pdfium = engine::load()?;
    let doc = engine::open(pdfium, path, password)?;
    let pages = usize::try_from(doc.pages().len()).unwrap_or(0);
    let outline = convert::outline(&doc);
    if !outline.is_empty() {
        let raw: Vec<(u8, String, usize)> = outline
            .into_iter()
            .map(|e| (u8::try_from(e.level).unwrap_or(u8::MAX), e.title, e.page))
            .collect();
        return Ok(build(Source::Outline, pages, &raw));
    }
    let raw_doc =
        tags::RawDoc::open_with_password(doc.bindings(), &path.to_string_lossy(), password);
    let analyzed = layout::analyze_document(&doc, raw_doc.as_ref());
    let out = markdown::render(&analyzed, &[], &markdown::Options::default());
    Ok(build(Source::Headings, pages, &out.headings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(level: u8, title: &str, page: usize) -> (u8, String, usize) {
        (level, title.to_string(), page)
    }

    fn ranges(toc: &Toc) -> Vec<(u8, usize, usize)> {
        toc.entries
            .iter()
            .map(|e| (e.level, e.page, e.end_page))
            .collect()
    }

    #[test]
    fn ranges_end_where_next_same_or_higher_level_starts() {
        let toc = build(
            Source::Outline,
            20,
            &[
                e(1, "1 Intro", 1),
                e(1, "2 Methods", 5),
                e(2, "2.1 Data", 5),
                e(2, "2.2 Model", 7),
                e(3, "2.2.1 Loss", 8),
                e(1, "3 Results", 10),
                e(1, "References", 18),
            ],
        );
        assert_eq!(
            ranges(&toc),
            [
                (1, 1, 5),
                (1, 5, 10),
                (2, 5, 7),
                (2, 7, 10),
                (3, 8, 10),
                (1, 10, 18),
                (1, 18, 20)
            ]
        );
    }

    #[test]
    fn same_page_sections_and_out_of_order_outline() {
        let toc = build(
            Source::Outline,
            10,
            &[
                e(1, "A", 3),
                e(1, "B", 3),
                e(1, "Appendix", 9),
                e(1, "Back", 2),
            ],
        );
        assert_eq!(ranges(&toc), [(1, 3, 3), (1, 3, 9), (1, 9, 9), (1, 2, 10)]);
    }

    #[test]
    fn broken_destinations_and_titles_are_cleaned() {
        let toc = build(
            Source::Outline,
            5,
            &[
                e(1, "Line\r\nbreak\t title ", 1),
                e(1, "Nowhere", 0),
                e(1, "Past the end", 6),
                e(1, " \u{1}", 2),
            ],
        );
        let titles: Vec<&str> = toc.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Line break title", "(untitled)"]);
        assert_eq!(ranges(&toc), [(1, 1, 2), (1, 2, 5)]);
    }

    #[test]
    fn empty_is_reported() {
        let toc = build(Source::Headings, 3, &[]);
        assert_eq!(toc.source, Source::None);
        assert_eq!(
            text(&toc),
            "<!-- toc from nothing (no outline, no heading detected); 3 pages -->\n"
        );
    }

    #[test]
    fn text_indents_from_the_shallowest_level() {
        // Tagged documents may start at H2.
        let toc = build(
            Source::Headings,
            12,
            &[e(2, "Methods", 5), e(3, "Data", 6), e(2, "Results", 10)],
        );
        assert_eq!(
            text(&toc),
            "<!-- toc from headings; 12 pages -->\n\
             - Methods (pp. 5-10)\n  \
             - Data (pp. 6-10)\n\
             - Results (pp. 10-12)\n"
        );
    }

    #[test]
    fn json_shape() {
        let toc = build(Source::Outline, 1, &[e(1, "Only", 1)]);
        assert_eq!(
            crate::json::to_line(SCHEMA, &toc),
            "{\"schema\":1,\"source\":\"outline\",\"pages\":1,\"entries\":[{\"level\":1,\"title\":\"Only\",\"page\":1,\"end_page\":1}]}\n"
        );
    }
}
