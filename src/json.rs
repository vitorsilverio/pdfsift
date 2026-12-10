//! `pdfsift <file.pdf> --json`: the conversion as a JSON document, for programs and
//! agents that want the structure instead of Markdown text (docs/uso.md, `--json`).
//!
//! A mirror, not a second pipeline: it is written from the same [`Item`] list as the
//! Markdown ([`markdown::build`]), so both outputs always take the same decisions
//! (headings, joined paragraphs, lists, tables, images, captions, page notes).
//! Differences are of form only: page markers become each item's `page` field, and the
//! text is plain (no Markdown escaping), since a JSON consumer reads strings, not
//! Markdown.

use serde::Serialize;

use crate::layout::Page;
use crate::layout::table::{Align, Body};
use crate::markdown::{self, Item, Nesting, OutlineEntry, Seg};

/// Version of the conversion's JSON format (decision 0010; `docs/schema/pdfsift.schema.json`).
/// It goes up only on an incompatible change (a field removed, renamed or retyped); new
/// fields and new item types are additive and keep it. `info --json` and `toc --json`
/// have their own counters ([`crate::info::SCHEMA`], [`crate::toc::SCHEMA`]): the three
/// outputs are separate contracts, and a break in one must not make the consumers of
/// the others look for a change that is not there.
pub const SCHEMA: u32 = 1;

/// The whole output. Field order is the key order (serde keeps declaration order).
#[derive(Debug, Serialize)]
pub struct Document {
    /// Always [`SCHEMA`]; the first key, so a consumer can check it before the rest.
    pub schema: u32,
    /// File name of the PDF (never an absolute path: determinism).
    pub source: String,
    pub pages: Pages,
    /// Directory the image paths are in, when an image was written.
    pub images_dir: Option<String>,
    pub warnings: Vec<String>,
    pub items: Vec<Node>,
}

#[derive(Debug, Serialize)]
pub struct Pages {
    /// 1-based numbers of the converted pages.
    pub selected: Vec<usize>,
    pub total: usize,
}

/// One element in reading order. `page` is the 1-based page it starts on.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Node {
    Heading {
        page: usize,
        level: u8,
        text: String,
    },
    Paragraph {
        page: usize,
        text: String,
    },
    /// Consecutive paragraphs of a block quote; nesting is each paragraph's `depth`
    /// (1 = quoted once, 2 = a quote inside the quote; achado 025).
    Quote {
        page: usize,
        /// This quote continues the one that ended the previous page (decision 0010,
        /// achado 046); omitted otherwise.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        continued: bool,
        paragraphs: Vec<QuoteParagraph>,
    },
    /// Consecutive list items of one page; nesting is each entry's `depth`.
    List {
        page: usize,
        /// This list continues the one that ended the previous page: the item keeps one
        /// `page` an agent can cite. When the previous page's last item goes on with a
        /// paragraph, the first entry here is that paragraph (its `depth` is the item's,
        /// no `number`). Omitted otherwise.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        continued: bool,
        /// The first item is numbered (a continued list takes the previous one's).
        ordered: bool,
        items: Vec<ListEntry>,
    },
    Code {
        page: usize,
        text: String,
    },
    /// A table with a certain grid (achado 013): header = first logical row.
    Table {
        page: usize,
        /// This piece continues a table from the previous page (since 1.1 a table across
        /// pages is one piece per page; achado 027); omitted otherwise. When the source
        /// did not repeat the header, `header` is the piece's first row.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        continued: bool,
        /// The table's caption (achado 031), absent when none was found. It is not
        /// repeated as a paragraph.
        #[serde(skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        /// Text from full-width rows at the foot of the table (notes, sources; achado
        /// 050), taken out of the rows. Full-width rows at the top of the header join
        /// `caption`.
        #[serde(skip_serializing_if = "Option::is_none")]
        notes: Option<String>,
        header: Vec<String>,
        rows: Vec<Vec<String>>,
        /// One of `left`, `right`, `center` per column.
        align: Vec<&'static str>,
    },
    /// A table whose grid is uncertain: its words laid out by x, as in the Markdown's
    /// fenced block.
    TableLayout {
        page: usize,
        /// Same as for `Table`: a later piece of a layout block cut by a page break.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        continued: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
        text: String,
    },
    Image {
        page: usize,
        /// The written file; null with `--no-images` (or when it could not be written).
        path: Option<String>,
        /// The caption, else the tag's `/Alt`, else empty (never invented).
        alt: String,
        /// The `/Alt` when it describes more than the caption (achado 018).
        #[serde(skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        kind: ImageKind,
    },
    /// A page without a text layer (a scan); its image follows as an `image` of kind
    /// `scan` when it was rendered.
    ScannedPage {
        page: usize,
    },
    /// The page's text comes from an invisible OCR layer under a scan.
    OcrPage {
        page: usize,
    },
    /// No text layer and not classified as a scan or a blank page.
    NoTextLayer {
        page: usize,
    },
    BlankPage {
        page: usize,
    },
    /// Labels drawn inside a figure (achado 012, 020), in reading order.
    FigureText {
        page: usize,
        texts: Vec<String>,
    },
    /// A footnote (at the end of its page's items) or an endnote (where it is in the
    /// PDF), decision 0005. Its calls stay in the text of the other items as `[^label]`,
    /// as in the Markdown; `label` is the note's number, or `p<page>-<n>` when numbers
    /// repeat in the document.
    Footnote {
        page: usize,
        label: String,
        text: String,
    },
}

#[derive(Debug, PartialEq, Serialize)]
pub struct QuoteParagraph {
    pub text: String,
    /// 1 = top-level quote.
    pub depth: u8,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ListEntry {
    /// The item's text; an enumerator other than a number (`a)`, `(iv)`) stays in front.
    /// Further paragraphs of the item follow after a blank line (two newlines).
    pub text: String,
    /// 0 = top level.
    pub depth: usize,
    /// The source's number, for a numbered item.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<u64>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind {
    /// An image object of the page.
    Image,
    /// A figure rendered as one picture (achado 020).
    Figure,
    /// A scanned page rendered or copied as a whole (achado 017).
    Scan,
}

/// The document for analysed pages; `warnings` holds the conversion's own warnings
/// (the caller adds those of the earlier stages).
pub fn document(pages: &[Page], outline: &[OutlineEntry], opts: &markdown::Options) -> Document {
    let (pages, notes) = markdown::prepare(pages);
    let built = markdown::build(&pages, &notes, outline, opts);
    let mut items = nodes(&built);
    items.iter_mut().for_each(resolve_calls);
    Document {
        schema: SCHEMA,
        source: opts.source_name.clone(),
        pages: Pages {
            selected: built.shown,
            total: built.total,
        },
        images_dir: opts.images_dir.clone(),
        warnings: built.warnings,
        items,
    }
}

/// Pretty-printed JSON with a final newline.
pub fn to_string(doc: &Document) -> String {
    // Serializing these types cannot fail: no maps with non-string keys, no custom
    // `Serialize` impls.
    let mut s = serde_json::to_string_pretty(doc).unwrap_or_default();
    s.push('\n');
    s
}

/// `{"schema": n, …the fields of `body`…}`: puts the format version in front of an
/// output that is also used as a plain struct (`info`, `toc`), without a field that its
/// text form and its tests would have to carry.
#[derive(Debug, Serialize)]
pub struct Versioned<'a, T> {
    pub schema: u32,
    #[serde(flatten)]
    pub body: &'a T,
}

/// One line of JSON with a final newline (`info --json`, `toc --json`).
pub fn to_line<T: Serialize>(schema: u32, body: &T) -> String {
    // Same as `to_string`: plain structs with string keys cannot fail to serialize.
    let mut s = serde_json::to_string(&Versioned { schema, body }).unwrap_or_default();
    s.push('\n');
    s
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn nodes(built: &markdown::Built) -> Vec<Node> {
    let ev = &built.ev;
    let text = |segs: &[Seg]| markdown::join_lines(segs, ev);
    let mut out = Vec::new();
    let mut page = 0;
    // Same nesting as the Markdown: kept across a page break, reset by any other item.
    let mut nest = Nesting::default();
    // The open list / quote: index of its node and the page of its last item. Kept
    // across page markers and footnotes (as the Markdown does), so the next page's
    // items are recognised as a continuation; any other item closes it.
    let mut open_list: Option<(usize, usize)> = None;
    let mut open_quote: Option<(usize, usize)> = None;
    for it in built.items.iter().filter(|it| !markdown::leader_only(it)) {
        let is_list = matches!(it, Item::List { .. } | Item::ListPara { .. });
        let is_quote = matches!(it, Item::Paragraph { quote, .. } if *quote > 0);
        if !matches!(it, Item::PageMarker(_) | Item::Footnote { .. }) {
            if !is_list {
                open_list = None;
            }
            if !is_quote {
                open_quote = None;
            }
        }
        if !is_list && !matches!(it, Item::PageMarker(_) | Item::Footnote { .. }) {
            nest.clear();
        }
        match it {
            Item::PageMarker(n) => page = *n,
            Item::Image(dest, alt, desc, figure) => {
                let alt = collapse(alt);
                // The Markdown writes nothing for an image with neither file nor text.
                if dest.is_some() || !alt.is_empty() {
                    out.push(Node::Image {
                        page,
                        path: dest.clone(),
                        alt,
                        title: desc.as_deref().map(collapse).filter(|d| !d.is_empty()),
                        kind: if *figure {
                            ImageKind::Figure
                        } else {
                            ImageKind::Image
                        },
                    });
                }
            }
            Item::NoText(n) => out.push(Node::NoTextLayer { page: *n }),
            Item::Blank(n) => out.push(Node::BlankPage { page: *n }),
            Item::Scanned(n, image) => {
                out.push(Node::ScannedPage { page: *n });
                if let Some(path) = image {
                    out.push(Node::Image {
                        page: *n,
                        path: Some(path.clone()),
                        // Same text as the Markdown's alt (decision 0010, achado 046).
                        alt: format!("page {n} (scanned)"),
                        title: None,
                        kind: ImageKind::Scan,
                    });
                }
            }
            Item::OcrLayer(n) => out.push(Node::OcrPage { page: *n }),
            Item::Heading(level, segs, (p, _, _)) => out.push(Node::Heading {
                page: *p,
                level: *level,
                text: text(segs),
            }),
            Item::Paragraph { segs, quote, .. } if *quote > 0 => {
                let para = QuoteParagraph {
                    text: text(segs),
                    depth: *quote,
                };
                let qpage = segs.first().map_or(page, |s| s.page.number);
                match open_quote {
                    Some((i, last)) if i + 1 == out.len() && last == qpage => {
                        if let Some(Node::Quote { paragraphs, .. }) = out.get_mut(i) {
                            paragraphs.push(para);
                        }
                    }
                    prev => {
                        out.push(Node::Quote {
                            page: qpage,
                            continued: prev.is_some_and(|(_, last)| last != qpage),
                            paragraphs: vec![para],
                        });
                        open_quote = Some((out.len() - 1, qpage));
                    }
                }
            }
            Item::Paragraph { segs, .. } => out.push(Node::Paragraph {
                page: segs.first().map_or(page, |s| s.page.number),
                text: text(segs),
            }),
            Item::ListPara { segs, .. } => {
                let t = text(segs);
                match open_list {
                    Some((i, last)) if i + 1 == out.len() && last == page => {
                        if let Some(Node::List { items, .. }) = out.get_mut(i)
                            && let Some(e) = items.last_mut()
                        {
                            e.text.push_str("\n\n");
                            e.text.push_str(&t);
                        }
                    }
                    // The item started on the previous page: this page's list opens with
                    // its continuation paragraph, still inside the item (achado 046).
                    Some((i, last)) if last != page => {
                        let (ordered, depth) = match out.get(i) {
                            Some(Node::List { ordered, items, .. }) => {
                                (*ordered, items.last().map_or(0, |e| e.depth))
                            }
                            _ => (false, 0),
                        };
                        out.push(Node::List {
                            page,
                            continued: true,
                            ordered,
                            items: vec![ListEntry {
                                text: t,
                                depth,
                                number: None,
                            }],
                        });
                        open_list = Some((out.len() - 1, page));
                    }
                    _ => out.push(Node::Paragraph { page, text: t }),
                }
            }
            Item::FigureText(_, texts) => out.push(Node::FigureText {
                page,
                texts: texts.clone(),
            }),
            Item::Table(t) => out.push(table(t, ev)),
            Item::Footnote {
                label,
                page: p,
                segs,
            } => out.push(Node::Footnote {
                page: *p,
                label: label.clone(),
                text: text(segs),
            }),
            Item::Code(t) => out.push(Node::Code {
                page,
                text: t.clone(),
            }),
            Item::List {
                marker,
                x,
                size,
                segs,
                ..
            } => {
                let prefix = markdown::list_prefix(marker);
                let (_, depth) = nest.open(*x, *size, markdown::prefix_width(&prefix));
                let number = markdown::list_number(marker);
                let mut t = text(segs);
                if number.is_none() && !markdown::group_bullet(marker) {
                    t = format!("{marker} {t}");
                }
                let entry = ListEntry {
                    text: t,
                    depth,
                    number,
                };
                match open_list {
                    Some((i, last)) if i + 1 == out.len() && last == page => {
                        if let Some(Node::List { items, .. }) = out.get_mut(i) {
                            items.push(entry);
                        }
                    }
                    prev => {
                        out.push(Node::List {
                            page,
                            continued: prev.is_some_and(|(_, last)| last != page),
                            ordered: number.is_some(),
                            items: vec![entry],
                        });
                        open_list = Some((out.len() - 1, page));
                    }
                }
            }
        }
    }
    out
}

/// Footnote calls ([`crate::footnotes::CALL_OPEN`]) as `[^label]` in every text.
fn resolve_calls(node: &mut Node) {
    let r = |s: &mut String| *s = crate::footnotes::resolve(s);
    match node {
        Node::Heading { text, .. }
        | Node::Paragraph { text, .. }
        | Node::Code { text, .. }
        | Node::Footnote { text, .. } => r(text),
        Node::TableLayout { text, caption, .. } => {
            r(text);
            caption.iter_mut().for_each(r);
        }
        Node::List { items, .. } => items.iter_mut().for_each(|e| r(&mut e.text)),
        Node::Quote { paragraphs, .. } => paragraphs.iter_mut().for_each(|p| r(&mut p.text)),
        Node::Table {
            header,
            rows,
            caption,
            notes,
            ..
        } => header
            .iter_mut()
            .chain(rows.iter_mut().flatten())
            .chain(caption.iter_mut())
            .chain(notes.iter_mut())
            .for_each(r),
        Node::FigureText { texts, .. } => texts.iter_mut().for_each(r),
        Node::Image { alt, title, .. } => {
            r(alt);
            if let Some(t) = title {
                r(t);
            }
        }
        Node::ScannedPage { .. }
        | Node::OcrPage { .. }
        | Node::NoTextLayer { .. }
        | Node::BlankPage { .. } => {}
    }
}

/// One item per piece of a table: a table across pages gives one per page, the later
/// ones `continued` (achado 027).
fn table(t: &markdown::TableItem, ev: &crate::layout::hyphen::DocEvidence) -> Node {
    let page = t.page();
    let lifted = |cells: &[crate::layout::table::Cell]| -> Vec<String> {
        cells
            .iter()
            .map(|cell| {
                let lines = t.cell_lines(cell);
                markdown::join_lines(&markdown::TableItem::segs(&lines), ev)
            })
            .collect()
    };
    let caption: Vec<String> = (!t.caption.is_empty())
        .then(|| markdown::join_lines(&t.caption, ev))
        .into_iter()
        .chain(lifted(&t.above))
        .collect();
    let caption = (!caption.is_empty()).then(|| caption.join("\n"));
    let notes = lifted(&t.below);
    let notes = (!notes.is_empty()).then(|| notes.join("\n"));
    match &t.body {
        Body::Grid {
            align,
            rows,
            header: header_rows,
        } => {
            let rows: Vec<Vec<String>> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| {
                            let lines = t.cell_lines(cell);
                            markdown::join_lines(&markdown::TableItem::segs(&lines), ev)
                        })
                        .collect()
                })
                .collect();
            let (header, rows) = if rows.is_empty() {
                (Vec::new(), Vec::new())
            } else {
                let (h, b) = markdown::header_and_body(&rows, *header_rows, align.len());
                (h, b.to_vec())
            };
            Node::Table {
                page: page.number,
                continued: t.part > 0,
                caption,
                notes,
                header,
                rows,
                align: align
                    .iter()
                    .map(|a| match a {
                        Align::Left => "left",
                        Align::Right => "right",
                        Align::Center => "center",
                    })
                    .collect(),
            }
        }
        Body::Layout { rows } => Node::TableLayout {
            page: page.number,
            continued: t.part > 0,
            caption,
            text: markdown::layout_piece_text(rows, t.layout_rows.as_ref()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::frame::Frame;
    use crate::layout::hyphen::DocEvidence;
    use crate::markdown::{Built, HeadingSource};

    fn page(number: usize) -> Page {
        Page {
            number,
            width: 600.0,
            height: 800.0,
            regions: Vec::new(),
            blocks: Vec::new(),
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: Vec::new(),
            frame: Frame::upright(600.0, 800.0),
            tag_cells: Vec::new(),
        }
    }

    fn seg(p: &Page) -> Vec<Seg<'_>> {
        vec![Seg {
            page: p,
            words: &[],
        }]
    }

    fn built<'a>(items: Vec<Item<'a>>) -> Built<'a> {
        Built {
            items,
            ev: DocEvidence::default(),
            warnings: Vec::new(),
            heading_source: HeadingSource::Auto,
            shown: vec![1, 2],
            total: 2,
        }
    }

    fn item<'a>(p: &'a Page, marker: &str) -> Item<'a> {
        Item::List {
            marker: marker.into(),
            x: 50.0,
            size: 10.0,
            segs: seg(p),
            text_x: 64.0,
        }
    }

    fn para<'a>(p: &'a Page) -> Item<'a> {
        Item::ListPara {
            segs: seg(p),
            size: 10.0,
            marker: "1.".into(),
            x: 50.0,
            text_x: 64.0,
        }
    }

    #[test]
    fn list_continued_on_the_next_page_keeps_one_item_per_page() {
        let (p1, p2) = (page(1), page(2));
        let b = built(vec![
            Item::PageMarker(1),
            item(&p1, "1."),
            Item::PageMarker(2),
            item(&p2, "2."),
        ]);
        let v = serde_json::to_value(nodes(&b)).unwrap();
        assert_eq!(v[0]["page"], 1);
        assert!(v[0].get("continued").is_none());
        assert_eq!(
            (v[1]["page"].as_u64(), &v[1]["continued"]),
            (Some(2), &true.into())
        );
        assert_eq!(v[1]["ordered"], true);
        assert_eq!(v[1]["items"][0]["number"], 2);
    }

    #[test]
    fn item_paragraph_on_the_next_page_stays_in_the_list() {
        let (p1, p2) = (page(1), page(2));
        let b = built(vec![
            Item::PageMarker(1),
            item(&p1, "3."),
            Item::PageMarker(2),
            para(&p2),
            item(&p2, "4."),
            para(&p2),
        ]);
        let v = serde_json::to_value(nodes(&b)).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 2, "{v}");
        assert_eq!(v[1]["type"], "list");
        assert_eq!(v[1]["continued"], true);
        assert_eq!(v[1]["ordered"], true);
        let items = v[1]["items"].as_array().unwrap();
        // The continuation, then item 4 with its own paragraph (two newlines).
        assert_eq!(items.len(), 2, "{v}");
        assert!(items[0].get("number").is_none());
        assert_eq!(items[0]["depth"], 0);
        assert_eq!(items[1]["number"], 4);
        assert_eq!(items[1]["text"], "\n\n");
    }

    #[test]
    fn other_items_close_the_list() {
        let (p1, p2) = (page(1), page(2));
        let b = built(vec![
            Item::PageMarker(1),
            item(&p1, "-"),
            Item::Code("x".into()),
            Item::PageMarker(2),
            item(&p2, "-"),
        ]);
        let v = serde_json::to_value(nodes(&b)).unwrap();
        assert!(v[2].get("continued").is_none(), "{v}");
    }

    #[test]
    fn quote_continued_on_the_next_page() {
        let (p1, p2) = (page(1), page(2));
        let q = |p| Item::Paragraph {
            segs: seg(p),
            size: 10.0,
            quote: 1,
            full_last: false,
        };
        let b = built(vec![
            Item::PageMarker(1),
            q(&p1),
            Item::PageMarker(2),
            q(&p2),
            q(&p2),
        ]);
        let v = serde_json::to_value(nodes(&b)).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 2, "{v}");
        assert!(v[0].get("continued").is_none());
        assert_eq!(v[1]["continued"], true);
        assert_eq!(v[1]["paragraphs"].as_array().unwrap().len(), 2);
    }
}
