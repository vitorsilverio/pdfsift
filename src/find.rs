//! `pdfsift find <file.pdf> <term>...` and the MCP tool `pdf_search`: where a term
//! appears, with exactly the context needed (achado 055).
//!
//! The search runs over the conversion's own JSON document ([`crate::json::Document`]),
//! so it sees the text `pdfsift file.pdf` prints (reading order, de-hyphenated, without
//! running headers and footers) and the page, headings and table structure the
//! conversion decided on. Nothing is extracted a second time.
//!
//! A hit is the smallest unit that answers "where is X": the sentence of a paragraph,
//! footnote or caption; the list item; for a table, its caption, header row and the matched
//! row. [`search`], [`fold`] and the cutting helpers are pure; [`find`] is the PDFium side.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use pdfium_render::prelude::PdfPageIndex;
use serde::Serialize;

use crate::engine::PdfError;
use crate::json::{self, Document, Node};
use crate::markdown::HeadingSource;
use crate::{convert, dump};

/// Version of the `find --json` format (decision 0010): its own counter, raised only on
/// an incompatible change.
pub const SCHEMA: u32 = 1;

/// A unit longer than this is cut around the match, in characters. Roughly 75 tokens:
/// enough for a sentence with its numbers, small enough that 10 hits stay cheaper than
/// one paragraph of the whole-document flow (achado 055).
pub const UNIT_CAP: usize = 300;

/// Hits shown by default (`--max`).
pub const DEFAULT_MAX: usize = 10;

/// A table with more columns than this prints only its row-label column and the matched
/// columns. Census A-4b has 19 columns; ordinary tables in the corpus have 3 to 6.
const WIDE_TABLE: usize = 6;

/// A caption in the hit header is cut here (Census captions carry a paragraph of notes
/// after the title).
const CAPTION_CAP: usize = 110;

/// A header cell of a wide table is cut to this, keeping its end (the most specific part).
const HEADER_CELL_CAP: usize = 60;

/// Longest section path shown, in characters; upper levels are dropped first.
const PATH_CAP: usize = 120;

/// Abbreviations whose full stop does not end a sentence. Lowercase, letters only.
const ABBREVIATIONS: &[&str] = &[
    "dr", "mr", "mrs", "ms", "prof", "st", "fig", "figs", "no", "nos", "vs", "etc", "al", "cf",
    "eq", "eqs", "sec", "pp", "p", "vol", "inc", "ltd", "approx", "ca", "e.g", "i.e", "ed", "eds",
    "sr", "sra", "dra", "art", "cap", "jan", "feb", "mar", "apr", "jun", "jul", "aug", "sep",
    "sept", "oct", "nov", "dec",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Paragraph,
    List,
    Table,
    Footnote,
    Caption,
    Heading,
    Code,
    Figure,
}

impl Kind {
    /// Tag shown after the header line for the kinds that are not obvious from the
    /// layout of the hit.
    fn tag(self) -> &'static str {
        match self {
            Kind::Footnote => " [footnote]",
            Kind::Caption => " [caption]",
            Kind::Heading => " [heading]",
            Kind::Code => " [code]",
            Kind::Figure => " [figure text]",
            Kind::Paragraph | Kind::List | Kind::Table => "",
        }
    }
}

/// One place where the query matched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub page: usize,
    /// Headings enclosing the hit, outermost first (a heading hit ends with itself).
    pub section: Vec<String>,
    pub kind: Kind,
    /// The page number printed on the hit's page, when it differs from `page` (the
    /// position in the file): a folio or a `/PageLabels` label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printed_page: Option<String>,
    /// The unit: sentence, list item, caption, or the matched table row joined by ` | `.
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    /// Table hits: the header row and the matched row, whole.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<Vec<String>>,
    /// Distinct query terms in the unit (and, for a table row, in its caption and
    /// header): ranking only.
    #[serde(skip)]
    pub matched: usize,
    /// Query terms found only in the section path, not in the unit: ranking only.
    #[serde(skip)]
    pub in_section: usize,
    /// Layout tables (kept as a code block): the column header lines and the matched line
    /// as laid out, so the hit shows which column each number is under.
    #[serde(skip)]
    pub layout: Option<(Vec<String>, String)>,
    /// Index of the table node, to print consecutive rows of one table together.
    #[serde(skip)]
    pub table: Option<usize>,
    /// Columns that matched (table rows), to shorten wide tables.
    #[serde(skip)]
    pub columns: Vec<usize>,
}

/// Result of a search over a document.
pub struct Report {
    pub source: String,
    /// The terms as given.
    pub terms: Vec<String>,
    /// Every hit, best first (not cut to `max`).
    pub hits: Vec<Hit>,
    /// Pages without a text layer inside the searched range: they cannot match.
    pub unsearched: Vec<usize>,
    pub pages_total: usize,
    /// Exit-4 condition (no text in the whole document), reported after the output.
    pub no_text: Option<PdfError>,
}

// ---------------------------------------------------------------- normalization

/// Text folded for matching: lowercase, accents removed, whitespace collapsed to one
/// space, soft hyphens dropped, typographic quotes and dashes made ASCII. `origin[b]` is
/// the char index in the original text of byte `b` of `text` (one entry past the end
/// holds the original length), so a match can be cut out of the original.
struct Folded {
    text: String,
    origin: Vec<usize>,
}

/// Letters without accent for the Latin accented letters of Latin-1 and Latin Extended-A
/// (Portuguese, Spanish, French, German, Polish, Czech...), lowercase input.
fn base_letters(c: char) -> Option<&'static str> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => "a",
        'æ' => "ae",
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
        'ď' | 'đ' => "d",
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
        'ĥ' | 'ħ' => "h",
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
        'ĵ' => "j",
        'ķ' => "k",
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => "l",
        'ñ' | 'ń' | 'ņ' | 'ň' => "n",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
        'œ' => "oe",
        'ŕ' | 'ŗ' | 'ř' => "r",
        'ś' | 'ŝ' | 'ş' | 'š' => "s",
        'ß' => "ss",
        'ţ' | 'ť' | 'ŧ' => "t",
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
        'ŵ' => "w",
        'ý' | 'ÿ' | 'ŷ' => "y",
        'ź' | 'ż' | 'ž' => "z",
        _ => return None,
    })
}

fn fold(s: &str) -> Folded {
    let mut text = String::with_capacity(s.len());
    let mut origin = Vec::with_capacity(s.len() + 1);
    let mut count = 0;
    let push = |text: &mut String, origin: &mut Vec<usize>, piece: &str, at: usize| {
        text.push_str(piece);
        origin.extend(std::iter::repeat_n(at, piece.len()));
    };
    for (i, ch) in s.chars().enumerate() {
        count = i + 1;
        if ch.is_whitespace() {
            if !text.is_empty() && !text.ends_with(' ') {
                push(&mut text, &mut origin, " ", i);
            }
            continue;
        }
        match ch {
            // Combining marks (decomposed accents), soft hyphen, zero-width characters.
            '\u{0300}'..='\u{036F}' | '\u{00AD}' | '\u{200B}'..='\u{200D}' | '\u{FEFF}' => {}
            '\u{2018}' | '\u{2019}' | '\u{201B}' | '\u{02BC}' => {
                push(&mut text, &mut origin, "'", i)
            }
            '\u{201C}' | '\u{201D}' => push(&mut text, &mut origin, "\"", i),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => push(&mut text, &mut origin, "-", i),
            _ => {
                for lower in ch.to_lowercase() {
                    match base_letters(lower) {
                        Some(b) => push(&mut text, &mut origin, b, i),
                        None => {
                            let mut buf = [0; 4];
                            push(&mut text, &mut origin, lower.encode_utf8(&mut buf), i);
                        }
                    }
                }
            }
        }
    }
    origin.push(count);
    Folded { text, origin }
}

/// The query terms folded; empty ones dropped, duplicates removed (order kept).
fn fold_terms(terms: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in terms {
        let f = fold(t).text.trim().to_string();
        if !f.is_empty() && !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

/// One occurrence of a term: original char range and the term's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Found {
    term: usize,
    start: usize,
    end: usize,
}

/// Every occurrence of every term in `text`, by start position. Literal substring of the
/// folded text.
fn occurrences(text: &str, terms: &[String]) -> Vec<Found> {
    let f = fold(text);
    let mut out = Vec::new();
    for (ti, term) in terms.iter().enumerate() {
        let mut from = 0;
        while let Some(at) = f.text[from..].find(term.as_str()) {
            let b = from + at;
            let e = b + term.len();
            out.push(Found {
                term: ti,
                start: f.origin[b],
                end: f.origin[e - 1] + 1,
            });
            // Advance by one char, so overlapping occurrences ("aa" in "aaa") are found.
            from = b + f.text[b..].chars().next().map_or(1, char::len_utf8);
        }
    }
    out.sort_by_key(|o| (o.start, o.term));
    out
}

fn distinct_terms(found: &[Found]) -> usize {
    found.iter().map(|f| f.term).collect::<BTreeSet<_>>().len()
}

// ---------------------------------------------------------------- cutting

/// Sentence ranges `[start, end)` over `chars` (original chars, whitespace collapsed
/// already). A sentence ends at `.`, `!`, `?` or `…` followed by whitespace and then an
/// uppercase letter, a digit, an opening quote or bracket; not after a known
/// abbreviation, a single letter (initials), or the list number that opens the text
/// ("6. Offtake"). Conservative: a wrong cut only makes a hit shorter, never loses it.
fn sentences(chars: &[char]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = 0;
    let n = chars.len();
    let mut i = 0;
    while i < n {
        if matches!(chars[i], '.' | '!' | '?' | '…')
            && chars.get(i + 1).is_some_and(|c| c.is_whitespace())
        {
            let mut j = i + 1;
            while chars.get(j).is_some_and(|c| c.is_whitespace()) {
                j += 1;
            }
            let next_starts = chars
                .get(j)
                .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit() || "\"'“‘([".contains(*c));
            if next_starts && !is_abbreviation(&chars[start..i], chars[i]) {
                out.push((start, i + 1));
                start = j;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    if start < n {
        out.push((start, n));
    }
    out
}

/// Whether the text before a full stop is no sentence end: the word is a known
/// abbreviation or one letter, or it is the digits that open the text (a list number).
fn is_abbreviation(before: &[char], stop: char) -> bool {
    if stop != '.' {
        return false;
    }
    let word: String = before
        .iter()
        .rev()
        .take_while(|c| !c.is_whitespace())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let at_start = before.iter().filter(|c| !c.is_whitespace()).count() == word.chars().count();
    if at_start && !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let letters = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    letters.chars().count() == 1 && letters.chars().all(char::is_alphabetic)
        || ABBREVIATIONS.contains(&letters.as_str())
}

/// `chars[from..to]` cut to at most `cap` characters around `[m_start, m_end)`, at word
/// boundaries, with `…` where text is missing. The match is always inside.
fn excerpt(
    chars: &[char],
    from: usize,
    to: usize,
    m_start: usize,
    m_end: usize,
    cap: usize,
) -> String {
    let to = to.min(chars.len());
    let (mut s, mut e) = (from.min(to), to);
    if e - s > cap {
        let mlen = (m_end - m_start).min(cap);
        let before = (cap - mlen) / 2;
        s = m_start.saturating_sub(before).max(s);
        e = (s + cap).min(e);
        s = e.saturating_sub(cap).max(from);
        // Snap to word boundaries, never past the match.
        while s > from && s < m_start && !chars[s - 1].is_whitespace() {
            s += 1;
        }
        while e < to && e > m_end && !chars[e].is_whitespace() {
            e -= 1;
        }
    }
    let body: String = chars[s..e].iter().collect();
    let mut out = String::new();
    if s > from {
        out.push('…');
    }
    out.push_str(body.trim());
    if e < to {
        out.push('…');
    }
    out
}

fn collapse(s: &str) -> Vec<char> {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect()
}

/// The units of a prose text that contain a match: `(excerpt, distinct terms)`, one per
/// sentence. With `whole`, the text is one unit (list items, headings).
fn prose_units(text: &str, terms: &[String], whole: bool) -> Vec<(String, usize)> {
    let chars = collapse(text);
    let flat: String = chars.iter().collect();
    let found = occurrences(&flat, terms);
    if found.is_empty() {
        return Vec::new();
    }
    let spans = if whole {
        vec![(0, chars.len())]
    } else {
        sentences(&chars)
    };
    let mut out = Vec::new();
    for (s, e) in spans {
        let inside: Vec<Found> = found
            .iter()
            .copied()
            .filter(|f| f.start >= s && f.start < e)
            .collect();
        let Some(first) = inside.first() else {
            continue;
        };
        out.push((
            excerpt(&chars, s, e, first.start, first.end.min(e), UNIT_CAP),
            distinct_terms(&inside),
        ));
    }
    out
}

// ---------------------------------------------------------------- search

struct Context {
    /// `(level, title)` of the open headings.
    stack: Vec<(u8, String)>,
}

impl Context {
    fn enter(&mut self, level: u8, title: &str) {
        while self.stack.last().is_some_and(|(l, _)| *l >= level) {
            self.stack.pop();
        }
        self.stack.push((level, collapse(title).iter().collect()));
    }

    fn path(&self) -> Vec<String> {
        self.stack.iter().map(|(_, t)| t.clone()).collect()
    }
}

/// The previous table of the document, to recognise a continuation.
struct PrevTable {
    page: usize,
    caption: Option<String>,
    header: Vec<String>,
}

/// Whether a table (`caption`, `header` as the conversion gave them) goes on from `prev`:
/// the next page, no caption of its own, the same number of columns, and a "header" that
/// has digits in a column where the real header has none (it is a data row: a header
/// row is words, a data row has numbers). Conservative: a table with a header of its
/// own, or one that follows other text, is a new table.
fn continues(prev: &PrevTable, page: usize, caption: Option<&str>, header: &[String]) -> bool {
    let digit = |s: &String| s.chars().any(|c| c.is_ascii_digit());
    page == prev.page + 1
        && caption.is_none()
        && header.len() == prev.header.len()
        && header.len() > 1
        && header
            .iter()
            .zip(&prev.header)
            .any(|(h, p)| digit(h) && !digit(p))
}

/// The text that introduces a table without a caption: the paragraph or last list
/// item right before it, on its page, ending with a colon (1040-ES p. 2: "A married
/// individual … and are:" over one of two look-alike lists). It stands for the caption
/// in the hit, so two such tables can be told apart.
fn lead_in(node: &Node, page: usize) -> Option<String> {
    let text = match node {
        Node::Paragraph { page: p, text } if *p == page => text,
        Node::List { page: p, items, .. } if *p == page => &items.last()?.text,
        _ => return None,
    };
    text.trim_end()
        .ends_with(':')
        .then(|| text.trim().to_string())
}

/// Searches the nodes of a conversion. `pages` restricts the hits (not the heading
/// context: headings of earlier pages still name the section). Hits come back best
/// first: more distinct terms first; within equal counts headings, then captions, then
/// the rest, each in document order. Also returns
/// the pages in range that have no text layer.
pub fn search(
    doc: &Document,
    terms: &[String],
    pages: Option<&BTreeSet<usize>>,
) -> (Vec<Hit>, Vec<usize>) {
    let terms = fold_terms(terms);
    let mut hits: Vec<Hit> = Vec::new();
    let mut unsearched: BTreeSet<usize> = BTreeSet::new();
    let mut ctx = Context { stack: Vec::new() };
    let mut last_table: Option<PrevTable> = None;
    let mut last_layout_head: Option<(usize, Vec<String>)> = None;
    let in_range = |p: usize| pages.is_none_or(|s| s.contains(&p));
    if terms.is_empty() {
        return (hits, Vec::new());
    }
    for (index, node) in doc.items.iter().enumerate() {
        // A macro, not a closure: `hits` is also pushed to directly below.
        macro_rules! push {
            ($page:expr, $kind:expr, $text:expr, $matched:expr, $ctx:expr) => {
                if in_range($page) {
                    hits.push(Hit {
                        page: $page,
                        section: $ctx.path(),
                        kind: $kind,
                        printed_page: None,
                        text: $text,
                        caption: None,
                        header: None,
                        row: None,
                        matched: $matched,
                        in_section: 0,
                        layout: None,
                        table: None,
                        columns: Vec::new(),
                    });
                }
            };
        }
        match node {
            Node::Heading { page, level, text } => {
                ctx.enter(*level, text);
                let found = occurrences(text, &terms);
                if !found.is_empty() {
                    push!(
                        *page,
                        Kind::Heading,
                        collapse(text).iter().collect(),
                        distinct_terms(&found),
                        ctx
                    );
                }
            }
            Node::Paragraph { page, text } => {
                for (t, n) in prose_units(text, &terms, false) {
                    push!(*page, Kind::Paragraph, t, n, ctx);
                }
            }
            Node::Quote {
                page, paragraphs, ..
            } => {
                for p in paragraphs {
                    for (t, n) in prose_units(&p.text, &terms, false) {
                        push!(*page, Kind::Paragraph, t, n, ctx);
                    }
                }
            }
            Node::List { page, items, .. } => {
                for item in items {
                    // The source's own "6." may already be in the text (as in the
                    // Nigeria electricity policy's barrier list).
                    let text = match item.number {
                        Some(n) if !item.text.starts_with(&format!("{n}.")) => {
                            format!("{n}. {}", item.text)
                        }
                        _ => item.text.clone(),
                    };
                    for (t, n) in prose_units(&text, &terms, true) {
                        push!(*page, Kind::List, t, n, ctx);
                    }
                }
            }
            Node::Code { page, text } => {
                for line in text.lines() {
                    for (t, n) in prose_units(line, &terms, true) {
                        push!(*page, Kind::Code, t, n, ctx);
                    }
                }
            }
            Node::Footnote { page, text, .. } => {
                for (t, n) in prose_units(text, &terms, false) {
                    push!(*page, Kind::Footnote, t, n, ctx);
                }
            }
            Node::FigureText { page, texts } => {
                for text in texts {
                    for (t, n) in prose_units(text, &terms, true) {
                        push!(*page, Kind::Figure, t, n, ctx);
                    }
                }
            }
            Node::Image {
                page, alt, kind, ..
            } if *kind != json::ImageKind::Scan => {
                for (t, n) in prose_units(alt, &terms, true) {
                    push!(*page, Kind::Caption, t, n, ctx);
                }
            }
            Node::Image { .. } | Node::OcrPage { .. } | Node::BlankPage { .. } => {}
            Node::ScannedPage { page } | Node::NoTextLayer { page } => {
                if in_range(*page) {
                    unsearched.insert(*page);
                }
            }
            Node::Table {
                page,
                continued,
                caption,
                notes,
                header,
                rows,
                ..
            } => {
                // A table that goes on from the previous page without a repeated header
                // comes out of the conversion with its first data row as "header": take
                // the earlier table's caption and header, and search that row too.
                // A piece marked `continued` whose header repeats the earlier one: same
                // caption and header, rows as they are.
                let repeated =
                    *continued && last_table.as_ref().is_some_and(|p| p.header == *header);
                let (caption, header, rows) = if repeated && let Some(p) = &last_table {
                    (p.caption.clone(), p.header.clone(), rows.clone())
                } else if last_table
                    .as_ref()
                    .is_some_and(|p| *continued || continues(p, *page, caption.as_deref(), header))
                    && let Some(p) = &last_table
                {
                    let rows: Vec<Vec<String>> = std::iter::once(header.clone())
                        .chain(rows.iter().cloned())
                        .collect();
                    (p.caption.clone(), p.header.clone(), rows)
                } else {
                    let lead = index
                        .checked_sub(1)
                        .and_then(|i| lead_in(&doc.items[i], *page));
                    (caption.clone().or(lead), header.clone(), rows.clone())
                };
                last_table = Some(PrevTable {
                    page: *page,
                    caption: caption.clone(),
                    header: header.clone(),
                });
                if !in_range(*page) {
                    continue;
                }
                let cap_found = caption
                    .as_deref()
                    .map(|c| occurrences(c, &terms))
                    .unwrap_or_default();
                let head_found: Vec<Found> =
                    header.iter().flat_map(|h| occurrences(h, &terms)).collect();
                // Columns whose header names a term (`Gini` over the Gini column).
                let head_cols: Vec<usize> = header
                    .iter()
                    .enumerate()
                    .filter(|(_, h)| !occurrences(h, &terms).is_empty())
                    .map(|(i, _)| i)
                    .collect();
                let mut any_row = false;
                // A group label inside the table (`| Data Sample Pulse from MIRP | |`, a
                // row whose other cells are empty or repeat the first) heads the rows
                // below it: it goes into their section path, so it is shown and ranks.
                let mut group: Option<String> = None;
                for row in &rows {
                    let first = row.first().map(|c| c.trim()).unwrap_or("");
                    let is_label = row.len() > 1
                        && !first.is_empty()
                        && row[1..]
                            .iter()
                            .all(|c| c.trim().is_empty() || c.trim() == first);
                    if is_label {
                        group = Some(first.to_string());
                    }
                    let cells: Vec<Vec<Found>> =
                        row.iter().map(|c| occurrences(c, &terms)).collect();
                    if cells.iter().all(Vec::is_empty) {
                        continue;
                    }
                    any_row = true;
                    let row_found: Vec<Found> = cells.concat();
                    let all = [row_found.clone(), cap_found.clone(), head_found.clone()].concat();
                    let mut columns: Vec<usize> = cells
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !c.is_empty())
                        .map(|(i, _)| i)
                        .chain(head_cols.iter().copied())
                        .collect();
                    columns.sort_unstable();
                    columns.dedup();
                    let mut section = ctx.path();
                    if let Some(g) = group.as_ref().filter(|_| !is_label) {
                        section.push(g.clone());
                    }
                    hits.push(Hit {
                        page: *page,
                        section,
                        kind: Kind::Table,
                        printed_page: None,
                        text: row
                            .iter()
                            .map(|c| collapse(c).iter().collect::<String>())
                            .collect::<Vec<_>>()
                            .join(" | "),
                        caption: caption.clone(),
                        header: Some(header.clone()),
                        row: Some(row.clone()),
                        matched: distinct_terms(&all).max(distinct_terms(&row_found)),
                        in_section: 0,
                        layout: None,
                        table: Some(index),
                        columns,
                    });
                }
                if any_row {
                    continue;
                }
                // No row matched: the table as a whole is the hit, once.
                if !head_found.is_empty() {
                    hits.push(Hit {
                        page: *page,
                        section: ctx.path(),
                        kind: Kind::Table,
                        printed_page: None,
                        text: header.join(" | "),
                        caption: caption.clone(),
                        header: Some(header.clone()),
                        row: None,
                        matched: distinct_terms(&[head_found, cap_found].concat()),
                        in_section: 0,
                        layout: None,
                        table: Some(index),
                        columns: Vec::new(),
                    });
                } else if let Some(c) = caption.as_deref().filter(|_| !cap_found.is_empty()) {
                    for (t, n) in prose_units(c, &terms, false).into_iter().take(1) {
                        push!(*page, Kind::Caption, t, n, ctx);
                    }
                } else if let Some(n) = notes.as_deref() {
                    for (t, k) in prose_units(n, &terms, false) {
                        hits.push(Hit {
                            page: *page,
                            section: ctx.path(),
                            kind: Kind::Table,
                            printed_page: None,
                            text: t,
                            caption: caption.clone(),
                            header: None,
                            row: None,
                            matched: k,
                            in_section: 0,
                            layout: None,
                            table: None,
                            columns: Vec::new(),
                        });
                    }
                }
            }
            Node::TableLayout {
                page,
                caption,
                text,
                ..
            } => {
                if !in_range(*page) {
                    continue;
                }
                let cap_found = caption
                    .as_deref()
                    .map(|c| occurrences(c, &terms))
                    .unwrap_or_default();
                let own: Vec<&str> = text.lines().collect();
                let own_head = layout_header(&own);
                // A header-only block (no data row) is the column header of the next layout
                // table on its page: the conversion can split them (GPO Economic
                // Indicators p. 14, a 13-line header above the rows).
                if own_head == 0 && !own.iter().any(|l| is_data_row(l)) {
                    last_layout_head =
                        Some((*page, own.iter().map(|l| (*l).to_string()).collect()));
                }
                let inherited: Vec<String> = match &last_layout_head {
                    Some((p, h))
                        if *p == *page
                            && own_head == 0
                            && own.first().is_some_and(|l| is_data_row(l)) =>
                    {
                        h.clone()
                    }
                    _ => Vec::new(),
                };
                let mut lines: Vec<&str> = inherited.iter().map(String::as_str).collect();
                lines.extend(own.iter().copied());
                let head = if inherited.is_empty() {
                    own_head
                } else {
                    inherited.len()
                };
                let head_terms = header_terms(&lines[..head], &terms);
                let mut any = false;
                for (li, line) in lines.iter().enumerate().skip(inherited.len()) {
                    let found = occurrences(line, &terms);
                    if found.is_empty() {
                        continue;
                    }
                    any = true;
                    let chars = collapse(line);
                    let first = found[0];
                    let mut ts: BTreeSet<usize> = found.iter().map(|f| f.term).collect();
                    ts.extend(cap_found.iter().map(|f| f.term));
                    if li >= head {
                        ts.extend(head_terms.iter().copied());
                    }
                    hits.push(Hit {
                        page: *page,
                        section: ctx.path(),
                        kind: Kind::Table,
                        printed_page: None,
                        text: excerpt(
                            &chars,
                            0,
                            chars.len(),
                            first.start,
                            first.end.min(chars.len()),
                            UNIT_CAP,
                        ),
                        caption: caption.clone(),
                        header: None,
                        row: None,
                        matched: ts.len(),
                        in_section: 0,
                        layout: (li >= head && !head_terms.is_empty()).then(|| {
                            (
                                lines[..head]
                                    .iter()
                                    .map(|l| l.trim_end().to_string())
                                    .collect(),
                                line.trim_end().to_string(),
                            )
                        }),
                        table: None,
                        columns: Vec::new(),
                    });
                }
                if !any
                    && !cap_found.is_empty()
                    && let Some(c) = caption.as_deref()
                {
                    for (t, n) in prose_units(c, &terms, false).into_iter().take(1) {
                        push!(*page, Kind::Caption, t, n, ctx);
                        // A small table found by its caption comes with it: the caption
                        // alone never holds the value asked for (FEDS Table 8, round 4:
                        // the agent had to read the page).
                        if text.chars().count() <= SMALL_LAYOUT_TABLE
                            && let Some(h) = hits.last_mut()
                            && h.page == *page
                        {
                            h.layout = Some((
                                own.iter().map(|l| l.trim_end().to_string()).collect(),
                                String::new(),
                            ));
                        }
                    }
                }
            }
        }
    }
    // Stable: equal counts put headings, then captions, first (a "where does section X
    // begin" query, achado 055: `manut-heading-33` had its heading 11th of 18), then keep
    // document order.
    let shape = |k: Kind| match k {
        Kind::Heading => 0,
        Kind::Caption => 1,
        _ => 2,
    };
    // A term found only in the enclosing section path counts too, after the unit's own
    // (`find econi.pdf "New Construction" 2023`: the 2023 row of that section's table
    // outranks every other 2023 row; round 3 of the agent experiment).
    for h in &mut hits {
        if h.kind == Kind::Heading {
            continue;
        }
        let mut unit = vec![h.text.clone()];
        unit.extend(h.caption.clone());
        unit.extend(h.header.iter().flatten().cloned());
        let own: BTreeSet<usize> = occurrences(
            &unit.join(
                "
",
            ),
            &terms,
        )
        .iter()
        .map(|f| f.term)
        .collect();
        let extra = occurrences(
            &h.section.join(
                "
",
            ),
            &terms,
        )
        .iter()
        .map(|f| f.term)
        .filter(|t| !own.contains(t))
        .collect::<BTreeSet<_>>()
        .len();
        h.in_section = extra;
    }
    hits.sort_by_key(|h| {
        (
            std::cmp::Reverse(h.matched + h.in_section),
            std::cmp::Reverse(h.matched),
            shape(h.kind),
        )
    });
    (hits, unsearched.into_iter().collect())
}

// ---------------------------------------------------------------- output

/// Cuts `s` to `cap` characters with `…` at the end (`keep_end`: at the start, keeping
/// the end).
fn clip(s: &str, cap: usize, keep_end: bool) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= cap {
        return s.to_string();
    }
    if keep_end {
        format!(
            "…{}",
            chars[chars.len() - cap..]
                .iter()
                .collect::<String>()
                .trim_start()
        )
    } else {
        let cut: String = chars[..cap].iter().collect();
        // Back to the last word, unless that loses most of it.
        let cut = cut
            .rfind(' ')
            .filter(|&i| i > cap / 2)
            .map_or(cut.as_str(), |i| &cut[..i]);
        format!("{}…", cut.trim_end())
    }
}

/// A table cell as shown: escaped for GFM, dot leaders (`1996 . . . .`) removed.
fn cell(s: &str) -> String {
    let mut t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    while t.ends_with(" .") || t.ends_with(". .") {
        t.truncate(t.len() - 1);
        t = t.trim_end().to_string();
    }
    t.replace('|', "\\|")
}

/// The columns of a table hit to print: all of them, or in a wide table with a match
/// outside the row label (a cell, or a header naming a term), the label plus the
/// matched columns: `Gini 1996` on Census A-4b gives the year and the Gini column, not
/// 19 columns to count.
fn shown_columns(ncols: usize, matched: &[usize]) -> Vec<usize> {
    if ncols <= WIDE_TABLE || matched.iter().all(|&c| c == 0) {
        return (0..ncols).collect();
    }
    let mut cols = vec![0];
    cols.extend(matched.iter().copied().filter(|&c| c != 0 && c < ncols));
    cols
}

/// Shortens the cells of a wide table's header (merged group headers are joined with
/// `" / "` and repeat their upper levels: Census A-4b, "Measures of income dispersion /
/// Summary measures / Gini index ..."). Each cell keeps the shortest tail of its
/// segments that is unique among the cells and at least [`MIN_LABEL`] characters, so
/// "Lowest quintile" (twice in the table) keeps its group, "Theil" keeps "Summary
/// measures", and "Gini index of income inequality" stands alone. The first cell (the
/// row label) is kept whole.
fn short_header(header: &[String]) -> Vec<String> {
    let split: Vec<Vec<&str>> = header.iter().map(|h| h.split(" / ").collect()).collect();
    let tail = |h: &Vec<&str>, n: usize| h[h.len().saturating_sub(n)..].join(" / ");
    split
        .iter()
        .enumerate()
        .map(|(i, h)| {
            if i == 0 {
                return h.join(" / ");
            }
            let mut n = 1;
            loop {
                let t = tail(h, n);
                let unique = split
                    .iter()
                    .enumerate()
                    .all(|(j, o)| j == i || tail(o, n) != t);
                if (unique && t.chars().count() >= MIN_LABEL) || n >= h.len() {
                    return t;
                }
                n += 1;
            }
        })
        .collect()
}

/// A shortened header cell is at least this long when it has segments to spare.
const MIN_LABEL: usize = 12;

/// Lines of a layout table's column header: those before the first line holding three
/// numbers or more (a data row), at most [`LAYOUT_HEAD_MAX`]. None when no data row
/// follows within that many lines.
fn layout_header(lines: &[&str]) -> usize {
    lines
        .iter()
        .take(LAYOUT_HEAD_MAX + 1)
        .position(|l| is_data_row(l))
        .unwrap_or(0)
}

/// A layout-table line holding three numbers or more.
fn is_data_row(line: &str) -> bool {
    let numeric = |w: &str| {
        let t = w.trim_matches(|c: char| !c.is_ascii_digit() && c != '.');
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.')
    };
    line.split_whitespace().filter(|w| numeric(w)).count() >= 3
}

/// A layout table this short (characters) is shown whole under a caption hit.
const SMALL_LAYOUT_TABLE: usize = 1200;

/// Longest column header of a layout table shown with its rows, in lines.
const LAYOUT_HEAD_MAX: usize = 16;

/// Terms whose every word is in the header lines: a header cell is broken over several
/// lines (`Black` / `or` / `African` / `American`), so the phrase never appears whole.
fn header_terms(head: &[&str], terms: &[String]) -> BTreeSet<usize> {
    let words: BTreeSet<String> = head
        .iter()
        .flat_map(|l| {
            fold(l)
                .text
                .split(|c: char| !c.is_alphanumeric())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .filter(|w| !w.is_empty())
        .collect();
    terms
        .iter()
        .enumerate()
        .filter(|(_, t)| {
            let mut ws = t
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .peekable();
            ws.peek().is_some() && ws.all(|w| words.contains(w))
        })
        .map(|(i, _)| i)
        .collect()
}

fn section_line(section: &[String]) -> String {
    let mut parts: Vec<String> = section.iter().map(|s| clip(s, 80, false)).collect();
    let mut dropped = false;
    while parts.join(" > ").chars().count() > PATH_CAP && parts.len() > 1 {
        parts.remove(0);
        dropped = true;
    }
    let joined = parts.join(" > ");
    if dropped {
        format!("… > {joined}")
    } else {
        joined
    }
}

/// The caption without the parenthesised note some captions carry after the title
/// (Census: "Table A-4b. Selected ...: 1967 to 2022 (Income in 2022 dollars, ...").
fn caption_title(c: &str) -> String {
    let flat: String = collapse(c).iter().collect();
    match flat.find(" (") {
        Some(i) if i >= CAPTION_MIN => flat[..i].trim_end_matches(['—', '-', ' ']).to_string(),
        _ => flat,
    }
}

/// The leading section levels every shown hit shares, when there are two hits or more:
/// a report's title and cover headings would otherwise open every hit line (GPO
/// Economic Indicators: `Economic Indicators > JANUARY 2025 > Council of Economic
/// Advisers > …`). Each hit keeps at least its innermost level.
fn shared_levels(shown: &[Hit]) -> usize {
    let Some((first, rest)) = shown.split_first() else {
        return 0;
    };
    if rest.is_empty() {
        return 0;
    }
    let mut n = shown
        .iter()
        .map(|h| h.section.len())
        .min()
        .unwrap_or(0)
        .saturating_sub(1);
    for h in rest {
        n = n.min(
            first
                .section
                .iter()
                .zip(&h.section)
                .take_while(|(a, b)| a == b)
                .count(),
        );
    }
    n
}

/// A caption is cut at ` (` only when what stays is at least this long, so "Table 1 (continued)" survives.
const CAPTION_MIN: usize = 25;

/// The hit's header line text: the table caption (tables), else the section path
/// without its first `skip` levels (printed once above the hits, [`shared_levels`]).
fn title(h: &Hit, skip: usize) -> String {
    let t = match (&h.caption, h.kind) {
        (Some(c), Kind::Table) => clip(&caption_title(c), CAPTION_CAP, false),
        _ => section_line(&h.section[skip.min(h.section.len())..]),
    };
    if t.is_empty() {
        "(no heading)".to_string()
    } else {
        t
    }
}

fn table_rows(out: &mut String, header: &[String], rows: &[&Hit]) {
    // Columns: the union over the rows shown together.
    let ncols = header.len().max(
        rows.iter()
            .map(|r| r.row.as_ref().map_or(0, Vec::len))
            .max()
            .unwrap_or(0),
    );
    let mut matched: Vec<usize> = rows
        .iter()
        .flat_map(|r| r.columns.iter().copied())
        .collect();
    matched.sort_unstable();
    matched.dedup();
    let cols = shown_columns(ncols, &matched);
    let wide = ncols > WIDE_TABLE;
    let head = if wide {
        short_header(header)
    } else {
        header.to_vec()
    };
    let line = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
    out.push_str(&line(
        cols.iter()
            .map(|&c| {
                let h = head.get(c).map_or(String::new(), |h| cell(h));
                if wide {
                    clip(&h, HEADER_CELL_CAP, true)
                } else {
                    h
                }
            })
            .collect(),
    ));
    out.push_str(&line(cols.iter().map(|_| "---".to_string()).collect()));
    for r in rows {
        let row = r.row.as_deref().unwrap_or(&[]);
        out.push_str(&line(
            cols.iter()
                .map(|&c| row.get(c).map_or(String::new(), |v| cell(v)))
                .collect(),
        ));
    }
    if cols.len() < ncols {
        let _ = writeln!(out, "(columns shown: {} of {})", cols.len(), ncols);
    }
}

/// The text output: `shown` hits, then the footer. `file` is how the PDF is named in
/// the follow-up command; with `mcp` the follow-up names the tool instead.
pub fn text(report: &Report, max: usize, file: &str, mcp: bool) -> String {
    let mut out = String::new();
    let quoted: Vec<String> = report.terms.iter().map(|t| format!("\"{t}\"")).collect();
    if report.hits.is_empty() {
        let _ = writeln!(
            out,
            "no hits for {} in {} pages",
            quoted.join(", "),
            report.pages_total
        );
        if !report.unsearched.is_empty() {
            let _ = writeln!(out, "{}", unsearched_note(&report.unsearched));
        }
        // A phrase must appear as written (`channel 13` misses `Channel No. 13`): say
        // how to look for its words apart.
        let words: Vec<&str> = report
            .terms
            .iter()
            .flat_map(|t| t.split_whitespace())
            .collect();
        if report
            .terms
            .iter()
            .any(|t| t.split_whitespace().nth(1).is_some())
        {
            let _ = if mcp {
                let list: Vec<String> = words.iter().map(|w| format!("\"{w}\"")).collect();
                writeln!(
                    out,
                    "a phrase must appear as written; to find its words apart, pass them as separate terms: \"query\": [{}]",
                    list.join(", ")
                )
            } else {
                writeln!(
                    out,
                    "a phrase must appear as written; to find its words apart, pass them as separate terms: pdfsift find {file} {}",
                    words.join(" ")
                )
            };
        }
        out.push_str(if mcp {
            "check the spelling or try a shorter term; pdf_info shows whether pages have a text layer, pdf_toc lists the sections\n"
        } else {
            "check the spelling or try a shorter term; `pdfsift info` shows whether pages have a text layer, `pdfsift toc` lists the sections\n"
        });
        return out;
    }
    let shown = &report.hits[..report.hits.len().min(max)];
    let skip = shared_levels(shown);
    if skip > 0 {
        let _ = writeln!(
            out,
            "all under: {}",
            section_line(&shown[0].section[..skip])
        );
    }
    let mut i = 0;
    while i < shown.len() {
        let h = &shown[i];
        let printed = h
            .printed_page
            .as_ref()
            .map_or(String::new(), |n| format!(" (printed {n})"));
        let _ = writeln!(
            out,
            "p.{}{printed} · {}{}",
            h.page,
            title(h, skip),
            h.kind.tag()
        );
        if let (Some(t), Some(header)) = (h.table, &h.header) {
            // Consecutive rows of the same table share one header.
            let mut group = vec![h];
            while let Some(n) = shown
                .get(i + group.len())
                .filter(|n| n.table == Some(t) && n.page == h.page)
            {
                group.push(n);
            }
            let rows: Vec<&Hit> = group.iter().copied().filter(|g| g.row.is_some()).collect();
            if rows.is_empty() {
                // Header-only hit: the header row is the answer.
                let mut cells = String::new();
                let _ = write!(
                    cells,
                    "| {} |",
                    header
                        .iter()
                        .map(|c| cell(c))
                        .collect::<Vec<_>>()
                        .join(" | ")
                );
                let _ = writeln!(out, "{}", clip(&cells, UNIT_CAP * 2, false));
            } else {
                table_rows(&mut out, header, &rows);
            }
            i += group.len();
            continue;
        }
        if let Some((head, _)) = &h.layout {
            // Consecutive rows of the same layout table share one header, kept aligned.
            let mut group = vec![h];
            while let Some(n) = shown
                .get(i + group.len())
                .filter(|n| n.page == h.page && n.layout.as_ref().is_some_and(|(hd, _)| hd == head))
            {
                group.push(n);
            }
            if h.kind == Kind::Caption {
                let _ = writeln!(out, "> {}", h.text);
            }
            out.push_str(
                "```
",
            );
            for l in head {
                let _ = writeln!(out, "{l}");
            }
            for g in &group {
                if let Some((_, row)) = g.layout.as_ref().filter(|(_, r)| !r.is_empty()) {
                    let _ = writeln!(out, "{row}");
                }
            }
            out.push_str(
                "```
",
            );
            i += group.len();
            continue;
        }
        match h.kind {
            Kind::Heading => {}
            Kind::Table if h.caption.is_some() || !h.text.is_empty() => {
                let _ = writeln!(out, "> {}", h.text);
            }
            _ => {
                let _ = writeln!(out, "> {}", h.text);
            }
        }
        i += 1;
    }
    if !report.unsearched.is_empty() {
        let _ = writeln!(out, "{}", unsearched_note(&report.unsearched));
    }
    let total = report.hits.len();
    let plural = if total == 1 { "hit" } else { "hits" };
    let first = shown.first().map_or(1, |h| h.page);
    let more = if shown.len() < total {
        if mcp {
            ", raise \"max\" for more"
        } else {
            ", raise --max for more"
        }
    } else {
        ""
    };
    let read = if mcp {
        format!("pdf_to_markdown with \"pages\": \"{first}\"")
    } else {
        format!("pdfsift {file} --pages {first}")
    };
    let _ = writeln!(
        out,
        "{total} {plural} (showing {}{more}); if a hit is not enough, read its page: {read}",
        shown.len()
    );
    out
}

fn unsearched_note(pages: &[usize]) -> String {
    let list: Vec<String> = pages.iter().take(20).map(usize::to_string).collect();
    let more = if pages.len() > 20 { ", ..." } else { "" };
    format!(
        "note: page{} {}{more} {} no text layer (scanned) and could not be searched",
        if pages.len() == 1 { "" } else { "s" },
        list.join(", "),
        if pages.len() == 1 { "has" } else { "have" },
    )
}

#[derive(Serialize)]
struct JsonReport<'a> {
    source: &'a str,
    terms: &'a [String],
    total_hits: usize,
    shown: usize,
    hits: &'a [Hit],
    #[serde(skip_serializing_if = "<[usize]>::is_empty")]
    unsearched_pages: &'a [usize],
}

/// `find --json`: one line of JSON.
pub fn json_line(report: &Report, max: usize) -> String {
    let shown = &report.hits[..report.hits.len().min(max)];
    json::to_line(
        SCHEMA,
        &JsonReport {
            source: &report.source,
            terms: &report.terms,
            total_hits: report.hits.len(),
            shown: shown.len(),
            hits: shown,
            unsearched_pages: &report.unsearched,
        },
    )
}

// ---------------------------------------------------------------- PDFium side

pub struct Options {
    /// 0-based page indices; None = all.
    pub pages: Option<Vec<PdfPageIndex>>,
    pub password: Option<String>,
}

/// Converts `file` (all pages: the heading path of a page needs the headings before
/// it) and searches the result.
pub fn find(file: &Path, terms: &[String], opts: &Options) -> Result<Report> {
    let copts = convert::Options {
        pages: None,
        output: None,
        page_markers: true,
        quiet: true,
        heading_source: HeadingSource::Auto,
        // No image files: the search reads text only.
        images: None,
        image_stats: false,
        json: true,
        password: opts.password.clone(),
        line_breaks: convert::LineBreaks::Joined,
    };
    let converted = convert::convert(file, &copts)?;
    let Some(doc) = converted.document else {
        anyhow::bail!("internal error: the conversion returned no document");
    };
    convert::check_selection(file, doc.pages.total, opts.pages.as_deref())?;
    let selected: Option<BTreeSet<usize>> = opts.pages.as_ref().map(|p| {
        p.iter()
            .filter_map(|&i| usize::try_from(i).ok())
            .map(|i| i + 1)
            .collect()
    });
    let (mut hits, unsearched) = search(&doc, terms, selected.as_ref());
    for h in &mut hits {
        h.printed_page = converted
            .printed
            .get(h.page.wrapping_sub(1))
            .cloned()
            .flatten()
            .filter(|n| *n != h.page.to_string());
    }
    Ok(Report {
        source: doc.source.clone(),
        terms: terms.to_vec(),
        hits,
        unsearched,
        pages_total: selected.as_ref().map_or(doc.pages.total, BTreeSet::len),
        no_text: converted.no_text,
    })
}

/// `pdfsift find`.
pub fn run(file: &Path, terms: &[String], max: usize, as_json: bool, opts: &Options) -> Result<()> {
    if fold_terms(terms).is_empty() {
        return Err(PdfError::Usage(
            "find needs at least one non-empty term: pdfsift find <file.pdf> <term>...".into(),
        )
        .into());
    }
    let report = find(file, terms, opts)?;
    let out = if as_json {
        json_line(&report, max)
    } else {
        text(&report, max, &file.display().to_string(), false)
    };
    convert::write_stdout(out.as_bytes())?;
    match report.no_text {
        Some(e) => Err(e.into()),
        None => Ok(()),
    }
}

/// Parses `--pages` for the tool (shared syntax).
pub fn parse_pages(spec: Option<&str>) -> Result<Option<Vec<PdfPageIndex>>, String> {
    dump::parse_pages(spec).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Pages;

    fn t(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    fn doc(items: Vec<Node>) -> Document {
        Document {
            schema: 1,
            source: "x.pdf".into(),
            pages: Pages {
                selected: vec![1],
                total: 3,
            },
            images_dir: None,
            warnings: vec![],
            items,
        }
    }

    fn para(page: usize, text: &str) -> Node {
        Node::Paragraph {
            page,
            text: text.into(),
        }
    }

    #[test]
    fn folding_ignores_case_accents_and_whitespace() {
        assert_eq!(
            fold("Regulação\u{a0} do  MERCADO").text,
            "regulacao do mercado"
        );
        assert_eq!(fold("Gro\u{df}e Stra\u{df}e").text, "grosse strasse");
        // Decomposed accent: e + combining acute.
        assert_eq!(fold("cafe\u{301}").text, "cafe");
        assert_eq!(fold("it\u{2019}s \u{2014} ok").text, "it's - ok");
        assert_eq!(fold("co\u{ad}operate").text, "cooperate");
    }

    #[test]
    fn matches_map_back_to_the_original_text() {
        let f = occurrences("A regulação é ótima", &t(&["regulacao", "otima"]));
        assert_eq!(f.len(), 2);
        assert_eq!((f[0].start, f[0].end), (2, 11));
        let chars: Vec<char> = "A regulação é ótima".chars().collect();
        assert_eq!(
            chars[f[1].start..f[1].end].iter().collect::<String>(),
            "ótima"
        );
    }

    #[test]
    fn terms_are_literal_substrings() {
        assert_eq!(occurrences("a.b (c)", &t(&["a.b", "(c)"])).len(), 2);
        assert!(occurrences("ab", &t(&["a.b"])).is_empty());
    }

    #[test]
    fn sentences_split_after_a_full_stop_and_a_capital() {
        let c: Vec<char> = "The rate was 3.5 percent. It fell. See Fig. 2 for e.g. Dr. Smith."
            .chars()
            .collect();
        let s: Vec<String> = sentences(&c)
            .iter()
            .map(|&(a, b)| c[a..b].iter().collect())
            .collect();
        assert_eq!(
            s,
            [
                "The rate was 3.5 percent.",
                "It fell.",
                "See Fig. 2 for e.g. Dr. Smith."
            ]
        );
    }

    #[test]
    fn a_list_number_does_not_end_a_sentence() {
        let c: Vec<char> = "6. Offtake problems arise. Next one.".chars().collect();
        assert_eq!(sentences(&c).len(), 2);
        assert_eq!(
            c[sentences(&c)[0].0..sentences(&c)[0].1]
                .iter()
                .collect::<String>(),
            "6. Offtake problems arise."
        );
    }

    #[test]
    fn a_hit_is_the_sentence_not_the_paragraph() {
        let d = doc(vec![para(
            2,
            "First sentence here. The Gini index was 0.455 in 1996. Last one follows.",
        )]);
        let (hits, _) = search(&d, &t(&["gini"]), None);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "The Gini index was 0.455 in 1996.");
        assert_eq!(hits[0].page, 2);
    }

    #[test]
    fn a_long_sentence_is_cut_around_the_match() {
        let long = format!("{} NEEDLE {}.", "alpha ".repeat(80), "omega ".repeat(80));
        let d = doc(vec![para(1, &long)]);
        let (hits, _) = search(&d, &t(&["needle"]), None);
        let h = &hits[0].text;
        assert!(h.contains("NEEDLE"));
        assert!(h.chars().count() <= UNIT_CAP + 4, "{}", h.chars().count());
        assert!(h.starts_with('…') && h.ends_with('…'), "{h}");
    }

    #[test]
    fn heading_path_follows_levels() {
        let d = doc(vec![
            Node::Heading {
                page: 1,
                level: 1,
                text: "3 Results".into(),
            },
            Node::Heading {
                page: 1,
                level: 2,
                text: "3.1 Prose".into(),
            },
            Node::Heading {
                page: 2,
                level: 2,
                text: "3.2 Tables".into(),
            },
            para(2, "The target appears here."),
            Node::Heading {
                page: 3,
                level: 1,
                text: "4 Discussion".into(),
            },
            para(3, "The target again."),
        ]);
        let (hits, _) = search(&d, &t(&["target"]), None);
        assert_eq!(hits[0].section, ["3 Results", "3.2 Tables"]);
        assert_eq!(hits[1].section, ["4 Discussion"]);
    }

    #[test]
    fn more_terms_rank_first_then_document_order() {
        let d = doc(vec![
            para(1, "Only alpha."),
            para(1, "Alpha and beta."),
            para(2, "Beta alone."),
        ]);
        let (hits, _) = search(&d, &t(&["alpha", "beta"]), None);
        let texts: Vec<&str> = hits.iter().map(|h| h.text.as_str()).collect();
        assert_eq!(texts, ["Alpha and beta.", "Only alpha.", "Beta alone."]);
    }

    #[test]
    fn page_selection_keeps_the_section_context() {
        let d = doc(vec![
            Node::Heading {
                page: 1,
                level: 1,
                text: "Intro".into(),
            },
            para(1, "word"),
            para(2, "word"),
        ]);
        let only = BTreeSet::from([2]);
        let (hits, _) = search(&d, &t(&["word"]), Some(&only));
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].section, ["Intro"]);
    }

    fn table(page: usize, rows: &[&[&str]]) -> Node {
        Node::Table {
            continued: false,
            page,
            caption: Some("Table 1. Rates".into()),
            notes: None,
            header: t(&["Year", "Rate", "Index"]),
            rows: rows.iter().map(|r| t(r)).collect(),
            align: vec![],
        }
    }

    #[test]
    fn a_table_hit_is_the_row_with_caption_and_header() {
        let d = doc(vec![table(
            4,
            &[&["1995", "1", "0.4"], &["1996", "2", "0.455"]],
        )]);
        let (hits, _) = search(&d, &t(&["1996"]), None);
        assert_eq!(hits.len(), 1);
        let h = &hits[0];
        assert_eq!(h.kind, Kind::Table);
        assert_eq!(h.caption.as_deref(), Some("Table 1. Rates"));
        assert_eq!(h.header.as_ref().map(Vec::len), Some(3));
        assert_eq!(h.row, Some(t(&["1996", "2", "0.455"])));
        let r = Report {
            source: "x.pdf".into(),
            terms: t(&["1996"]),
            hits,
            unsearched: vec![],
            pages_total: 5,
            no_text: None,
        };
        let out = text(&r, 10, "x.pdf", false);
        assert_eq!(
            out,
            "p.4 · Table 1. Rates\n| Year | Rate | Index |\n| --- | --- | --- |\n| 1996 | 2 | 0.455 |\n1 hit (showing 1); if a hit is not enough, read its page: pdfsift x.pdf --pages 4\n"
        );
    }

    #[test]
    fn a_table_without_caption_takes_the_colon_sentence_before_it() {
        let bare = |page| {
            let Node::Table {
                continued,
                page: _,
                notes,
                header,
                rows,
                align,
                ..
            } = table(page, &[&["1996", "2", "0.455"]])
            else {
                unreachable!()
            };
            Node::Table {
                continued,
                page,
                caption: None,
                notes,
                header,
                rows,
                align,
            }
        };
        let d = doc(vec![para(2, "A married individual and are:"), bare(2)]);
        let (hits, _) = search(&d, &t(&["1996"]), None);
        assert_eq!(
            hits[0].caption.as_deref(),
            Some("A married individual and are:")
        );
        // Not across a page, nor from a sentence that does not end with a colon.
        for d in [
            doc(vec![para(1, "Rates by year:"), bare(2)]),
            doc(vec![para(2, "Rates by year."), bare(2)]),
        ] {
            assert_eq!(search(&d, &t(&["1996"]), None).0[0].caption, None);
        }
    }

    #[test]
    fn a_table_continued_without_header_takes_the_earlier_header() {
        let first = table(4, &[&["1995", "1", "0.4"]]);
        let second = Node::Table {
            continued: false,
            page: 5,
            caption: None,
            notes: None,
            header: t(&["1996", "2", "0.455"]),
            rows: vec![t(&["1997", "3", "0.5"])],
            align: vec![],
        };
        let d = doc(vec![first, second]);
        let (hits, _) = search(&d, &t(&["1996"]), None);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].header, Some(t(&["Year", "Rate", "Index"])));
        assert_eq!(hits[0].caption.as_deref(), Some("Table 1. Rates"));
        assert_eq!(hits[0].row, Some(t(&["1996", "2", "0.455"])));
        // A header of words is a table of its own.
        let own = Node::Table {
            continued: false,
            page: 5,
            caption: None,
            notes: None,
            header: t(&["Name", "Kind", "Note"]),
            rows: vec![t(&["a", "b", "1996"])],
            align: vec![],
        };
        let d = doc(vec![table(4, &[&["1995", "1", "0.4"]]), own]);
        let (hits, _) = search(&d, &t(&["1996"]), None);
        assert_eq!(hits[0].header, Some(t(&["Name", "Kind", "Note"])));
    }

    #[test]
    fn wide_tables_show_the_label_and_the_matched_columns() {
        assert_eq!(shown_columns(19, &[13]), [0, 13]);
        assert_eq!(shown_columns(19, &[0, 13]), [0, 13]);
        assert_eq!(shown_columns(19, &[0]).len(), 19);
        assert_eq!(shown_columns(4, &[2]), [0, 1, 2, 3]);
    }

    #[test]
    fn wide_headers_keep_the_shortest_unique_tail() {
        let h = t(&[
            "Year",
            "G / Mean / Lowest quintile",
            "G / Shares / Lowest quintile",
            "G / Summary / Gini index of income",
            "G / Summary / Theil",
        ]);
        assert_eq!(
            short_header(&h),
            [
                "Year",
                "Mean / Lowest quintile",
                "Shares / Lowest quintile",
                "Gini index of income",
                "Summary / Theil"
            ]
        );
    }

    #[test]
    fn dot_leaders_are_removed_from_cells() {
        assert_eq!(cell("1996 . . . ."), "1996");
        assert_eq!(cell("a|b"), "a\\|b");
    }

    #[test]
    fn scanned_pages_are_reported_not_searched() {
        let d = doc(vec![Node::ScannedPage { page: 2 }, para(1, "x")]);
        let (hits, un) = search(&d, &t(&["x"]), None);
        assert_eq!(hits.len(), 1);
        assert_eq!(un, [2]);
    }

    #[test]
    fn no_hits_says_so_and_suggests_next_steps() {
        let r = Report {
            source: "x.pdf".into(),
            terms: t(&["zzz"]),
            hits: vec![],
            unsearched: vec![],
            pages_total: 3,
            no_text: None,
        };
        let out = text(&r, 10, "x.pdf", false);
        assert!(out.starts_with("no hits for \"zzz\" in 3 pages"), "{out}");
        assert!(out.contains("pdfsift info") && out.contains("pdfsift toc"));
        assert!(!out.contains("phrase"), "{out}");
    }

    #[test]
    fn a_phrase_without_hits_suggests_its_words_apart() {
        let r = Report {
            source: "x.pdf".into(),
            terms: t(&["channel 13"]),
            hits: vec![],
            unsearched: vec![],
            pages_total: 3,
            no_text: None,
        };
        let out = text(&r, 10, "x.pdf", false);
        assert!(out.contains("pdfsift find x.pdf channel 13"), "{out}");
        let out = text(&r, 10, "x.pdf", true);
        assert!(out.contains(r#""query": ["channel", "13"]"#), "{out}");
    }

    #[test]
    fn empty_query_matches_nothing() {
        let d = doc(vec![para(1, "text")]);
        assert!(search(&d, &t(&["  "]), None).0.is_empty());
    }
}
