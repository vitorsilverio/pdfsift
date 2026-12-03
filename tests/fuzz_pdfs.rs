//! Fuzzing of the whole binary with hostile PDFs (achado 035): corpus PDFs with mutated
//! bytes, and PDFs written here whose uncompressed content streams, page trees, outlines,
//! structure trees, images and annotations take extreme or broken values. Each case runs
//! one `pdfsift` command in a child process, so a hang is killed by a timeout and a crash
//! inside PDFium (which no Rust code can catch) is reported with the case's seed instead
//! of taking the test runner down.
//!
//! A case fails when the process panics, dies without an exit code, exits with a code
//! decision 0007 does not list for the command, prints a stderr line that is neither
//! `warning:` nor `error:` (Markdown commands), or outlives [`TIMEOUT`]. The PDF of a
//! failing case is kept under the target directory.
//!
//! ```sh
//! PDFSIFT_FUZZ_PDF_SEED=1234 cargo test --test fuzz_pdfs        # replay one case
//! PDFSIFT_FUZZ_PDF_CASES=2000 cargo test --release --test fuzz_pdfs
//! ```
//!
//! Needs PDFium (see `PDFSIFT_PDFIUM`); skipped with a message when it is not found.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------- generator

/// SplitMix64, as in `src/fuzz.rs`: fixed seeds, the same cases on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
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
    fn f(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * ((self.next() >> 11) as f64 / (1u64 << 53) as f64)
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

/// Numbers that break naive geometry: zero, negative, tiny, beyond f32, near i32 limits.
const WILD: &[&str] = &[
    "0",
    "-0",
    "-1",
    "1e-30",
    "0.0000001",
    "99999",
    "-99999",
    "1e30",
    "-1e30",
    "3.4e38",
    "1e39",
    "2147483647",
    "2147483648",
    "-2147483649",
    "4294967296",
    "18446744073709551616",
    ".",
    "-.",
    "1..2",
    "nan",
];

fn num(rng: &mut Rng, lo: f64, hi: f64, wild: f64) -> String {
    if rng.chance(wild) {
        (*rng.pick(WILD)).to_string()
    } else {
        format!("{:.2}", rng.f(lo, hi))
    }
}

/// Text string operands: plain, escaped, octal, unbalanced, UTF-16 BOM, control bytes.
fn text(rng: &mut Rng) -> Vec<u8> {
    let parts: &[&[u8]] = &[
        b"(Hello world)",
        b"(1. First item)",
        b"(\\225 bullet)",
        b"(\\(paren\\) and \\\\ back)",
        b"(seg-)",
        b"(\\000\\001\\002\\377)",
        b"(\xfe\xff\x00A\x00B)",
        b"(\xfe\xff\xd8\x00)",
        b"<48656C6C6F>",
        b"<4>",
        b"<>",
        b"()",
        b"(Table 1: caption)",
        b"(| a | b |)",
        b"(# not a heading)",
        b"(unbalanced (paren)",
        b"(\r\n\t)",
    ];
    let mut s = rng.pick(parts).to_vec();
    if rng.chance(0.05) {
        // A long run: one text object with thousands of glyphs.
        s = b"(".to_vec();
        for _ in 0..rng.below(20_000) {
            s.push(b'a' + rng.below(26) as u8);
            if rng.chance(0.15) {
                s.push(b' ');
            }
        }
        s.push(b')');
    }
    s
}

/// A random content stream: text (every text-state operator), paths, marked content,
/// graphics state nesting, XObject calls.
fn content(rng: &mut Rng, wild: f64, forms: bool) -> Vec<u8> {
    let mut c = Vec::new();
    let max_ops = if rng.chance(0.1) { 3000 } else { 120 };
    let ops = 1 + rng.below(max_ops);
    let mut in_text = false;
    for _ in 0..ops {
        let op = rng.below(22);
        let line = match op {
            0 if !in_text => {
                in_text = true;
                "BT".to_string()
            }
            1 if in_text => {
                in_text = false;
                "ET".to_string()
            }
            2 => format!(
                "/{} {} Tf",
                rng.pick(&["F1", "F2", "F3", "Nope"]),
                if rng.chance(0.7) {
                    format!("{}", rng.pick(&[6, 9, 10, 10, 10, 12, 14, 20, 36]))
                } else {
                    num(rng, -50.0, 200.0, 0.8)
                }
            ),
            3 => format!(
                "{} {} Td",
                num(rng, -100.0, 600.0, wild),
                num(rng, -40.0, 40.0, wild)
            ),
            4 => format!(
                "{} {} {} {} {} {} Tm",
                num(rng, -2.0, 2.0, wild),
                num(rng, -1.0, 1.0, wild),
                num(rng, -1.0, 1.0, wild),
                num(rng, -2.0, 2.0, wild),
                num(rng, -50.0, 650.0, wild),
                num(rng, -50.0, 850.0, wild)
            ),
            5 => "T*".to_string(),
            6 => format!(
                "{} {}",
                num(rng, -5.0, 20.0, wild),
                rng.pick(&["Tc", "Tw", "TL", "Ts", "Tz"])
            ),
            7 => format!("{} Tr", rng.below(9)),
            8..=11 => format!("{} Tj", String::from_utf8_lossy(&text(rng))),
            12 => {
                let mut s = String::from("[");
                for _ in 0..rng.below(8) {
                    if rng.chance(0.5) {
                        s.push_str(&String::from_utf8_lossy(&text(rng)));
                    } else {
                        s.push_str(&num(rng, -3000.0, 3000.0, wild));
                    }
                    s.push(' ');
                }
                s.push_str("] TJ");
                s
            }
            13 => format!("{} '", String::from_utf8_lossy(&text(rng))),
            14 => format!(
                "{} {} {} {} {} {} cm",
                num(rng, -2.0, 2.0, wild),
                num(rng, -1.0, 1.0, wild),
                num(rng, -1.0, 1.0, wild),
                num(rng, -2.0, 2.0, wild),
                num(rng, -100.0, 600.0, wild),
                num(rng, -100.0, 800.0, wild)
            ),
            15 => {
                let n = if rng.chance(0.05) {
                    5000
                } else {
                    1 + rng.below(4)
                };
                let s = if rng.chance(0.5) { "q " } else { "Q " };
                s.repeat(n)
            }
            16 => format!(
                "{} {} {} {} re {}",
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild),
                num(rng, 0.0, 400.0, wild),
                if rng.chance(0.5) {
                    "0.5".into()
                } else {
                    num(rng, 0.0, 10.0, wild)
                },
                rng.pick(&["f", "S", "B", "n", "W n"])
            ),
            17 => format!(
                "{} {} m {} {} l S",
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild),
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild)
            ),
            18 => rng
                .pick(&[
                    "/P <</MCID 0>> BDC",
                    "/Span <</MCID 1>> BDC",
                    "/Span <</ActualText (\\376\\377\\000\\255)>> BDC",
                    "/Span <</ActualText (-)>> BDC",
                    "/Span <</ActualText <FEFF00A0>>> BDC",
                    "/Artifact <</Type /Pagination /Subtype /Footer>> BDC",
                    "/Artifact BMC",
                    "/H1 <</MCID 2>> BDC",
                    "/TD <</MCID 3>> BDC",
                    "/P <</MCID -1>> BDC",
                    "/P <</MCID 2147483647>> BDC",
                    "/X /Missing BDC",
                ])
                .to_string(),
            19 => "EMC".to_string(),
            20 if forms => rng
                .pick(&["/X1 Do", "/X2 Do", "/Im1 Do", "/Im2 Do", "/Nope Do"])
                .to_string(),
            _ => format!(
                "{} {} {} rg",
                num(rng, 0.0, 1.0, wild),
                num(rng, 0.0, 1.0, wild),
                num(rng, 0.0, 1.0, wild)
            ),
        };
        c.extend(line.as_bytes());
        c.push(b'\n');
    }
    if in_text && rng.chance(0.8) {
        c.extend(b"ET\n");
    }
    c
}

fn stream(dict: &str, data: &[u8]) -> Vec<u8> {
    let mut o = format!("<< {dict} /Length {} >>\nstream\n", data.len()).into_bytes();
    o.extend(data);
    o.extend(b"\nendstream");
    o
}

/// Objects numbered from 1, xref with exact offsets (or a broken one).
fn assemble(rng: &mut Rng, objs: &[Vec<u8>], trailer: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for off in offsets {
        let off = if rng.chance(0.01) {
            rng.below(xref)
        } else {
            off
        };
        out.extend(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R {trailer} >>\nstartxref\n{}\n%%EOF\n",
            objs.len() + 1,
            if rng.chance(0.03) {
                rng.below(xref)
            } else {
                xref
            }
        )
        .as_bytes(),
    );
    out
}

/// A whole hostile PDF. Fixed objects: 1 catalog, 2 page tree, 3 Helvetica, 4 a Type3
/// font, 5 form X1 (may draw itself), 6 form X2, 7 image Im1, 8 image Im2, 9 outline
/// root, 10..12 outline items, 13 structure tree root, 14..16 structure elements; pages
/// and contents follow from 17.
fn synthetic(rng: &mut Rng) -> Vec<u8> {
    let wild = *rng.pick(&[0.0, 0.02, 0.1, 0.5]);
    let npages = *rng.pick(&[0usize, 1, 1, 1, 2, 3, 8]);
    let first_page = 17;
    let kids: Vec<String> = (0..npages)
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect();
    let count = if rng.chance(0.05) {
        num(rng, 0.0, 10.0, 1.0)
    } else {
        npages.to_string()
    };
    let mut kids_s = kids.join(" ");
    if rng.chance(0.03) {
        kids_s.push_str(" 2 0 R"); // the page tree contains itself
    }
    let mut objs: Vec<Vec<u8>> = Vec::new();
    // 1 catalog
    let mut cat = String::from("<< /Type /Catalog /Pages 2 0 R");
    if rng.chance(0.5) {
        cat.push_str(" /Outlines 9 0 R");
    }
    if rng.chance(0.5) {
        cat.push_str(" /StructTreeRoot 13 0 R /MarkInfo << /Marked true >>");
    }
    if rng.chance(0.3) {
        let lang = *rng.pick(&[
            " /Lang (en-US)",
            " /Lang ()",
            " /Lang 5",
            " /Lang (\\377\\376)",
        ]);
        cat.push_str(lang);
    }
    cat.push_str(" >>");
    objs.push(cat.into_bytes());
    // 2 page tree
    objs.push(format!("<< /Type /Pages /Kids [{kids_s}] /Count {count} >>").into_bytes());
    // 3 Helvetica, 4 Type3
    objs.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_vec());
    let t3 = format!(
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 {} {}] /FontMatrix [{} 0 0 {} 0 0] \
         /CharProcs << /a 6 0 R >> /Encoding << /Differences [97 /a] >> /FirstChar 97 \
         /LastChar 97 /Widths [{}] /Resources << >> >>",
        num(rng, 0.0, 1000.0, wild),
        num(rng, 0.0, 1000.0, wild),
        num(rng, 0.0, 0.01, wild),
        num(rng, 0.0, 0.01, wild),
        num(rng, 0.0, 1000.0, wild),
    );
    objs.push(t3.into_bytes());
    // 5 form X1: may call itself or X2, which calls X1 (recursion PDFium must cut).
    let calls = rng.chance(0.3);
    let x1 = content(rng, wild, calls);
    objs.push(stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [{} {} {} {}] /Resources << /Font << /F1 3 0 R \
             >> /XObject << /X1 5 0 R /X2 6 0 R >> >>",
            num(rng, 0.0, 100.0, wild),
            num(rng, 0.0, 100.0, wild),
            num(rng, 100.0, 600.0, wild),
            num(rng, 100.0, 800.0, wild)
        ),
        &x1,
    ));
    let calls = rng.chance(0.5);
    let x2 = content(rng, wild, calls);
    objs.push(stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /Resources << /Font << /F1 3 0 R >> \
         /XObject << /X1 5 0 R >> >>",
        &x2,
    ));
    // 7, 8 images: declared sizes may not match the data (huge, zero, negative).
    for _ in 0..2 {
        let (w, h) = if rng.chance(0.3) {
            (num(rng, 0.0, 10.0, 1.0), num(rng, 0.0, 10.0, 1.0))
        } else {
            let w = 1 + rng.below(16);
            (w.to_string(), w.to_string())
        };
        let bpc = *rng.pick(&["8", "8", "1", "16", "0", "3"]);
        let cs = *rng.pick(&[
            "/DeviceRGB",
            "/DeviceGray",
            "/DeviceCMYK",
            "/Nope",
            "[/Indexed /DeviceRGB 1 <000000FFFFFF>]",
        ]);
        let len = rng.below(800);
        let data: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        let filter = *rng.pick(&[
            "",
            "",
            "/Filter /DCTDecode",
            "/Filter /FlateDecode",
            "/Filter /JPXDecode",
            "/Filter /CCITTFaxDecode",
            "/Filter /JBIG2Decode",
        ]);
        let smask = if rng.chance(0.2) { "/SMask 8 0 R" } else { "" };
        objs.push(stream(
            &format!(
                "/Type /XObject /Subtype /Image /Width {w} /Height {h} /BitsPerComponent {bpc} \
                 /ColorSpace {cs} {filter} {smask}"
            ),
            &data,
        ));
    }
    // 9..12 outline: titles, wild destinations, maybe cycles.
    let target = |rng: &mut Rng| -> String {
        if npages > 0 && rng.chance(0.8) {
            format!("{} 0 R", first_page + 2 * rng.below(npages))
        } else {
            (*rng.pick(&["99 0 R", "1 0 R", "null", "5"])).to_string()
        }
    };
    objs.push(b"<< /Type /Outlines /First 10 0 R /Last 12 0 R /Count 3 >>".to_vec());
    for i in 0..3 {
        let next = if i < 2 {
            format!("/Next {} 0 R", 11 + i)
        } else if rng.chance(0.3) {
            "/Next 10 0 R".into() // cycle
        } else {
            String::new()
        };
        let child = if rng.chance(0.2) {
            format!("/First {0} 0 R /Last {0} 0 R", 10 + rng.below(3))
        } else {
            String::new()
        };
        let t = target(rng);
        objs.push(
            format!(
                "<< /Title {} /Parent 9 0 R {next} {child} /Dest [{t} /XYZ {} {} 0] >>",
                String::from_utf8_lossy(&text(rng)),
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild),
            )
            .into_bytes(),
        );
    }
    // 13..16 structure tree, maybe with cycles and bad /Pg.
    objs.push(b"<< /Type /StructTreeRoot /K [14 0 R] >>".to_vec());
    let pg = |rng: &mut Rng| -> String {
        if npages > 0 {
            format!("/Pg {} 0 R", first_page + 2 * rng.below(npages))
        } else {
            String::new()
        }
    };
    let roles = [
        "Document", "Table", "TR", "TD", "TH", "H1", "P", "L", "LI", "Figure", "Span",
    ];
    for i in 0..3 {
        let role = *rng.pick(&roles);
        let kids = if i < 2 {
            let mut k = format!("{} 0 R", 15 + i);
            if rng.chance(0.2) {
                k.push_str(" 14 0 R"); // cycle back to the top
            }
            for _ in 0..rng.below(4) {
                k.push_str(&format!(" {}", rng.below(5)));
            }
            k
        } else {
            format!("{} << /Type /MCR /MCID {} >>", rng.below(4), rng.below(4))
        };
        let attrs = if rng.chance(0.5) {
            format!(
                "/A << /O /Table /ColSpan {} /RowSpan {} /Scope /Column >>",
                num(rng, 1.0, 4.0, 0.5),
                num(rng, 1.0, 4.0, 0.5)
            )
        } else {
            String::new()
        };
        let alt = if rng.chance(0.3) {
            "/Alt (an image) /ActualText (\\255)"
        } else {
            ""
        };
        objs.push(
            format!(
                "<< /Type /StructElem /S /{role} /P 13 0 R {} /K [{kids}] {attrs} {alt} >>",
                pg(rng)
            )
            .into_bytes(),
        );
    }
    // Pages and their contents.
    for _ in 0..npages {
        let mb = if rng.chance(0.8) {
            "0 0 612 792".to_string()
        } else {
            format!(
                "{} {} {} {}",
                num(rng, -100.0, 100.0, 0.5),
                num(rng, -100.0, 100.0, 0.5),
                num(rng, 0.0, 2000.0, 0.5),
                num(rng, 0.0, 2000.0, 0.5)
            )
        };
        let mut extra = String::new();
        if rng.chance(0.2) {
            extra.push_str(&format!(
                " /Rotate {}",
                rng.pick(&["90", "180", "270", "45", "-90", "1e9"])
            ));
        }
        if rng.chance(0.15) {
            extra.push_str(&format!(
                " /CropBox [{} {} {} {}]",
                num(rng, 0.0, 300.0, wild),
                num(rng, 0.0, 300.0, wild),
                num(rng, 300.0, 612.0, wild),
                num(rng, 300.0, 792.0, wild)
            ));
        }
        if rng.chance(0.2) {
            extra.push_str(&format!(
                " /Annots [<< /Type /Annot /Subtype /Link /Rect [{} {} {} {}] /A << /S /URI /URI {} >> >>]",
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild),
                num(rng, 0.0, 600.0, wild),
                num(rng, 0.0, 800.0, wild),
                rng.pick(&["(https://example.com/a_b)", "(javascript:x)", "()", "(\\000)", "5"])
            ));
        }
        let me = objs.len() + 1;
        objs.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [{mb}] /Contents {} 0 R /StructParents 0 \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 3 0 R >> /XObject << /X1 5 0 R \
                 /X2 6 0 R /Im1 7 0 R /Im2 8 0 R >> >>{extra} >>",
                me + 1
            )
            .into_bytes(),
        );
        let body = content(rng, wild, true);
        objs.push(stream("", &body));
    }
    let trailer = if rng.chance(0.05) {
        "/Encrypt 1 0 R"
    } else {
        ""
    };
    assemble(rng, &objs, trailer)
}

/// Mutates a real PDF: most corpus streams are compressed, so byte flips mostly hit
/// the object syntax, xref and stream lengths, which is where parsers break.
fn mutate(rng: &mut Rng, src: &[u8]) -> Vec<u8> {
    let mut b = src.to_vec();
    for _ in 0..1 + rng.below(4) {
        if b.is_empty() {
            break;
        }
        match rng.below(7) {
            0 => {
                // Flip a few random bytes.
                for _ in 0..1 + rng.below(16) {
                    let i = rng.below(b.len());
                    b[i] = rng.next() as u8;
                }
            }
            1 => {
                let cut = rng.below(b.len());
                b.truncate(cut);
            }
            2 => {
                // Replace a number in the object syntax with a wild one.
                let starts: Vec<usize> = (1..b.len())
                    .filter(|&i| b[i].is_ascii_digit() && matches!(b[i - 1], b' ' | b'[' | b'\n'))
                    .collect();
                if !starts.is_empty() {
                    let s = *rng.pick(&starts);
                    let mut e = s;
                    while e < b.len() && (b[e].is_ascii_digit() || b[e] == b'.') {
                        e += 1;
                    }
                    let w = rng.pick(WILD).as_bytes().to_vec();
                    b.splice(s..e, w);
                }
            }
            3 => {
                // Delete a range.
                let s = rng.below(b.len());
                let e = (s + rng.below(4096)).min(b.len());
                b.drain(s..e);
            }
            4 => {
                // Duplicate a range somewhere else.
                let s = rng.below(b.len());
                let e = (s + rng.below(4096)).min(b.len());
                let chunk = b[s..e].to_vec();
                let at = rng.below(b.len());
                b.splice(at..at, chunk);
            }
            5 => {
                // Break a keyword the parser keys on.
                let keys: &[&[u8]] = &[
                    b"endstream",
                    b"endobj",
                    b"/Length",
                    b"/Kids",
                    b"/Count",
                    b"xref",
                    b"/Filter",
                    b"/K ",
                    b"/MCID",
                ];
                let k = *rng.pick(keys);
                if let Some(p) = b.windows(k.len()).position(|w| w == k) {
                    let i = p + rng.below(k.len());
                    b[i] = b'#';
                }
            }
            _ => {
                // Zero a region (a sector of a damaged file).
                let s = rng.below(b.len());
                let e = (s + rng.below(1024)).min(b.len());
                b[s..e].fill(0);
            }
        }
    }
    b
}

// ---------------------------------------------------------------- runner

/// A run slower than this is a hang (debug build; corpus files take about half a second).
const TIMEOUT: Duration = Duration::from_secs(60);
/// Cases per `cargo test` run (each starts PDFium in a child process).
const DEFAULT_CASES: u64 = 48;
/// The children's stall watchdog (`src/watchdog.rs`), well under [`TIMEOUT`]: PDF bombs
/// that stall PDFium end with its error instead of the test's timeout.
const STALL_SECS: u64 = 10;
const WORKERS: usize = 4;

fn env_u64(key: &str) -> Option<u64> {
    std::env::var(key).ok().and_then(|v| v.parse().ok())
}

fn corpus() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated");
    let mut out = Vec::new();
    for d in std::fs::read_dir(root).into_iter().flatten().flatten() {
        for f in std::fs::read_dir(d.path().join("out"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if f.path().extension().is_some_and(|e| e == "pdf") {
                out.push(f.path());
            }
        }
    }
    // The encrypted corpus (achado 036): mutations hit the /Encrypt dictionary, the
    // keys and the encrypted strings and streams.
    let enc = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/encrypted");
    for f in std::fs::read_dir(enc).into_iter().flatten().flatten() {
        if f.path().extension().is_some_and(|e| e == "pdf") {
            out.push(f.path());
        }
    }
    out.sort();
    out
}

/// The commands a case can run, with the exit codes decision 0007 allows for them
/// (2 is never expected: no case passes `--pages`).
const COMMANDS: &[&[&str]] = &[
    &[],
    &["--json"],
    &["--no-images"],
    &["--json", "--no-images"],
    &["info"],
    &["toc"],
    &["blocks"],
    &["dump", "--marks", "--paths"],
];

struct Outcome {
    failure: Option<String>,
    elapsed: Duration,
}

fn run_one(dir: &Path, seed: u64, corpus: &[PathBuf]) -> Outcome {
    let mut rng = Rng(seed);
    let (pdf, origin) = if corpus.is_empty() || rng.chance(0.5) {
        (synthetic(&mut rng), "synthetic".to_string())
    } else {
        let src = rng.pick(corpus).clone();
        let bytes = std::fs::read(&src).unwrap_or_default();
        (
            mutate(&mut rng, &bytes),
            format!("mutated {}", src.display()),
        )
    };
    let case = dir.join(format!("case-{seed}"));
    let _ = std::fs::remove_dir_all(&case);
    std::fs::create_dir_all(&case).expect("create case dir");
    let file = case.join("in.pdf");
    std::fs::write(&file, &pdf).expect("write case");
    let cmd = *rng.pick(COMMANDS);
    let mut args: Vec<String> = Vec::new();
    let sub = matches!(cmd.first(), Some(&("info" | "toc" | "blocks" | "dump")));
    if sub {
        args.push(cmd[0].into());
        args.push(file.to_string_lossy().into_owned());
        args.extend(cmd[1..].iter().map(|s| s.to_string()));
    } else {
        args.push(file.to_string_lossy().into_owned());
        args.extend(cmd.iter().map(|s| s.to_string()));
        args.push("-o".into());
        args.push(case.join("out.md").to_string_lossy().into_owned());
    }
    // A password: right for the encrypted corpus (`usuario`), wrong, empty or odd.
    if rng.chance(0.3) {
        args.push("--password".into());
        args.push((*rng.pick(&["usuario", "dono", "", "x y", "çãõ€", "-"])).into());
    }
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(&args)
        .env("PDFSIFT_STALL_SECS", STALL_SECS.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run pdfsift");
    // stderr is read on a thread so a chatty child cannot block on a full pipe.
    let mut err_pipe = child.stderr.take().expect("piped stderr");
    let reader = std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = std::io::Read::read_to_end(&mut err_pipe, &mut s);
        String::from_utf8_lossy(&s).into_owned()
    });
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(_) => break None,
        }
    };
    let elapsed = start.elapsed();
    let stderr = reader.join().unwrap_or_default();
    let what = format!("{origin}, args {:?}", &args);
    let failure = match status {
        None => Some(format!("timed out after {TIMEOUT:?} ({what})")),
        Some(s) => match s.code() {
            None => Some(format!("killed by a signal ({what})")),
            Some(_) if stderr.contains("panicked") => Some(format!("panicked ({what}): {stderr}")),
            // The watchdog names the page when PDFium stalled loading or reading it; a
            // stall without a page is in pdfsift's own stages, which must not happen.
            Some(_) if stderr.contains("no progress for") && !stderr.contains(" on page ") => Some(
                format!("stalled in pdfsift's own stages ({what}): {stderr}"),
            ),
            Some(c) if !matches!(c, 0 | 1 | 3 | 4) => {
                Some(format!("exit code {c:#x} ({what}): {stderr}"))
            }
            Some(_) if !sub => stderr
                .lines()
                .find(|l| !(l.starts_with("warning: ") || l.starts_with("error: ")))
                .map(|l| format!("stray stderr line {l:?} ({what})")),
            Some(_) => None,
        },
    };
    if failure.is_none() {
        let _ = std::fs::remove_dir_all(&case);
    }
    Outcome { failure, elapsed }
}

fn pdfium_available(probe: &Path) -> bool {
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .arg("info")
        .arg(probe)
        .output()
        .expect("failed to run pdfsift");
    !String::from_utf8_lossy(&out.stderr).contains("PDFium library not found")
}

#[test]
fn fuzz_hostile_pdfs() {
    let corpus = corpus();
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    if !pdfium_available(corpus.first().map_or(probe.as_path(), |p| p.as_path())) {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fuzz_pdfs");
    std::fs::create_dir_all(&dir).expect("create fuzz dir");
    let corpus = Arc::new(corpus);
    let seeds: Vec<u64> = match env_u64("PDFSIFT_FUZZ_PDF_SEED") {
        Some(s) => vec![s],
        None => {
            let n = env_u64("PDFSIFT_FUZZ_PDF_CASES").unwrap_or(DEFAULT_CASES);
            (0..n)
                .map(|i| i.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 0xF0F0)
                .collect()
        }
    };
    let seeds = Arc::new(seeds);
    let next = Arc::new(AtomicU64::new(0));
    let failures = Arc::new(Mutex::new(Vec::new()));
    let slowest = Arc::new(Mutex::new((Duration::ZERO, 0u64)));
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (seeds, next, failures, slowest, corpus, dir) = (
                seeds.clone(),
                next.clone(),
                failures.clone(),
                slowest.clone(),
                corpus.clone(),
                dir.clone(),
            );
            std::thread::spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst) as usize;
                    let Some(&seed) = seeds.get(i) else { break };
                    let o = run_one(&dir, seed, &corpus);
                    if let Some(f) = o.failure {
                        failures.lock().unwrap().push(format!(
                            "seed {seed}: {f}\n  case kept in {}",
                            dir.join(format!("case-{seed}")).display()
                        ));
                    }
                    let mut s = slowest.lock().unwrap();
                    if o.elapsed > s.0 {
                        *s = (o.elapsed, seed);
                    }
                }
            })
        })
        .collect();
    for w in workers {
        w.join().expect("fuzz worker");
    }
    let s = *slowest.lock().unwrap();
    eprintln!(
        "fuzz_pdfs: {} cases, slowest {:?} (seed {})",
        seeds.len(),
        s.0,
        s.1
    );
    let failures = failures.lock().unwrap();
    assert!(
        failures.is_empty(),
        "{} failing case(s); replay one with PDFSIFT_FUZZ_PDF_SEED=<seed>:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

// ---------------------------------------------------------------- regressions

/// A PDF whose page draws form X1, which draws itself twice (PDFium expands it 2^depth
/// times), and whose outline is a cycle (/Next back to the first item).
fn bomb_pdf() -> Vec<u8> {
    let x1 = b"BT /F1 10 Tf 10 10 Td (abc) Tj ET\n/X1 Do\n/X1 Do\n";
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Outlines 7 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R \
          /Resources << /Font << /F1 5 0 R >> /XObject << /X1 6 0 R >> >> >>"
            .to_vec(),
        stream("", b"/X1 Do\n"),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 100 100] \
             /Resources << /Font << /F1 5 0 R >> /XObject << /X1 6 0 R >> >>",
            x1,
        ),
        b"<< /Type /Outlines /First 8 0 R /Last 9 0 R /Count 2 >>".to_vec(),
        b"<< /Title (One) /Parent 7 0 R /Next 9 0 R /Dest [3 0 R /Fit] >>".to_vec(),
        b"<< /Title (Two) /Parent 7 0 R /Next 8 0 R /Dest [3 0 R /Fit] >>".to_vec(),
    ];
    // Rng(0) never fires the 1 % and 3 % xref corruptions on 9 objects.
    assemble(&mut Rng(0), &objs, "")
}

#[test]
fn form_bomb_ends_with_an_actionable_error() {
    let corpus = corpus();
    let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    if !pdfium_available(corpus.first().map_or(probe.as_path(), |p| p.as_path())) {
        eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
        return;
    }
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fuzz_pdfs");
    std::fs::create_dir_all(&dir).expect("create fuzz dir");
    let file = dir.join("bomb.pdf");
    std::fs::write(&file, bomb_pdf()).expect("write bomb");
    // `toc` succeeds: the outline gives it the sections without loading a page.
    for args in [&[][..], &["--json"], &["info"], &["blocks"]] {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_pdfsift"));
        match args.first() {
            Some(&("info" | "blocks")) => cmd.arg(args[0]).arg(&file),
            _ => cmd.arg(&file).args(args),
        };
        let start = Instant::now();
        let out = cmd
            .env("PDFSIFT_STALL_SECS", "2")
            .output()
            .expect("run pdfsift");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(
            stderr.starts_with("error: ")
                && stderr.contains("bomb.pdf: no progress for 2 s on page 1;"),
            "{args:?}: {stderr}"
        );
        assert!(start.elapsed() < Duration::from_secs(30), "{args:?}");
    }
    // The cyclic outline alone (dump prints it before loading any page) overflowed the
    // stack before the fix.
    let out = Command::new(env!("CARGO_BIN_EXE_pdfsift"))
        .args(["dump", "--pages", "1"])
        .arg(&file)
        .env("PDFSIFT_STALL_SECS", "2")
        .output()
        .expect("run pdfsift");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("- \"One\" (p1)\n  - \"Two\" (p1)\n"),
        "{stdout}"
    );
}
