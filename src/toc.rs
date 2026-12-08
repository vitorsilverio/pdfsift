//! `pdfsift toc <file.pdf>`: the table of contents with the page range of each entry,
//! so an agent can convert only the section it needs (`pdfsift file.pdf --pages 5-9`).
//!
//! Sources, most reliable first: the outline (bookmarks: the author's own structure,
//! exact destinations), else the headings the conversion detects ([`crate::markdown`]:
//! tags, then typography). The outline's titles are not needed to place anything, only
//! its destinations, but some PDFs ship wrong destinations (feds-2024036.pdf: a cover
//! page was prepended afterwards, so every body entry points one page early). Each
//! destination is therefore checked against the page text ([`verify`], PDFium's plain
//! text of a page, never the layout pipeline) and moved when the title is plainly
//! elsewhere.
//!
//! [`build`], [`verify`] and [`text`] are pure; [`toc`] is the PDFium side.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Result;
use pdfium_render::prelude::*;
use serde::Serialize;

use crate::{convert, engine, layout, markdown};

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
    /// Outline destinations moved after checking the title against the page text
    /// (absent from the JSON when 0).
    #[serde(skip_serializing_if = "is_zero")]
    pub corrected: usize,
    pub entries: Vec<Entry>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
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
    ranges(source, pages, 0, prepare(pages, raw))
}

/// Drops destinations outside the document and cleans the titles.
fn prepare(pages: usize, raw: &[(u8, String, usize)]) -> Vec<(u8, String, usize)> {
    raw.iter()
        .filter(|(_, _, p)| (1..=pages).contains(p))
        .map(|(l, t, p)| ((*l).max(1), clean_title(t), *p))
        .collect()
}

/// Like [`build`] for an outline, but each destination is first checked against the
/// page text with `lines_of` (1-based page to its text lines). Order matters: the
/// corrections come before the ranges, because `end_page` is the page where the next
/// entry starts.
pub fn build_checked(
    pages: usize,
    raw: &[(u8, String, usize)],
    lines_of: &mut dyn FnMut(usize) -> Vec<String>,
) -> Toc {
    let mut kept = prepare(pages, raw);
    let corrected = verify(pages, &mut kept, lines_of);
    ranges(Source::Outline, pages, corrected, kept)
}

fn ranges(source: Source, pages: usize, corrected: usize, kept: Vec<(u8, String, usize)>) -> Toc {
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
        corrected,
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
    let fixed = match toc.corrected {
        0 => String::new(),
        1 => "; 1 destination corrected against the page text".to_string(),
        n => format!("; {n} destinations corrected against the page text"),
    };
    let mut out = format!(
        "<!-- toc from {source}; {} page{}{fixed} -->\n",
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
    let opened = engine::open(pdfium, path, password)?;
    let doc = &opened.doc;
    let pages = usize::try_from(doc.pages().len()).unwrap_or(0);
    let outline = convert::outline(doc);
    if !outline.is_empty() {
        let raw: Vec<(u8, String, usize)> = outline
            .into_iter()
            .map(|e| (u8::try_from(e.level).unwrap_or(u8::MAX), e.title, e.page))
            .collect();
        let mut lines_of = |p: usize| page_lines(doc, p);
        return Ok(build_checked(pages, &raw, &mut lines_of));
    }
    let analyzed = layout::analyze_document(doc, opened.raw.as_ref());
    let out = markdown::render(&analyzed, &[], &markdown::Options::default());
    Ok(build(Source::Headings, pages, &out.headings))
}

/// The plain text lines of a 1-based page (PDFium's text layer). A page that cannot be
/// read, or has no text layer, gives no lines: its entries stay unverified.
fn page_lines(doc: &PdfDocument, page: usize) -> Vec<String> {
    let text = i32::try_from(page.saturating_sub(1))
        .ok()
        .and_then(|i| doc.pages().get(i).ok())
        .and_then(|p| p.text().ok().map(|t| t.all()));
    text.map(|t| {
        t.split(['\r', '\n'])
            .map(str::to_string)
            .filter(|l| !l.trim().is_empty())
            .collect()
    })
    .unwrap_or_default()
}

// ---- Checking destinations against the page text ----------------------------------

/// How far from the stated page a title is looked for first (an outline shifted by a
/// prepended cover or a front-matter page count is off by 1-3 pages; FEDS: 1).
const NEAR: usize = 3;
/// A line matches a title when it starts with it and carries at most this many extra
/// characters (a page number after a leader, a trailing colon, a short subtitle). A
/// body sentence that merely starts with the title's words is longer.
const MAX_EXTRA_CHARS: usize = 12;
/// Titles with fewer letters and digits than this are not checked ("A", "II", "1"):
/// they occur everywhere.
const MIN_TITLE_CHARS: usize = 3;
/// Documents with more pages than this are not searched in full for an entry whose
/// title is not near its stated page: reading every page costs about 5 ms each.
const MAX_FULL_SEARCH_PAGES: usize = 400;

/// Lowercase words (letters and digits); ligature code points are expanded and any
/// other character separates words.
fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        let ligature = match c {
            '\u{FB00}' => Some("ff"),
            '\u{FB01}' => Some("fi"),
            '\u{FB02}' => Some("fl"),
            '\u{FB03}' => Some("ffi"),
            '\u{FB04}' => Some("ffl"),
            '\u{FB05}' | '\u{FB06}' => Some("st"),
            _ => None,
        };
        if let Some(l) = ligature {
            cur.push_str(l);
        } else if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        } else if !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Is `tok` a section number: `3`, `4.2.1`, `3.`, `IV`, `IV.`, `A.`, `(2)`?
/// A bare letter needs its punctuation (`A Survey` is a title, `A.` a number).
fn is_number_token(tok: &str) -> bool {
    let core = tok.trim_matches(|c: char| "()[]".contains(c));
    let bare = core.trim_end_matches(['.', ':', ')']);
    let punct = bare.len() != core.len() || bare.len() != tok.len();
    if bare.is_empty() {
        return false;
    }
    if bare
        .split('.')
        .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
    {
        return true;
    }
    if bare.chars().all(|c| "IVXLC".contains(c)) {
        return true;
    }
    punct && bare.chars().count() == 1 && bare.chars().all(|c| c.is_ascii_alphabetic())
}

/// The line without its leading section number: `3. Methods`, `4.2 Data`,
/// `IV. Results`, `A. Survey`, `Appendix A: Tables`, `Chapter 2 Intro`.
fn strip_number(s: &str) -> &str {
    let t = s.trim_start();
    let (first, rest) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
    let lead = first.trim_end_matches(':').to_lowercase();
    if matches!(lead.as_str(), "appendix" | "chapter" | "section" | "part") {
        let rest = rest.trim_start();
        let (num, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let bare = num.trim_end_matches([':', '.']);
        // After the keyword a lone letter is a number too (`Appendix B`).
        let letter = bare.chars().count() == 1 && bare.chars().all(|c| c.is_ascii_alphabetic());
        if !bare.is_empty() && (letter || is_number_token(num)) {
            return after;
        }
        return t;
    }
    if is_number_token(first) { rest } else { t }
}

/// Word sequences a text can be compared as: as written and without its number.
fn keys(s: &str) -> Vec<Vec<String>> {
    let a = words(s);
    let b = words(strip_number(s));
    let mut out = vec![a];
    if !b.is_empty() && b != out[0] {
        out.push(b);
    }
    out
}

/// Does `line` (as word sequences) start with the title, with a bounded tail?
fn starts_with_title(line: &[String], title: &[String]) -> Option<usize> {
    if title.is_empty() || line.len() < title.len() || line[..title.len()] != *title {
        return None;
    }
    let extra: usize = line[title.len()..]
        .iter()
        .map(|w| w.chars().count() + 1)
        .sum();
    (extra <= MAX_EXTRA_CHARS).then_some(extra)
}

/// Per-page cache of the text lines, fetched lazily.
struct Pages<'a> {
    lines_of: &'a mut dyn FnMut(usize) -> Vec<String>,
    cache: BTreeMap<usize, Vec<String>>,
}

impl Pages<'_> {
    fn lines(&mut self, page: usize) -> &[String] {
        let lines_of = &mut self.lines_of;
        self.cache.entry(page).or_insert_with(|| lines_of(page))
    }

    /// Is the title on `page`: a line, or two consecutive lines (a wrapped heading)?
    fn has(&mut self, page: usize, title: &[Vec<String>]) -> bool {
        let lines = self.lines(page);
        for i in 0..lines.len() {
            let one = keys(&lines[i]);
            for l in &one {
                if title.iter().any(|t| starts_with_title(l, t).is_some()) {
                    return true;
                }
            }
            // A heading wrapped over two lines: the first line is a proper prefix.
            if let Some(next) = lines.get(i + 1) {
                for l in &one {
                    let wraps = title.iter().any(|t| t.len() > l.len() && t.starts_with(l));
                    if !wraps {
                        continue;
                    }
                    let joined = format!("{} {}", lines[i], next);
                    if keys(&joined)
                        .iter()
                        .any(|j| title.iter().any(|t| starts_with_title(j, t).is_some()))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}

/// Checks every destination against the page text and moves the ones whose title is
/// plainly elsewhere; returns how many moved.
///
/// 1. On its stated page: kept.
/// 2. Else on p+-1..[`NEAR`] (nearest first): the offset is recorded.
/// 3. An offset shared by most checkable entries (at least two, more than half of
///    those found on their page or nearby) is tried first for the entries still unplaced.
/// 4. Still unplaced: the title is looked for on every page (up to
///    [`MAX_FULL_SEARCH_PAGES`]); exactly one page matching moves it, otherwise it
///    keeps the outline's page.
///
/// Unchecked or ambiguous entries are never moved: the outline stays the default.
pub fn verify(
    pages: usize,
    entries: &mut [(u8, String, usize)],
    lines_of: &mut dyn FnMut(usize) -> Vec<String>,
) -> usize {
    let mut cache = Pages {
        lines_of,
        cache: BTreeMap::new(),
    };
    // Per entry: None = not checkable, else the offset found (Some(None) = unplaced).
    let mut found: Vec<Option<Option<isize>>> = Vec::with_capacity(entries.len());
    let titles: Vec<Vec<Vec<String>>> = entries.iter().map(|(_, t, _)| keys(t)).collect();
    for ((_, _, page), title) in entries.iter().zip(&titles) {
        let chars: usize = title[0].iter().map(|w| w.chars().count()).sum();
        let stripped = title
            .last()
            .map_or(0, |t| t.iter().map(|w| w.chars().count()).sum());
        if chars.max(stripped) < MIN_TITLE_CHARS {
            found.push(None);
            continue;
        }
        let mut at = None;
        if cache.has(*page, title) {
            at = Some(0);
        } else {
            'near: for d in 1..=NEAR {
                for off in [d as isize, -(d as isize)] {
                    let p = *page as isize + off;
                    if (1..=pages as isize).contains(&p) && cache.has(p as usize, title) {
                        at = Some(off);
                        break 'near;
                    }
                }
            }
        }
        found.push(Some(at));
    }
    // The dominant non-zero offset.
    let checkable = found.iter().flatten().flatten().count();
    let mut votes: BTreeMap<isize, usize> = BTreeMap::new();
    for off in found.iter().flatten().flatten().filter(|o| **o != 0) {
        *votes.entry(*off).or_default() += 1;
    }
    let dominant = votes
        .iter()
        .max_by_key(|(off, n)| (**n, std::cmp::Reverse(off.abs())))
        .filter(|(_, n)| **n >= 2 && **n * 2 > checkable)
        .map(|(o, _)| *o);

    let mut moved = 0;
    for i in 0..entries.len() {
        let Some(state) = found[i] else { continue };
        let page = entries[i].2;
        let target = match state {
            Some(off) => Some(page as isize + off),
            None => {
                let by_offset = dominant
                    .map(|d| page as isize + d)
                    .filter(|p| (1..=pages as isize).contains(p))
                    .filter(|p| cache.has(*p as usize, &titles[i]));
                by_offset.or_else(|| {
                    if pages > MAX_FULL_SEARCH_PAGES {
                        return None;
                    }
                    let mut hits = (1..=pages).filter(|p| cache.has(*p, &titles[i]));
                    match (hits.next(), hits.next()) {
                        (Some(p), None) => Some(p as isize),
                        _ => None,
                    }
                })
            }
        };
        if let Some(p) = target.and_then(|p| usize::try_from(p).ok())
            && p != page
        {
            entries[i].2 = p;
            moved += 1;
        }
    }
    moved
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

    /// A fake document: the text lines of each 1-based page.
    fn doc(pages: &[&[&str]]) -> impl FnMut(usize) -> Vec<String> {
        let pages: Vec<Vec<String>> = pages
            .iter()
            .map(|p| p.iter().map(|l| l.to_string()).collect())
            .collect();
        move |p| pages.get(p - 1).cloned().unwrap_or_default()
    }

    fn pages_of(toc: &Toc) -> Vec<usize> {
        toc.entries.iter().map(|e| e.page).collect()
    }

    #[test]
    fn prepended_cover_shifts_every_entry_by_one() {
        // The outline predates the cover page (FEDS): every body entry is one page early.
        let mut d = doc(&[
            &["Working paper", "Federal Reserve"],
            &["Abstract", "We study things."],
            &["1. Introduction", "Data were collected in 2020."],
            &["Some text"],
            &["2 Literature Review"],
            &["5. Conclusion", "Data from the survey were analysed."],
        ]);
        let raw = [
            e(1, "Introduction", 2),
            e(1, "Literature Review", 4),
            e(1, "Conclusion", 5),
        ];
        let toc = build_checked(6, &raw, &mut d);
        assert_eq!(pages_of(&toc), [3, 5, 6]);
        assert_eq!(toc.corrected, 3);
        assert!(text(&toc).starts_with(
            "<!-- toc from outline; 6 pages; 3 destinations corrected against the page text -->"
        ));
        // end_page follows the corrected pages.
        assert_eq!(ranges(&toc), [(1, 3, 5), (1, 5, 6), (1, 6, 6)]);
    }

    #[test]
    fn correct_outline_is_untouched() {
        let mut d = doc(&[&["Introduction"], &["Methods ........ 3"], &["x"]]);
        let toc = build_checked(3, &[e(1, "Introduction", 1), e(1, "Methods", 2)], &mut d);
        assert_eq!(pages_of(&toc), [1, 2]);
        assert_eq!(toc.corrected, 0);
        assert!(text(&toc).starts_with("<!-- toc from outline; 3 pages -->"));
    }

    #[test]
    fn appendix_is_found_by_full_search() {
        // Two entries share the dominant offset; the appendix is nowhere near.
        let mut d = doc(&[
            &["cover"],
            &["Introduction"],
            &["Conclusion"],
            &["filler"],
            &["filler"],
            &["Appendix A: Tables and Figure"],
            &["filler"],
        ]);
        let raw = [
            e(1, "Introduction", 1),
            e(1, "Conclusion", 2),
            e(1, "A. Tables and Figure", 1),
        ];
        let toc = build_checked(7, &raw, &mut d);
        assert_eq!(pages_of(&toc), [2, 3, 6]);
        assert_eq!(toc.corrected, 3);
    }

    #[test]
    fn body_sentences_and_unknown_titles_keep_the_outline_page() {
        let mut d = doc(&[
            &["Summary"],
            &["x"],
            &["x"],
            &["Data were collected from many places in the field."],
        ]);
        let raw = [e(1, "Data", 1), e(1, "Not in the text", 2), e(1, "A", 1)];
        let toc = build_checked(4, &raw, &mut d);
        assert_eq!(pages_of(&toc), [1, 2, 1]);
        assert_eq!(toc.corrected, 0);
    }

    #[test]
    fn ambiguous_full_search_keeps_the_page() {
        let mut d = doc(&[
            &["x"],
            &["x"],
            &["x"],
            &["x"],
            &["x"],
            &["x"],
            &["Glossary"],
            &["Glossary"],
        ]);
        let toc = build_checked(8, &[e(1, "Glossary", 1)], &mut d);
        assert_eq!(pages_of(&toc), [1]);
        assert_eq!(toc.corrected, 0);
    }

    #[test]
    fn titles_and_numbers_compare_loosely() {
        let t = keys("4.2 Data and Methods");
        assert!(t.contains(&words("data and methods")));
        assert_eq!(strip_number("IV. Results"), "Results");
        assert_eq!(strip_number("Appendix B: Tables"), "Tables");
        assert_eq!(strip_number("A Survey of Surveys"), "A Survey of Surveys");
        assert_eq!(words("Con\u{FB01}guration, v2"), ["configuration", "v2"]);
        // A wrapped heading is matched over two lines.
        let mut d = doc(&[
            &["x"],
            &["3. A long heading that", "wraps onto two lines"],
            &["y"],
        ]);
        let toc = build_checked(
            3,
            &[e(1, "A long heading that wraps onto two lines", 1)],
            &mut d,
        );
        assert_eq!(pages_of(&toc), [2]);
    }

    #[test]
    fn huge_documents_skip_the_full_search() {
        let mut d = |p: usize| {
            if p == 450 {
                vec!["Lost chapter".to_string()]
            } else {
                vec!["filler".to_string()]
            }
        };
        let toc = build_checked(500, &[e(1, "Lost chapter", 2)], &mut d);
        assert_eq!(pages_of(&toc), [2]);
    }

    #[test]
    fn json_reports_corrections_only_when_there_are_some() {
        let mut d = doc(&[&["x"], &["Intro"]]);
        let toc = build_checked(2, &[e(1, "Intro", 1)], &mut d);
        assert!(crate::json::to_line(SCHEMA, &toc).contains("\"corrected\":1,"));
        let plain = build(Source::Outline, 1, &[e(1, "Only", 1)]);
        assert!(!crate::json::to_line(SCHEMA, &plain).contains("corrected"));
    }
}
