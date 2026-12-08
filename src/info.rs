//! `pdfsift info <file.pdf>`: a short diagnostic an agent reads before converting, so it
//! can decide what to read (which pages, whether the text is there at all) and how much
//! it will cost in tokens.
//!
//! [`info`] runs the same analysis as the conversion (layout, scan classification,
//! decorative image filter, figure detection, Markdown rendering) but writes, renders
//! and encodes nothing. The summary ([`Info`]) and its text form ([`Info::to_text`]) are
//! pure and unit-tested; `--json` prints the same struct with serde.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use anyhow::Result;
use pdfium_render::prelude::*;
use serde::Serialize;

use crate::convert;
use crate::markdown::{self, HeadingSource, ScanNote};
use crate::{engine, layout, tags};

/// Rough tokens per character of Markdown: the common "4 characters per token" rule of
/// thumb for English text with GPT/Claude-style tokenizers. An estimate, said as such.
const CHARS_PER_TOKEN: usize = 4;

/// From this many estimated tokens, reading the whole document at once is costly for an
/// agent: suggest a `--pages` range instead.
const LARGE_TOKENS: usize = 20_000;

/// Token budget of the suggested first `--pages` range.
const FIRST_READ_TOKENS: usize = 10_000;

/// Tolerance when naming a paper size, in points: producers round A4 to 595 × 842 or
/// write 595.28 × 841.89; 2 pt absorbs both and stays far from the next size.
const PAPER_TOLERANCE: f32 = 2.0;

/// Version of the `info --json` format (decision 0010; `docs/schema/pdfsift.schema.json#/$defs/info`),
/// written as its first key `schema`. Its own counter, separate from the conversion's
/// ([`crate::json::SCHEMA`]): it goes up only on an incompatible change to this output.
pub const SCHEMA: u32 = 1;

/// What `pdfsift info` reports. Field names are the JSON keys.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Info {
    /// The path as given on the command line.
    pub file: String,
    pub pages: usize,
    /// PDF version from the file header, e.g. "1.7".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Metadata::is_empty")]
    pub metadata: Metadata,
    /// Has a security handler (standard encryption, any revision).
    pub encrypted: bool,
    /// It opens only with a user password (`--password`); the next commands need it too.
    pub password_required: bool,
    /// Its permissions forbid copying text; pdfsift converts it anyway (finding 036).
    pub copy_restricted: bool,
    /// Has a structure tree (tagged PDF).
    pub tagged: bool,
    /// Outline (bookmark) entries that point to a page.
    pub outline_entries: usize,
    /// Distinct page sizes, the most common first.
    pub page_sizes: Vec<PageSize>,
    /// Pages with a usable text layer (including OCR layers).
    pub text_pages: usize,
    /// Pages that are scans (1-based), with or without an OCR layer.
    pub scanned_pages: Vec<usize>,
    /// Scanned pages whose text comes from an invisible OCR layer.
    pub ocr_pages: Vec<usize>,
    /// Pages with no text and no scan (blank, or drawings only).
    pub blank_pages: Vec<usize>,
    /// Distinct images the conversion would write (decorative ones and scanned pages
    /// left out; figures rendered as one picture are counted in `figures`).
    pub images: usize,
    /// Figures (vector drawings, image groups) rendered as one picture.
    pub figures: usize,
    /// Characters of the Markdown the conversion would print (without image links).
    pub markdown_chars: usize,
    /// Estimated tokens of that Markdown (chars / 4).
    pub markdown_tokens: usize,
    /// Estimated tokens per page, index 0 = page 1.
    pub page_tokens: Vec<usize>,
    /// Suggested next command lines.
    pub suggestions: Vec<String>,
}

/// Document information dictionary, only the entries present.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Metadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keywords: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub producer: Option<String>,
    /// ISO-like form of the PDF date (`2024-05-01 10:00:00+02:00`), or the raw value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<String>,
}

impl Metadata {
    pub fn is_empty(&self) -> bool {
        self == &Metadata::default()
    }

    fn entries(&self) -> [(&'static str, &Option<String>); 8] {
        [
            ("title", &self.title),
            ("author", &self.author),
            ("subject", &self.subject),
            ("keywords", &self.keywords),
            ("creator", &self.creator),
            ("producer", &self.producer),
            ("created", &self.created),
            ("modified", &self.modified),
        ]
    }
}

/// One page size and the pages that have it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct PageSize {
    /// Points, rounded.
    pub width: u32,
    pub height: u32,
    /// "A4", "Letter landscape"… when it is a common paper size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// 1-based pages.
    pub pages: Vec<usize>,
}

/// Analyses `path` and summarises it (needs PDFium).
pub fn info(path: &Path, password: Option<&str>) -> Result<Info> {
    let pdfium = engine::load()?;
    let opened = engine::open(pdfium, path, password)?;
    let (doc, raw) = (&opened.doc, &opened.raw);
    let pages = layout::analyze_document(doc, raw.as_ref());
    let outline = convert::outline(doc);
    let (scans, _) = convert::scan_notes(doc, raw.as_ref(), &pages, None, None);
    let mut warnings = Vec::new();
    let (images, figures, report) =
        convert::collect_images(doc, raw.as_ref(), &pages, None, &scans, None, &mut warnings);
    let md = markdown::render(
        &pages,
        &outline,
        &markdown::Options {
            source_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            pages: None,
            page_markers: true,
            heading_source: HeadingSource::Auto,
            images_dir: None,
            images,
            scans: scans.clone(),
            figures,
            links: crate::links::document_links(doc, &pages),
            lang: raw.as_ref().and_then(tags::RawDoc::language),
        },
    );

    let meta = doc.metadata();
    let get = |t| {
        meta.get(t)
            .map(|m| m.value().trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let metadata = Metadata {
        title: get(PdfDocumentMetadataTagType::Title),
        author: get(PdfDocumentMetadataTagType::Author),
        subject: get(PdfDocumentMetadataTagType::Subject),
        keywords: get(PdfDocumentMetadataTagType::Keywords),
        creator: get(PdfDocumentMetadataTagType::Creator),
        producer: get(PdfDocumentMetadataTagType::Producer),
        created: get(PdfDocumentMetadataTagType::CreationDate).map(|d| pdf_date(&d)),
        modified: get(PdfDocumentMetadataTagType::ModificationDate).map(|d| pdf_date(&d)),
    };
    let page_kinds: Vec<Kind> = pages
        .iter()
        .map(|p| match scans.get(&p.number) {
            Some(ScanNote::Scanned { .. }) => Kind::Scanned,
            Some(ScanNote::OcrLayer) => Kind::Ocr,
            // Furniture alone (a page number) is not text worth reading.
            _ if p.blocks.is_empty() => Kind::Blank,
            _ => Kind::Text,
        })
        .collect();
    let mut info = Info {
        file: path.display().to_string(),
        pages: pages.len(),
        version: version(doc.version()),
        metadata,
        encrypted: opened.security.encrypted(),
        password_required: opened.needs_password,
        copy_restricted: opened.security.copy_restricted(),
        tagged: raw.as_ref().is_some_and(tags::RawDoc::is_tagged),
        outline_entries: outline.len(),
        page_sizes: page_sizes(pages.iter().map(|p| (p.width, p.height))),
        images: report.distinct.len(),
        figures: report.figures,
        markdown_chars: md.markdown.chars().count(),
        page_tokens: page_tokens(&md.markdown, pages.len()),
        ..Default::default()
    };
    info.markdown_tokens = tokens(info.markdown_chars);
    info.set_pages(&page_kinds);
    info.suggestions = suggestions(&info);
    Ok(info)
}

/// What a page holds, for the `text:` line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text,
    Scanned,
    Ocr,
    Blank,
}

impl Info {
    fn set_pages(&mut self, kinds: &[Kind]) {
        for (i, k) in kinds.iter().enumerate() {
            let n = i + 1;
            match k {
                Kind::Text => self.text_pages += 1,
                Kind::Ocr => {
                    self.text_pages += 1;
                    self.scanned_pages.push(n);
                    self.ocr_pages.push(n);
                }
                Kind::Scanned => self.scanned_pages.push(n),
                Kind::Blank => self.blank_pages.push(n),
            }
        }
    }

    /// The plain-text report: `key: value` lines.
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        let mut line = |k: &str, v: &str| {
            let _ = writeln!(s, "{k}: {}", one_line(v));
        };
        line("file", &self.file);
        line("pages", &self.pages.to_string());
        if let Some(v) = &self.version {
            line("pdf version", v);
        }
        for (k, v) in self.metadata.entries() {
            if let Some(v) = v {
                line(k, v);
            }
        }
        let mut encrypted = yes_no(self.encrypted).to_string();
        if self.password_required {
            encrypted.push_str("; needs a password");
        }
        if self.copy_restricted {
            encrypted.push_str("; its owner forbids copying text (pdfsift converts it anyway)");
        }
        line("encrypted", &encrypted);
        line("tagged", yes_no(self.tagged));
        line(
            "outline",
            &match self.outline_entries {
                0 => "none".to_string(),
                1 => "1 entry".to_string(),
                n => format!("{n} entries"),
            },
        );
        match self.page_sizes.as_slice() {
            [] => {}
            [one] => line("page size", &size_label(one)),
            many => {
                let v: Vec<String> = many
                    .iter()
                    .map(|p| format!("{} on {}", size_label(p), page_list(&p.pages)))
                    .collect();
                line("page sizes", &v.join("; "));
            }
        }
        let mut text = format!("{}/{} pages", self.text_pages, self.pages);
        if !self.scanned_pages.is_empty() {
            let _ = write!(text, "; scanned: {}", page_list(&self.scanned_pages));
            if !self.ocr_pages.is_empty() {
                let _ = write!(text, " (OCR layer: {})", page_list(&self.ocr_pages));
            }
        }
        if !self.blank_pages.is_empty() {
            let _ = write!(text, "; no text: {}", page_list(&self.blank_pages));
        }
        line("text", &text);
        let mut images = self.images.to_string();
        if self.figures > 0 {
            let _ = write!(images, "; figures: {}", self.figures);
        }
        line("images", &images);
        let mut size = format!(
            "~{} tokens ({} chars)",
            approx(self.markdown_tokens),
            self.markdown_chars
        );
        if self.pages > 1
            && let Some((i, &t)) = self
                .page_tokens
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(&a.0)))
            && t > 0
        {
            let _ = write!(size, "; largest page: {} (~{} tokens)", i + 1, approx(t));
        }
        line("markdown", &size);
        for c in &self.suggestions {
            line("next", c);
        }
        s
    }
}

fn yes_no(b: bool) -> &'static str {
    if b { "yes" } else { "no" }
}

/// Metadata values can hold line breaks: keep one `key: value` per line.
fn one_line(v: &str) -> String {
    v.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn tokens(chars: usize) -> usize {
    chars.div_ceil(CHARS_PER_TOKEN)
}

/// `950`, `1.2k`, `12.3k`, `123k`.
fn approx(n: usize) -> String {
    match n {
        0..1000 => n.to_string(),
        1000..100_000 => format!("{:.1}k", n as f64 / 1000.0),
        _ => format!("{}k", (n + 500) / 1000),
    }
}

fn size_label(p: &PageSize) -> String {
    match &p.name {
        Some(n) => format!("{} x {} pt ({n})", p.width, p.height),
        None => format!("{} x {} pt", p.width, p.height),
    }
}

/// `1-3,5,7-9`: the `--pages` syntax.
fn page_list(pages: &[usize]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < pages.len() {
        let start = pages[i];
        let mut end = start;
        while i + 1 < pages.len() && pages[i + 1] == end + 1 {
            end += 1;
            i += 1;
        }
        out.push(if end == start {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
        i += 1;
    }
    out.join(",")
}

fn version(v: PdfDocumentVersion) -> Option<String> {
    use PdfDocumentVersion::*;
    let n = match v {
        Unset => return None,
        Pdf1_0 => 10,
        Pdf1_1 => 11,
        Pdf1_2 => 12,
        Pdf1_3 => 13,
        Pdf1_4 => 14,
        Pdf1_5 => 15,
        Pdf1_6 => 16,
        Pdf1_7 => 17,
        Pdf2_0 => 20,
        Other(n) if (10..100).contains(&n) => n,
        Other(_) => return None,
    };
    Some(format!("{}.{}", n / 10, n % 10))
}

/// Common paper sizes in points (portrait).
const PAPERS: &[(&str, f32, f32)] = &[
    ("A3", 841.89, 1190.55),
    ("A4", 595.28, 841.89),
    ("A5", 419.53, 595.28),
    ("Letter", 612.0, 792.0),
    ("Legal", 612.0, 1008.0),
    ("Tabloid", 792.0, 1224.0),
];

fn paper_name(w: f32, h: f32) -> Option<String> {
    let near = |a: f32, b: f32| (a - b).abs() <= PAPER_TOLERANCE;
    PAPERS.iter().find_map(|&(name, pw, ph)| {
        if near(w, pw) && near(h, ph) {
            Some(name.to_string())
        } else if near(w, ph) && near(h, pw) {
            Some(format!("{name} landscape"))
        } else {
            None
        }
    })
}

/// Groups the pages by size (rounded to the point), most common first, then by first
/// page.
fn page_sizes(sizes: impl Iterator<Item = (f32, f32)>) -> Vec<PageSize> {
    // `as u32` saturates and maps NaN to 0: a hostile MediaBox cannot panic here.
    let pt = |v: f32| v.round() as u32;
    let mut groups: BTreeMap<(u32, u32), PageSize> = BTreeMap::new();
    for (i, (w, h)) in sizes.enumerate() {
        groups
            .entry((pt(w), pt(h)))
            .or_insert_with(|| PageSize {
                width: pt(w),
                height: pt(h),
                name: paper_name(w, h),
                pages: Vec::new(),
            })
            .pages
            .push(i + 1);
    }
    let mut out: Vec<PageSize> = groups.into_values().collect();
    out.sort_by(|a, b| {
        b.pages
            .len()
            .cmp(&a.pages.len())
            .then(a.pages.cmp(&b.pages))
    });
    out
}

/// Estimated tokens of each page's Markdown, split at the `<!-- page: N -->` markers.
/// Text before the first marker (the metadata comment) is left out.
fn page_tokens(md: &str, pages: usize) -> Vec<usize> {
    let mut chars = vec![0usize; pages];
    let mut current: Option<usize> = None;
    for l in md.split_inclusive('\n') {
        if let Some(n) = l
            .strip_prefix("<!-- page: ")
            .and_then(|r| r.trim_end().strip_suffix(" -->"))
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|&n| (1..=pages).contains(&n))
        {
            current = Some(n - 1);
        }
        if let Some(i) = current {
            chars[i] += l.chars().count();
        }
    }
    chars.into_iter().map(tokens).collect()
}

/// Quotes a path for a POSIX shell when it holds anything but safe characters.
fn shell_quote(s: &str) -> String {
    let safe = |c: char| c.is_ascii_alphanumeric() || "-_./:\\+@%=,".contains(c);
    if !s.is_empty() && s.chars().all(safe) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

pub(crate) fn suggestions(info: &Info) -> Vec<String> {
    let mut file = shell_quote(&info.file);
    // A placeholder, never the password itself: the report may be logged or shared.
    if info.password_required {
        file.push_str(" --password <password>");
    }
    let mut out = Vec::new();
    // To answer a question, searching is the cheapest route (achado 055, milestone 1.1):
    // it comes first whenever there is text to search.
    if info.text_pages > 0 {
        out.push(format!("pdfsift find {file} <term>"));
    }
    if info.outline_entries > 0 {
        out.push(format!("pdfsift toc {file}"));
    }
    if info.markdown_tokens > LARGE_TOKENS {
        let mut sum = 0;
        let mut last = 0;
        for (i, t) in info.page_tokens.iter().enumerate() {
            sum += t;
            if sum > FIRST_READ_TOKENS && i > 0 {
                break;
            }
            last = i + 1;
        }
        let range = if last <= 1 {
            "1".to_string()
        } else {
            format!("1-{last}")
        };
        out.push(format!("pdfsift {file} --pages {range}"));
    } else {
        out.push(format!("pdfsift {file}"));
    }
    // Scanned pages with no OCR layer have no text to convert (decision 0010, achado
    // 046). Prose, not a pdfsift command: the OCR tool is the user's choice.
    if info
        .scanned_pages
        .iter()
        .any(|p| !info.ocr_pages.contains(p))
    {
        let stem = match info.file.rsplit_once('.') {
            Some((stem, ext)) if ext.eq_ignore_ascii_case("pdf") && !stem.is_empty() => stem,
            _ => &info.file,
        };
        out.push(format!(
            "run OCR on the scanned pages to get their text (e.g. ocrmypdf {} {}), then convert the new file",
            shell_quote(&info.file),
            shell_quote(&format!("{stem}-ocr.pdf"))
        ));
    }
    out
}

/// A PDF date (`D:YYYYMMDDHHmmSSOHH'mm'`, every part after the year optional) as
/// `YYYY-MM-DD HH:MM:SS+HH:MM`; the raw string when it does not parse.
fn pdf_date(raw: &str) -> String {
    parse_pdf_date(raw).unwrap_or_else(|| raw.to_string())
}

fn parse_pdf_date(raw: &str) -> Option<String> {
    let s = raw.trim();
    let s = s.strip_prefix("D:").unwrap_or(s);
    let digits = s.bytes().take_while(u8::is_ascii_digit).count();
    if digits < 4 || digits % 2 != 0 || digits > 14 {
        return None;
    }
    let (num, tz) = s.split_at(digits);
    let part = |a: usize, default: &str| num.get(a..a + 2).unwrap_or(default).to_string();
    let year = &num[..4];
    let mut out = format!("{year}-{}-{}", part(4, "01"), part(6, "01"),);
    if digits > 8 {
        let _ = write!(
            out,
            " {}:{}:{}",
            part(8, "00"),
            part(10, "00"),
            part(12, "00")
        );
    }
    let tz = tz.trim_end_matches('\'');
    match tz.chars().next() {
        None => {}
        Some('Z') if tz.len() == 1 || tz[1..].bytes().all(|b| b == b'0' || b == b'\'') => {
            out.push('Z')
        }
        Some(sign @ ('+' | '-' | 'Z')) => {
            let rest: String = tz[1..].chars().filter(char::is_ascii_digit).collect();
            if rest.len() != 2 && rest.len() != 4 {
                return None;
            }
            let sign = if sign == 'Z' { '+' } else { sign };
            let mm = rest.get(2..4).unwrap_or("00");
            let _ = write!(out, "{sign}{}:{mm}", &rest[..2]);
        }
        Some(_) => return None,
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_dates() {
        assert_eq!(
            pdf_date("D:20240501103000+02'00'"),
            "2024-05-01 10:30:00+02:00"
        );
        assert_eq!(pdf_date("D:20240501103000Z"), "2024-05-01 10:30:00Z");
        assert_eq!(pdf_date("D:20240501103000Z00'00'"), "2024-05-01 10:30:00Z");
        assert_eq!(
            pdf_date("D:20240501103000-05'30"),
            "2024-05-01 10:30:00-05:30"
        );
        assert_eq!(pdf_date("D:2024"), "2024-01-01");
        assert_eq!(pdf_date("20240501"), "2024-05-01");
        assert_eq!(pdf_date("D:202405011030"), "2024-05-01 10:30:00");
        // Not a PDF date: kept as written.
        assert_eq!(pdf_date("Tue May 1 2024"), "Tue May 1 2024");
        assert_eq!(pdf_date("D:2024050"), "D:2024050");
        assert_eq!(pdf_date("D:20240501+2"), "D:20240501+2");
    }

    #[test]
    fn page_lists() {
        assert_eq!(page_list(&[]), "");
        assert_eq!(page_list(&[3]), "3");
        assert_eq!(page_list(&[1, 2, 3, 5, 7, 8]), "1-3,5,7-8");
    }

    #[test]
    fn approx_tokens() {
        assert_eq!(approx(950), "950");
        assert_eq!(approx(1234), "1.2k");
        assert_eq!(approx(12_345), "12.3k");
        assert_eq!(approx(123_456), "123k");
        assert_eq!(tokens(0), 0);
        assert_eq!(tokens(9), 3);
    }

    #[test]
    fn page_size_groups() {
        let sizes = [
            (595.28, 841.89),
            (595.0, 842.0),
            (841.89, 595.28),
            (612.0, 792.0),
            (595.3, 841.9),
            (f32::NAN, 10.0),
        ];
        let g = page_sizes(sizes.into_iter());
        assert_eq!(g[0].pages, vec![1, 2, 5]);
        assert_eq!(g[0].name.as_deref(), Some("A4"));
        assert_eq!((g[0].width, g[0].height), (595, 842));
        assert_eq!(g[1].name.as_deref(), Some("A4 landscape"));
        assert_eq!(g[2].name.as_deref(), Some("Letter"));
        assert_eq!((g[3].width, g[3].height, g[3].name.clone()), (0, 10, None));
    }

    #[test]
    fn page_token_split() {
        let md = "<!-- pdfsift: source=x.pdf pages=1-2/2 -->\n<!-- page: 1 -->\n\
                  abcdefgh\n<!-- page: 2 -->\n<!-- page: 9 -->\nx\n";
        // Page 1: marker (17) + 9; page 2: its marker (17), the bogus one (17) and 2.
        assert_eq!(page_tokens(md, 2), vec![tokens(26), tokens(36)]);
    }

    #[test]
    fn shell_quoting() {
        assert_eq!(shell_quote("docs/a-b_1.pdf"), "docs/a-b_1.pdf");
        assert_eq!(shell_quote("C:\\x\\y.pdf"), "C:\\x\\y.pdf");
        assert_eq!(shell_quote("my file.pdf"), "'my file.pdf'");
        assert_eq!(shell_quote("it's.pdf"), r"'it'\''s.pdf'");
    }

    fn sample() -> Info {
        let mut i = Info {
            file: "my doc.pdf".into(),
            pages: 5,
            version: Some("1.7".into()),
            metadata: Metadata {
                title: Some("A\n title".into()),
                created: Some("2024-05-01".into()),
                ..Default::default()
            },
            tagged: true,
            outline_entries: 3,
            page_sizes: page_sizes([(612.0, 792.0); 5].into_iter()),
            images: 2,
            figures: 1,
            markdown_chars: 100_000,
            markdown_tokens: 25_000,
            page_tokens: vec![4000, 4000, 4000, 9000, 4000],
            ..Default::default()
        };
        i.set_pages(&[
            Kind::Text,
            Kind::Scanned,
            Kind::Ocr,
            Kind::Text,
            Kind::Blank,
        ]);
        i.suggestions = suggestions(&i);
        i
    }

    #[test]
    fn text_report() {
        assert_eq!(
            sample().to_text(),
            "file: my doc.pdf\n\
             pages: 5\n\
             pdf version: 1.7\n\
             title: A title\n\
             created: 2024-05-01\n\
             encrypted: no\n\
             tagged: yes\n\
             outline: 3 entries\n\
             page size: 612 x 792 pt (Letter)\n\
             text: 3/5 pages; scanned: 2-3 (OCR layer: 3); no text: 5\n\
             images: 2; figures: 1\n\
             markdown: ~25.0k tokens (100000 chars); largest page: 4 (~9.0k tokens)\n\
             next: pdfsift find 'my doc.pdf' <term>\n\
             next: pdfsift toc 'my doc.pdf'\n\
             next: pdfsift 'my doc.pdf' --pages 1-2\n\
             next: run OCR on the scanned pages to get their text (e.g. ocrmypdf \
             'my doc.pdf' 'my doc-ocr.pdf'), then convert the new file\n"
        );
    }

    #[test]
    fn mixed_sizes_and_small_doc() {
        let mut i = sample();
        i.page_sizes = page_sizes([(612.0, 792.0), (612.0, 792.0), (300.0, 200.0)].into_iter());
        i.outline_entries = 0;
        i.markdown_tokens = 500;
        i.suggestions = suggestions(&i);
        let text = i.to_text();
        assert!(text.contains("page sizes: 612 x 792 pt (Letter) on 1-2; 300 x 200 pt on 3\n"));
        assert!(text.contains("outline: none\n"));
        assert!(text.contains("next: pdfsift 'my doc.pdf'\n"));
        assert!(text.ends_with("'my doc-ocr.pdf'), then convert the new file\n"));
    }

    #[test]
    fn json_keys() {
        let v = serde_json::to_value(sample()).unwrap();
        assert_eq!(v["scanned_pages"], serde_json::json!([2, 3]));
        assert_eq!(v["metadata"]["title"], "A\n title");
        assert!(v["metadata"].get("author").is_none());
        assert_eq!(v["page_sizes"][0]["name"], "Letter");
        let empty = serde_json::to_value(Info::default()).unwrap();
        assert!(empty.get("metadata").is_none() && empty.get("version").is_none());
        // The format version comes first (decision 0010).
        let line = crate::json::to_line(SCHEMA, &sample());
        assert!(line.starts_with("{\"schema\":1,\"file\":"), "{line}");
        assert!(line.ends_with("}\n") && !line[..line.len() - 1].contains('\n'));
    }
}
