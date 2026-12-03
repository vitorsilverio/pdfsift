//! Deterministic fuzzer for the pure stages (achado 035): synthetic pages go through the
//! whole pipeline after extraction (words, furniture, columns, lines, blocks, tables,
//! lists, quotes, footnotes, captions, de-hyphenation, Markdown and JSON emission) and
//! through the pure helpers of the PDFium-side commands (figures, decorative images,
//! table of contents). It checks that nothing panics and that no case takes long.
//!
//! Why not `cargo-fuzz`: it needs a nightly toolchain and libFuzzer, neither of which is
//! on the Windows dev box, and its targets would not run in `cargo test`. This fuzzer
//! uses a fixed-seed generator, so every run tests the same cases and a failure prints
//! the seed of the case that reproduces it:
//!
//! ```sh
//! PDFSIFT_FUZZ_SEED=1234 cargo test fuzz_      # replay one case
//! PDFSIFT_FUZZ_CASES=50000 cargo test --release fuzz_   # longer run
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::decorative;
use crate::figures::{self, Content, DrawKind, Drawing};
use crate::json;
use crate::layout::frame::{self, Direction, Frame};
use crate::layout::group::{PagePrimitives, layout_document};
use crate::layout::{Artifact, Char, CharKind, CharSource, Figure, Page, Rect, Style, TagCell};
use crate::links::Link;
use crate::markdown::{self, FigureLabels, HeadingSource, Image, Options, OutlineEntry, ScanNote};
use crate::toc;

// ---------------------------------------------------------------- generator

/// SplitMix64: tiny, good enough for test inputs, and the same on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Uniform in `0..n` (0 when `n` is 0).
    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
    fn chance(&mut self, p: f64) -> bool {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64 <= p
    }
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        let u = (self.next() >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * u
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// Values extraction can hand over (finite, but of any sign and magnitude).
const WILD_FINITE: &[f32] = &[
    0.0,
    -0.0,
    -1.0,
    -5000.0,
    1e-30,
    f32::MIN_POSITIVE,
    1e7,
    1e30,
    -1e30,
    f32::MAX,
    f32::MIN,
    0.01,
];
/// Values extraction filters out, fed anyway to check the stages do not rely on it.
const NON_FINITE: &[f32] = &[f32::NAN, f32::INFINITY, f32::NEG_INFINITY];

const TOKENS: &[&str] = &[
    "the",
    "word",
    "Lorem",
    "ipsum",
    "dolor",
    "segunda",
    "feira",
    "Introdução",
    "e",
    "a",
    "•",
    "–",
    "-",
    "*",
    "1.",
    "2)",
    "a)",
    "iv.",
    "(3)",
    "**",
    "_",
    "#",
    "##",
    ">",
    "|",
    "`",
    "```",
    "<b>",
    "[1]",
    "[^1]",
    "¹",
    "²",
    "Figure",
    "Fig.",
    "Table",
    "Tabela",
    "1:",
    "2.",
    "http://x.y/z",
    "https://a.b/c-",
    "javascript:alert(1)",
    "mailto:a@b",
    "مرحبا",
    "שלום",
    "中文字符",
    "日本語のテキスト",
    "한국어",
    "e\u{301}",
    "\u{301}\u{302}\u{303}",
    "\u{200B}",
    "\u{FEFF}",
    "\u{AD}",
    "\u{2}",
    "\u{FB01}",
    "\u{FB03}",
    "\u{FFFD}",
    "\u{FFFE}",
    "😀",
    "\u{10FFFF}",
    "Ⅳ",
    "…",
    "—",
    "§",
    "1/3",
    "12",
    "iii",
    "\t",
    "\u{0}",
    "\u{85}",
    "\u{2028}",
    "\u{202E}",
    "ـــ",
    "x\u{0}y",
    "\\",
    "!",
    "[",
    "]",
    "(",
    ")",
    "&amp;",
    "<!--",
    "-->",
    "$",
    "~~",
    "+",
    "=",
    ":",
    ";",
    "\"",
    "'",
];

const FONTS: &[&str] = &[
    "Times-Roman",
    "Times-Bold",
    "LMRoman10-Italic",
    "Courier",
    "DejaVuSansMono",
    "Arial-BoldItalicMT",
    "",
    "NotoSansCJK",
];

const SIZES: &[f32] = &[10.0, 10.0, 10.0, 9.0, 12.0, 14.4, 20.0, 6.0, 7.0];

/// How hostile the numbers of a case are.
#[derive(Clone, Copy)]
struct Hostility {
    /// Chance that one float field of a char is replaced by a wild value.
    wild: f64,
    /// Wild values may be non-finite (outside extraction's contract).
    non_finite: bool,
}

impl Hostility {
    fn float(&self, rng: &mut Rng, v: f32) -> f32 {
        if !rng.chance(self.wild) {
            return v;
        }
        if self.non_finite && rng.chance(0.3) {
            *rng.pick(NON_FINITE)
        } else {
            *rng.pick(WILD_FINITE)
        }
    }
}

struct Gen<'a> {
    rng: &'a mut Rng,
    h: Hostility,
    chars: Vec<Char>,
    /// MCID counter, so tag signals group chars like a real structure tree does.
    mcid: i32,
    /// Direction of the glyphs being laid out (turned text, achado 037).
    dir: Direction,
}

impl Gen<'_> {
    fn style(&mut self, font: &str) -> Style {
        Style {
            bold: font.contains("Bold") || self.rng.chance(0.05),
            italic: font.contains("Italic") || self.rng.chance(0.05),
            mono: font.contains("Mono") || font == "Courier",
        }
    }

    fn source(&mut self, tag: &Tag) -> CharSource {
        let r = &mut *self.rng;
        let mut s = CharSource::default();
        if r.chance(0.5) {
            s.object = Some(r.below(5000) as u32);
        }
        if tag.mcid.is_some() || r.chance(0.02) {
            s.mcid = tag.mcid.or(Some(r.below(100) as i32 - 2));
        }
        s.struct_heading = tag.heading;
        s.struct_quote = tag.quote;
        s.struct_note = tag.note;
        s.struct_cell = tag.cell;
        if r.chance(0.02) {
            s.actual_text = Some((*r.pick(&["-", "\u{AD}", "", "fi", "\u{A0}", "ab"])).into());
        }
        if r.chance(0.02) {
            s.struct_actual_text = Some((*r.pick(&["\u{AD}", "", "x"])).into());
        }
        if r.chance(0.02) {
            s.hidden_text_before = Some((*r.pick(&["\u{AD}", "-", ""])).into());
        }
        if tag.artifact || r.chance(0.01) {
            s.artifact = Some(Artifact {
                subtype: None,
                has_params: r.chance(0.5),
                pagination: r.chance(0.7),
            });
        }
        s.figure = tag.figure;
        s.invisible = tag.invisible || r.chance(0.005);
        s
    }

    /// Lays out `text` from (x, baseline) with `size`, one char per scalar, and returns
    /// the x after the last char.
    fn run(&mut self, text: &str, x: f32, base: f32, size: f32, font: &str, tag: &Tag) -> f32 {
        let style = self.style(font);
        let mut x = x;
        for ch in text.chars() {
            let wide = matches!(ch, '\u{3000}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}');
            let adv = if wide { size } else { 0.5 * size };
            let (ch, kind) = match ch {
                '\u{2}' => ('-', CharKind::LineEndHyphen),
                '\u{AD}' => (ch, CharKind::SoftHyphen),
                '-' if self.rng.chance(0.2) => ('-', CharKind::LineEndHyphen),
                _ => (ch, CharKind::Text),
            };
            let h = self.h;
            let left = h.float(self.rng, x);
            let right = h.float(self.rng, x + adv);
            let top = h.float(self.rng, base - 0.8 * size);
            let bottom = h.float(self.rng, base + 0.2 * size);
            let ink = if self.rng.chance(0.8) {
                let raise = if self.rng.chance(0.03) {
                    0.4 * size
                } else {
                    0.0
                };
                Some(Rect::new(
                    h.float(self.rng, x + 0.05 * size),
                    h.float(self.rng, base - 0.7 * size - raise),
                    h.float(self.rng, x + adv - 0.05 * size),
                    h.float(self.rng, base - raise),
                ))
            } else {
                None
            };
            let c = Char {
                ch,
                bbox: Rect::new(left, top, right, bottom),
                ink,
                baseline: h.float(self.rng, base),
                size: h.float(self.rng, size),
                font: font.to_string(),
                style,
                generated: false,
                kind,
                source: self.source(tag),
                direction: if self.rng.chance(0.01) {
                    *self.rng.pick(&frame::DIRECTIONS)
                } else {
                    self.dir
                },
            };
            self.chars.push(c);
            x += adv;
        }
        x
    }

    /// A PDFium-generated space (degenerate box at the next char's origin).
    fn space(&mut self, x: f32, base: f32, size: f32) {
        let ch = if self.rng.chance(0.05) { '\r' } else { ' ' };
        self.chars.push(Char {
            ch,
            bbox: Rect::new(x, base - 0.8 * size, x, base + 0.2 * size),
            ink: None,
            baseline: base,
            size,
            font: String::new(),
            style: Style::default(),
            generated: true,
            kind: CharKind::Text,
            source: CharSource::default(),
            direction: self.dir,
        });
    }

    fn line(&mut self, words: usize, x: f32, base: f32, size: f32, font: &str, tag: &Tag) {
        let mut x = x;
        for i in 0..words {
            if i > 0 {
                self.space(x, base, size);
                x += self.rng.f(0.2, 1.2) * size;
            }
            let t = *self.rng.pick(TOKENS);
            x = self.run(t, x, base, size, font, tag);
        }
        if self.rng.chance(0.1) {
            self.run("\u{2}", x, base, size, font, tag);
        }
    }

    fn tag(&mut self) -> Tag {
        let r = &mut *self.rng;
        let mut t = Tag::default();
        if r.chance(0.3) {
            self.mcid += 1;
            t.mcid = Some(self.mcid);
            if r.chance(0.2) {
                t.heading = Some(r.below(9) as u8);
            }
            if r.chance(0.1) {
                t.quote = r.below(4) as u8;
            }
            t.note = r.chance(0.05);
        }
        t.artifact = r.chance(0.03);
        t.invisible = r.chance(0.01);
        t
    }
}

#[derive(Clone, Copy, Default)]
struct Tag {
    mcid: Option<i32>,
    heading: Option<u8>,
    quote: u8,
    note: bool,
    cell: Option<TagCell>,
    artifact: bool,
    figure: Option<Figure>,
    invisible: bool,
}

/// One page's primitives: a mix of scenarios on one sheet.
fn gen_page(rng: &mut Rng, h: Hostility, index: usize, pages: usize) -> PagePrimitives {
    let (width, height) = if rng.chance(0.05) {
        (*rng.pick(WILD_FINITE), *rng.pick(WILD_FINITE))
    } else {
        (612.0, 792.0)
    };
    let mut g = Gen {
        rng,
        h,
        chars: Vec::new(),
        mcid: 0,
        dir: Direction::Upright,
    };
    let scenarios = 1 + g.rng.below(3);
    for _ in 0..scenarios {
        // Turned text: a side stamp, rotated headers, a page drawn sideways.
        g.dir = if g.rng.chance(0.15) {
            *g.rng.pick(&frame::DIRECTIONS)
        } else {
            Direction::Upright
        };
        match g.rng.below(10) {
            0 => {} // empty
            1 | 2 => {
                let cols = 1 + g.rng.below(2);
                prose(&mut g, cols)
            }
            3 => grid(&mut g),
            4 => {
                // Thousands of chars on the same spot (overprinted text, fake bold).
                let n = 1 + g.rng.below(3000);
                let t = Tag::default();
                for _ in 0..n {
                    g.run("a", 100.0, 100.0, 10.0, "Times-Roman", &t);
                }
            }
            5 => {
                // Random chars anywhere on (and off) the page.
                let n = g.rng.below(400);
                for _ in 0..n {
                    let x = g.rng.f(-50.0, 700.0);
                    let y = g.rng.f(-50.0, 850.0);
                    let size = *g.rng.pick(SIZES) * g.rng.f(0.1, 3.0);
                    let t = g.tag();
                    let tok = *g.rng.pick(TOKENS);
                    let font = *g.rng.pick(FONTS);
                    g.run(tok, x, y, size, font, &t);
                }
            }
            6 => furniture(&mut g, index, pages),
            7 => footnotes(&mut g),
            8 => {
                // A figure: labels inside a small form XObject.
                let rect = Rect::new(100.0, 300.0, 300.0, 450.0);
                let t = Tag {
                    figure: Some(Figure { object: 3, rect }),
                    ..Tag::default()
                };
                for i in 0..g.rng.below(30) {
                    let x = g.rng.f(90.0, 310.0);
                    let y = 310.0 + 5.0 * i as f32;
                    g.run("lbl", x, y, 6.0, "Arial", &t);
                }
            }
            _ => {
                // Few chars, all fields wild.
                let wild = Hostility {
                    wild: 1.0,
                    non_finite: h.non_finite,
                };
                let saved = g.h;
                g.h = wild;
                let t = Tag::default();
                for _ in 0..g.rng.below(20) {
                    let tok = *g.rng.pick(TOKENS);
                    g.run(tok, 10.0, 10.0, 10.0, "Times-Roman", &t);
                }
                g.h = saved;
            }
        }
    }
    let n_marks = g.rng.below(4);
    let path_marks = (0..n_marks)
        .map(|_| {
            let x = g.rng.f(40.0, 80.0);
            let y = g.rng.f(50.0, 700.0);
            Rect::new(x, y, x + 3.0, y + 3.0)
        })
        .collect();
    let n_rules = g.rng.below(5);
    let rules = (0..n_rules)
        .map(|_| {
            let y = g.rng.f(50.0, 750.0);
            let l = g.rng.f(0.0, 300.0);
            let r = g.rng.f(300.0, 612.0);
            let l = g.h.float(g.rng, l);
            let r = g.h.float(g.rng, r);
            Rect::new(l, y, r, y + 0.5)
        })
        .collect();
    let frame = match g.rng.below(10) {
        0 => None,
        1 => Some(Frame::new(
            *g.rng.pick(WILD_FINITE),
            *g.rng.pick(WILD_FINITE),
            *g.rng.pick(WILD_FINITE),
            *g.rng.pick(WILD_FINITE),
            *g.rng.pick(&[0, 90, 180, 270, 45, -90, i32::MIN, i32::MAX]),
        )),
        2 => Some(Frame::new(f32::NAN, 0.0, 612.0, 792.0, 90)),
        _ => Some(Frame::new(
            0.0,
            0.0,
            width,
            height,
            *g.rng.pick(&[0, 0, 90, 180, 270]),
        )),
    };
    PagePrimitives {
        width,
        height,
        frame,
        chars: g.chars,
        path_marks,
        rules,
        tag_cells: Vec::new(),
    }
}

/// Paragraphs, headings, list items and code in `cols` columns.
fn prose(g: &mut Gen, cols: usize) {
    let col_w = 500.0 / cols as f32;
    for c in 0..cols {
        let left = 56.0 + c as f32 * (col_w + 12.0);
        let mut base = 72.0;
        let nblocks = g.rng.below(12);
        for _ in 0..nblocks {
            let kind = g.rng.below(6);
            let (size, font) = match kind {
                0 => (*g.rng.pick(&[14.4, 20.0, 10.0]), "Times-Bold"),
                4 => (9.0, "DejaVuSansMono"),
                _ => (
                    10.0,
                    *g.rng
                        .pick(&["Times-Roman", "Times-Roman", "LMRoman10-Italic"]),
                ),
            };
            let t = g.tag();
            let lines = if kind == 0 { 1 } else { 1 + g.rng.below(6) };
            for l in 0..lines {
                let mut x = left;
                if kind == 1 && l == 0 {
                    let m = *g.rng.pick(&["•", "–", "1.", "2.", "a)", "(i)", "*"]);
                    g.run(m, left, base, size, font, &t);
                    x = left + 1.5 * size;
                } else if kind == 1 {
                    x = left + 1.5 * size;
                } else if kind == 3 {
                    x = left + 3.0 * size; // quote
                }
                let words = (col_w / (3.5 * size)) as usize;
                let words = 1 + g.rng.below(words.max(1));
                g.line(words, x, base, size, font, &t);
                base += 1.2 * size;
            }
            base += g.rng.f(0.0, 1.5) * size;
            if base > 760.0 {
                break;
            }
        }
    }
}

/// A table: words at fixed column xs, rows at a fixed pitch, maybe tagged.
fn grid(g: &mut Gen) {
    let rows = 1 + g.rng.below(12);
    let cols = 1 + g.rng.below(7);
    let tagged = g.rng.chance(0.5);
    let table = g.rng.below(3) as u32;
    let top = g.rng.f(60.0, 500.0);
    let pitch = g.rng.f(8.0, 20.0);
    for r in 0..rows {
        for c in 0..cols {
            if g.rng.chance(0.1) {
                continue; // empty cell
            }
            let mut t = Tag::default();
            if tagged {
                g.mcid += 1;
                t.mcid = Some(g.mcid);
                t.cell = Some(TagCell {
                    table,
                    row: r as u32,
                    cell: c as u32,
                    col_span: if g.rng.chance(0.1) {
                        1 + g.rng.below(1000) as u32
                    } else {
                        1
                    },
                    row_span: if g.rng.chance(0.1) {
                        1 + g.rng.below(1000) as u32
                    } else {
                        1
                    },
                    header: r == 0 || g.rng.chance(0.05),
                });
            }
            let x = 60.0 + c as f32 * g.rng.f(40.0, 90.0);
            let tok = *g.rng.pick(TOKENS);
            let font = if r == 0 { "Times-Bold" } else { "Times-Roman" };
            g.run(tok, x, top + r as f32 * pitch, 9.0, font, &t);
        }
    }
}

/// Running header, footer and page number.
fn furniture(g: &mut Gen, index: usize, pages: usize) {
    let t = g.tag();
    g.run("Running title", 200.0, 40.0, 9.0, "Times-Italic", &t);
    let n = format!("{}", index + 1);
    g.run(&n, 300.0, 760.0, 9.0, "Times-Roman", &t);
    if g.rng.chance(0.5) {
        let s = format!("{}/{}", index + 1, pages);
        g.run(&s, 500.0, 760.0, 9.0, "Times-Roman", &t);
    }
}

/// Superscript calls in the text and small definitions at the bottom.
fn footnotes(g: &mut Gen) {
    let t = Tag::default();
    let n = 1 + g.rng.below(5);
    for i in 0..n {
        let base = 100.0 + 12.0 * i as f32;
        let x = g.run("text", 60.0, base, 10.0, "Times-Roman", &t);
        let num = format!("{}", 1 + g.rng.below(3));
        g.run(&num, x, base - 3.5, 6.0, "Times-Roman", &t);
        let tn = g.tag();
        let fb = 700.0 + 9.0 * i as f32;
        g.run(&num, 60.0, fb - 2.0, 5.0, "Times-Roman", &tn);
        let words = 1 + g.rng.below(8);
        g.line(words, 66.0, fb, 8.0, "Times-Roman", &tn);
    }
}

fn wild_rect(rng: &mut Rng, h: Hostility) -> Rect {
    let x = rng.f(0.0, 600.0);
    let y = rng.f(0.0, 780.0);
    let w = rng.f(0.0, 300.0);
    let hh = rng.f(0.0, 300.0);
    Rect::new(
        h.float(rng, x),
        h.float(rng, y),
        h.float(rng, x + w),
        h.float(rng, y + hh),
    )
}

/// Options and outline as the PDFium side could fill them, after layout (figure label
/// blocks must index real blocks: [`crate::figures`] produces them from the page).
fn gen_options(rng: &mut Rng, h: Hostility, pages: &[Page]) -> (Options, Vec<OutlineEntry>) {
    let n = pages.len();
    let mut o = Options {
        source_name: (*rng.pick(&["doc.pdf", "", "a b (c).pdf", "*x*.pdf", "-->.pdf"])).into(),
        page_markers: rng.chance(0.7),
        heading_source: *rng.pick(&[
            HeadingSource::Auto,
            HeadingSource::Outline,
            HeadingSource::Tags,
            HeadingSource::Typography,
        ]),
        lang: rng
            .chance(0.5)
            .then(|| (*rng.pick(&["en-US", "pt-BR", "", "x"])).into()),
        ..Options::default()
    };
    if rng.chance(0.3) {
        let k = rng.below(n + 2);
        o.pages = Some((0..k).map(|_| rng.below(n + 3)).collect::<BTreeSet<_>>());
    }
    for _ in 0..rng.below(6) {
        o.images.push(Image {
            page: rng.below(n + 2),
            rect: wild_rect(rng, h),
            dest: rng
                .chance(0.7)
                .then(|| (*rng.pick(&["p001-01.png", "a b/(c).png", "", "x>y"])).into()),
            alt: (*rng.pick(TOKENS)).into(),
        });
    }
    if rng.chance(0.3) {
        o.images_dir = Some("assets/".into());
    }
    for p in pages {
        if rng.chance(0.1) {
            let note = match rng.below(3) {
                0 => ScanNote::NotScanned,
                1 => ScanNote::Scanned {
                    image: rng.chance(0.5).then(|| "p.png".into()),
                },
                _ => ScanNote::OcrLayer,
            };
            o.scans.insert(p.number, note);
        }
        if !p.blocks.is_empty() && rng.chance(0.1) {
            let k = 1 + rng.below(p.blocks.len().min(4));
            let blocks: BTreeSet<usize> = (0..k).map(|_| rng.below(p.blocks.len())).collect();
            let rect = wild_rect(rng, h);
            o.figures.push(FigureLabels {
                page: p.number,
                rect,
                blocks: blocks.into_iter().collect(),
                rendered: rng.chance(0.5),
            });
            if rng.chance(0.7) {
                o.images.push(Image {
                    page: p.number,
                    rect,
                    dest: Some("f.png".into()),
                    alt: String::new(),
                });
            }
        }
    }
    for _ in 0..rng.below(5) {
        o.links.push(Link {
            page: rng.below(n + 2),
            rect: wild_rect(rng, h),
            uri: (*rng.pick(&[
                "https://a.b/(c)",
                "javascript:x",
                "",
                "http://[x]",
                "mailto:a",
            ]))
            .into(),
        });
    }
    // Outline: titles taken from the text when possible, so they match blocks.
    let mut outline = Vec::new();
    for _ in 0..rng.below(8) {
        let page = rng.below(n + 3);
        let title = pages
            .iter()
            .find(|p| p.number == page)
            .and_then(|p| p.blocks.get(rng.below(p.blocks.len().max(1))))
            .and_then(|b| b.lines.first())
            .map(|l| l.text())
            .unwrap_or_else(|| (*rng.pick(TOKENS)).into());
        outline.push(OutlineEntry {
            title,
            level: *rng.pick(&[0, 1, 1, 2, 3, 6, 7, 100, usize::MAX]),
            page,
        });
    }
    (o, outline)
}

fn gen_drawings(rng: &mut Rng, h: Hostility) -> (Vec<Drawing>, figures::FigureTags) {
    let mut ds = Vec::new();
    for i in 0..rng.below(12) {
        ds.push(Drawing {
            index: i,
            kind: *rng.pick(&[
                DrawKind::Path,
                DrawKind::Image,
                DrawKind::Text,
                DrawKind::Form,
                DrawKind::Other,
            ]),
            rect: wild_rect(rng, h),
            content: Content {
                images: rng.below(3),
                paths: rng.below(40),
                texts: rng.below(10),
            },
            mcids: (0..rng.below(3)).map(|_| rng.below(20) as i32).collect(),
            artifact: rng.chance(0.1),
        });
    }
    let mut tags = BTreeMap::new();
    for _ in 0..rng.below(4) {
        tags.insert(
            rng.below(20) as i32,
            (rng.below(3), rng.chance(0.5).then(|| "alt".to_string())),
        );
    }
    (ds, tags)
}

/// One case: generates, runs every stage, returns the size of what it produced (so the
/// work is not optimised away and the case is visibly exercised).
fn run_case(seed: u64) -> usize {
    let mut rng = Rng(seed);
    let h = Hostility {
        wild: *rng.pick(&[0.0, 0.0, 0.001, 0.02, 0.3]),
        non_finite: rng.chance(0.3),
    };
    let npages = *rng.pick(&[0, 1, 1, 1, 2, 3, 5]);
    let prims: Vec<PagePrimitives> = (0..npages)
        .map(|i| gen_page(&mut rng, h, i, npages))
        .collect();
    let pages = layout_document(prims);
    let (opts, outline) = gen_options(&mut rng, h, &pages);
    let mut out = 0;
    let md = markdown::render(&pages, &outline, &opts);
    out += md.markdown.len();
    let doc = json::document(&pages, &outline, &opts);
    out += json::to_string(&doc).len();

    // Pure helpers of the PDFium-side stages.
    for p in &pages {
        let (ds, tags) = gen_drawings(&mut rng, h);
        out += figures::detect(p, &ds, &tags).len();
        let r = wild_rect(&mut rng, h);
        out += usize::from(figures::render_geometry((p.width, p.height), &r).is_some());
        out += markdown::place_images(p, &[r]).len();
    }
    let texts: Vec<decorative::PageText> = pages
        .iter()
        .map(|p| decorative::page_text(p, rng.chance(0.9)))
        .collect();
    let occs: Vec<decorative::Occurrence> = (0..rng.below(6))
        .map(|_| decorative::Occurrence {
            page: rng.below(texts.len() + 1),
            rect: wild_rect(&mut rng, h),
            key: (rng.below(3), rng.next() % 3, 1, 1),
            pixels: (rng.below(5000) as u32, rng.below(5000) as u32),
            artifact: rng.chance(0.2),
            alt: rng.chance(0.2),
        })
        .collect();
    out += decorative::classify(&occs, &texts, *rng.pick(&[10.0, 0.0, f32::NAN, -1.0])).len();
    // Display frame helpers (achado 037) with wild boxes, rotations and matrices.
    for _ in 0..4 {
        let v =
            |r: &mut Rng| *r.pick(&[0.0, 1.0, -1.0, 0.5, 612.0, 1e30, -1e30, f32::MAX, f32::NAN]);
        let (l, b, r, t) = (v(&mut rng), v(&mut rng), v(&mut rng), v(&mut rng));
        let fr = Frame::new(l, b, r, t, rng.next() as i32);
        let fr = fr.turned(*rng.pick(&[0u16, 90, 180, 270, 359]));
        let (a, b, c, d) = (v(&mut rng), v(&mut rng), v(&mut rng), v(&mut rng));
        let (x, y) = fr.point(a, b);
        out += usize::from(fr.contains(x, y, c));
        out += fr.rect(a, b, c, d).width().is_finite() as usize;
        out += frame::direction(&fr, a, b) as usize;
        out += frame::across_scale(a, b, c, d).is_nan() as usize;
        let counts = [0; 5].map(|_: usize| rng.below(usize::MAX / 8));
        out += frame::page_turn(&counts) as usize;
    }
    let t = toc::build(toc::Source::Outline, npages, &md.headings);
    out += toc::text(&t).len();
    out
}

// ---------------------------------------------------------------- driver

/// Cases per `cargo test` run (debug build: about ten seconds on the dev box; 1500
/// cases took 53 s).
const DEFAULT_CASES: u64 = 300;
/// A case slower than this is a hang or a blow-up (debug build; the slowest seen case
/// takes well under a second).
const CASE_TIMEOUT: Duration = Duration::from_secs(20);

fn env_u64(key: &str) -> Option<u64> {
    std::env::var(key).ok().and_then(|v| v.parse().ok())
}

/// Runs a case on its own thread, so a panic is reported with its seed and a hang ends
/// the test instead of blocking it.
fn check(seed: u64) -> Duration {
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(move || {
            let r = catch_unwind(AssertUnwindSafe(|| run_case(seed)));
            let _ = tx.send(r.is_ok());
        })
        .expect("spawning a test thread");
    match rx.recv_timeout(CASE_TIMEOUT) {
        Ok(true) => start.elapsed(),
        Ok(false) => panic!("fuzz case panicked; replay with PDFSIFT_FUZZ_SEED={seed}"),
        Err(_) => {
            panic!("fuzz case took over {CASE_TIMEOUT:?}; replay with PDFSIFT_FUZZ_SEED={seed}")
        }
    }
}

#[test]
fn fuzz_pure_stages() {
    if let Some(seed) = env_u64("PDFSIFT_FUZZ_SEED") {
        check(seed);
        return;
    }
    let cases = env_u64("PDFSIFT_FUZZ_CASES").unwrap_or(DEFAULT_CASES);
    let mut slowest = (Duration::ZERO, 0);
    for i in 0..cases {
        // Seeds are spread out so neighbouring cases share no generator state.
        let seed = i.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0x5EED;
        let d = check(seed);
        if d > slowest.0 {
            slowest = (d, seed);
        }
    }
    eprintln!(
        "fuzz: {cases} cases, slowest {:?} (seed {})",
        slowest.0, slowest.1
    );
}

#[test]
#[ignore]
fn probe_file() {
    use crate::layout::{columns, extract, group};
    let Ok(path) = std::env::var("PDFSIFT_PROBE") else {
        return;
    };
    let pdfium = crate::engine::load().unwrap();
    let opened = crate::engine::open(pdfium, std::path::Path::new(&path), None).unwrap();
    let (doc, raw) = (&opened.doc, &opened.raw);
    for (i, page) in doc.pages().iter().enumerate() {
        let s = Instant::now();
        let rp = raw.as_ref().and_then(|r| r.page(i as _));
        let (fr, chars) = extract::page_text(&page, rp.as_ref());
        let rules = extract::page_rules(&page, &fr);
        eprintln!(
            "p{i} extract {:?} chars={} rules={}",
            s.elapsed(),
            chars.len(),
            rules.len()
        );
        let s = Instant::now();
        let (ws, _) = group::words_with_hints(&chars);
        eprintln!("p{i} words {:?} n={}", s.elapsed(), ws.len());
        let s = Instant::now();
        let split = columns::split(ws, &rules);
        eprintln!("p{i} columns {:?} regions={}", s.elapsed(), split.len());
        for (region, ws) in split {
            let s = Instant::now();
            let ls = group::lines_in(ws, Some((region.rect.left, region.rect.right)));
            eprintln!("p{i} lines {:?} n={}", s.elapsed(), ls.len());
            let s = Instant::now();
            let bs = group::blocks(ls);
            eprintln!("p{i} blocks {:?} n={}", s.elapsed(), bs.len());
        }
    }
    let s = Instant::now();
    let pages = crate::layout::analyze_document(doc, raw.as_ref());
    eprintln!("analyze {:?}", s.elapsed());
    let s = Instant::now();
    let md = markdown::render(&pages, &[], &Options::default());
    eprintln!("render {:?} {}", s.elapsed(), md.markdown.len());
}
