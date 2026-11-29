//! Scanned pages (achado 017): a page whose content is one or a few raster images
//! covering most of it, with no visible text. The agent reading the Markdown must know
//! at once that the text is missing, and get an image of the page it can look at or OCR.
//!
//! The classification ([`classify`]) is pure, over [`PageFacts`]. Reading the facts
//! ([`page_images`]) and rendering ([`render_page_png`]) are the PDFium side.

use pdfium_render::prelude::*;

use crate::layout::{Char, Page, Rect};

/// Share of the page area covered by images (their union, clipped to the page) from
/// which a page can be a scan. A scanner or `img2pdf` places one image the size of the
/// page (coverage 1.00, synthetic tests); real scans are sometimes cropped or have a
/// margin. Highest coverage on a page that is not a scan, over the 18 corpus PDFs (66
/// pages): 0.177 (USGS p. 2, two photos; achado 017, table 1). 0.85 leaves room on both
/// sides. The same threshold applies to the type area ([`PageFacts::content_coverage`]):
/// LibreOffice places a scanned page inside the margins (achado 014, finding 7), 0.592 of
/// the sheet but 0.972 of the type area; the highest type-area coverage on a page that is
/// not a scan is 0.198 (USGS p. 1; achado 017, table 2).
pub const MIN_COVERAGE: f32 = 0.85;

/// Smallest type area (share of the page) trusted for [`PageFacts::content_coverage`]:
/// a document whose other pages hold one short block would otherwise make any image
/// over that block a "scan". Measured type areas: 0.489 (Typst hard-tables p. 2) to
/// 0.830 (USGS p. 1) of the page (achado 017, table 2).
pub const MIN_CONTENT_AREA: f32 = 0.4;

/// At most this many images are used for the coverage union (the largest ones): a
/// hostile page can hold thousands of image objects, and the union is quadratic.
const MAX_IMAGES: usize = 64;

/// What a page is for the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageKind {
    /// A normal page (text, or anything that is not page-sized images).
    Text,
    /// Page-sized images and no text at all: the text is only in the pixels.
    Scanned,
    /// Page-sized images and text drawn only in an invisible render mode: an OCR layer
    /// (ocrmypdf, Acrobat, scanner software) under the scan. The text is usable, but it
    /// is machine-recognised.
    ScannedWithOcr,
    /// Page-sized images with visible text on top (a cover or slide background, or a
    /// scan with a stamped page number). Treated as text: what is visible is extracted.
    Mixed,
}

/// The measurements [`classify`] needs about one page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageFacts {
    pub width: f32,
    pub height: f32,
    /// Bounds of the page's image objects, top-origin.
    pub images: Vec<Rect>,
    /// Non-whitespace chars from the content stream drawn visibly.
    pub visible_chars: usize,
    /// Non-whitespace chars from the content stream in an invisible render mode.
    pub invisible_chars: usize,
    /// The document's type area ([`content_area`]), when the other pages have body text.
    pub content: Option<Rect>,
}

impl PageFacts {
    /// Counts the page's chars. Generated chars (PDFium's spaces and line breaks) and
    /// whitespace say nothing about whether text is drawn.
    pub fn new(width: f32, height: f32, images: Vec<Rect>, chars: &[Char]) -> Self {
        let mut f = PageFacts {
            width,
            height,
            images,
            ..Default::default()
        };
        for c in chars
            .iter()
            .filter(|c| !c.generated && !c.ch.is_whitespace() && !c.ch.is_control())
        {
            if c.source.invisible {
                f.invisible_chars += 1;
            } else {
                f.visible_chars += 1;
            }
        }
        f
    }

    /// Share of the page covered by the union of the images (0 when the page has no area).
    pub fn coverage(&self) -> f32 {
        let area = self.width * self.height;
        if !(area.is_finite() && area > 0.0) {
            return 0.0;
        }
        let page = Rect::new(0.0, 0.0, self.width, self.height);
        let mut rects: Vec<Rect> = self.images.iter().filter_map(|r| clip(r, &page)).collect();
        rects.sort_by(|a, b| area_of(b).total_cmp(&area_of(a)));
        rects.truncate(MAX_IMAGES);
        (union_area(&rects) / area).clamp(0.0, 1.0)
    }

    /// Share of the type area ([`PageFacts::content`]) covered by the union of the
    /// images; 0 without a usable type area (none, or under [`MIN_CONTENT_AREA`] of the
    /// page).
    pub fn content_coverage(&self) -> f32 {
        let Some(c) = self.content else { return 0.0 };
        let page = Rect::new(0.0, 0.0, self.width, self.height);
        let Some(c) = clip(&c, &page) else { return 0.0 };
        let area = area_of(&c);
        let page_area = area_of(&page);
        if !(area.is_finite() && area > 0.0 && area >= MIN_CONTENT_AREA * page_area) {
            return 0.0;
        }
        let mut rects: Vec<Rect> = self.images.iter().filter_map(|r| clip(r, &c)).collect();
        rects.sort_by(|a, b| area_of(b).total_cmp(&area_of(a)));
        rects.truncate(MAX_IMAGES);
        (union_area(&rects) / area).clamp(0.0, 1.0)
    }
}

/// The document's type area as seen from every page but `except` (an index into
/// `pages`): the bounding box of their body blocks (furniture excluded). None when no
/// other page has body text.
pub fn content_area(pages: &[Page], except: usize) -> Option<Rect> {
    pages
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != except)
        .flat_map(|(_, p)| p.blocks.iter().map(|b| b.bbox))
        .filter(|r| {
            [r.left, r.top, r.right, r.bottom]
                .iter()
                .all(|v| v.is_finite())
        })
        .reduce(|a, b| a.union(&b))
}

fn area_of(r: &Rect) -> f32 {
    r.width() * r.height()
}

fn clip(r: &Rect, page: &Rect) -> Option<Rect> {
    let vals = [r.left, r.top, r.right, r.bottom];
    if !vals.iter().all(|v| v.is_finite()) {
        return None;
    }
    let c = Rect {
        left: r.left.max(page.left),
        top: r.top.max(page.top),
        right: r.right.min(page.right),
        bottom: r.bottom.min(page.bottom),
    };
    (c.right > c.left && c.bottom > c.top).then_some(c)
}

/// Exact area of a union of rectangles: coordinate compression on x, and for each
/// x-slab the merged y-intervals of the rectangles that span it.
fn union_area(rects: &[Rect]) -> f32 {
    let mut xs: Vec<f32> = rects.iter().flat_map(|r| [r.left, r.right]).collect();
    xs.sort_by(f32::total_cmp);
    xs.dedup();
    let mut total = 0.0;
    for w in xs.windows(2) {
        let (x0, x1) = (w[0], w[1]);
        let mut ys: Vec<(f32, f32)> = rects
            .iter()
            .filter(|r| r.left <= x0 && r.right >= x1)
            .map(|r| (r.top, r.bottom))
            .collect();
        ys.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut covered = 0.0;
        let mut cur: Option<(f32, f32)> = None;
        for (t, b) in ys {
            match cur {
                Some((ct, cb)) if t <= cb => cur = Some((ct, cb.max(b))),
                Some((ct, cb)) => {
                    covered += cb - ct;
                    cur = Some((t, b));
                }
                None => cur = Some((t, b)),
            }
        }
        if let Some((ct, cb)) = cur {
            covered += cb - ct;
        }
        total += covered * (x1 - x0);
    }
    total
}

/// The page's kind. Conservative: anything not clearly a scan is [`PageKind::Text`].
/// The images must cover [`MIN_COVERAGE`] of the page or of the document's type area.
pub fn classify(f: &PageFacts) -> PageKind {
    if f.coverage().max(f.content_coverage()) < MIN_COVERAGE {
        return PageKind::Text;
    }
    match (f.visible_chars, f.invisible_chars) {
        (0, 0) => PageKind::Scanned,
        (0, _) => PageKind::ScannedWithOcr,
        _ => PageKind::Mixed,
    }
}

/// Bounds of the page's image objects, top-origin: top-level images, and images inside
/// form XObjects (some scanners wrap the scan in a form), clipped to the form's bounds.
pub fn page_images(page: &PdfPage) -> Vec<Rect> {
    let page_h = page.height().value;
    let to_rect = |o: &PdfPageObject| -> Option<Rect> {
        let r = o.bounds().ok()?.to_rect();
        Some(Rect::new(
            r.left().value,
            page_h - r.top().value,
            r.right().value,
            page_h - r.bottom().value,
        ))
    };
    let mut out = Vec::new();
    for obj in page.objects().iter() {
        match obj.object_type() {
            PdfPageObjectType::Image => out.extend(to_rect(&obj)),
            PdfPageObjectType::XObjectForm => {
                let Some(outer) = to_rect(&obj) else { continue };
                let Some(form) = obj.as_x_object_form_object() else {
                    continue;
                };
                // One level: the scans seen wrap the image directly. Children bounds may
                // be in form space, so they are only trusted inside the form's own box.
                let has_image = form
                    .iter()
                    .any(|c| c.object_type() == PdfPageObjectType::Image);
                if has_image {
                    let inner: Vec<Rect> = form
                        .iter()
                        .filter(|c| c.object_type() == PdfPageObjectType::Image)
                        .filter_map(|c| to_rect(&c))
                        .filter_map(|r| clip(&r, &outer))
                        .collect();
                    out.extend(inner);
                }
            }
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------- rendering

/// Resolution of the rendered page. 150 dpi keeps 10 pt body text about 21 px tall,
/// enough to read and for OCR engines (Tesseract wants ≥ 20 px x-height-ish text for
/// best results at 300 dpi, but 150 is the usual "readable preview" trade-off), at a
/// quarter of the pixels of 300 dpi.
pub const RENDER_DPI: f32 = 150.0;

/// Longest side of the rendered image, in pixels: A4 at 150 dpi is 1240 × 1754; a
/// poster-sized page would otherwise give a huge bitmap from untrusted input.
pub const MAX_RENDER_SIDE: f32 = 2400.0;

/// Pixel size of the rendered page: [`RENDER_DPI`], scaled down to fit
/// [`MAX_RENDER_SIDE`]. None for a degenerate page.
pub fn render_size(width_pt: f32, height_pt: f32) -> Option<(u32, u32)> {
    if !(width_pt.is_finite() && height_pt.is_finite() && width_pt > 0.0 && height_pt > 0.0) {
        return None;
    }
    let mut scale = RENDER_DPI / 72.0;
    let long = width_pt.max(height_pt) * scale;
    if long > MAX_RENDER_SIDE {
        scale *= MAX_RENDER_SIDE / long;
    }
    let w = (width_pt * scale).round().max(1.0) as u32;
    let h = (height_pt * scale).round().max(1.0) as u32;
    Some((w, h))
}

/// Renders the page to a PNG (white background, annotations included). Deterministic
/// for one PDFium build: fixed size, no timestamps in the file.
pub fn render_page_png(page: &PdfPage) -> anyhow::Result<Vec<u8>> {
    let (w, h) = render_size(page.width().value, page.height().value)
        .ok_or_else(|| anyhow::anyhow!("page has no area"))?;
    let config = PdfRenderConfig::new()
        .set_fixed_size(w as Pixels, h as Pixels)
        .set_format(PdfBitmapFormat::BGRA)
        .set_clear_color(PdfColor::WHITE);
    let bitmap = page
        .render_with_config(&config)
        .map_err(|e| anyhow::anyhow!("PDFium cannot render the page: {e}"))?;
    let (bw, bh) = (
        bitmap.width().max(0) as usize,
        bitmap.height().max(0) as usize,
    );
    let bytes = bitmap.as_raw_bytes();
    let stride = if bh > 0 { bytes.len() / bh } else { 0 };
    if bw == 0 || stride < bw * 4 {
        anyhow::bail!("PDFium returned an empty bitmap");
    }
    Ok(png::encode_bgra(&bytes, bw, bh, stride))
}

/// A minimal PNG encoder (8-bit grayscale or RGB, one IDAT, fixed-Huffman deflate with
/// greedy LZ77). No PNG encoder is in the dependency tree (pdfium-render pulls `image`
/// with only JPEG), and a scan page is mostly flat colour, which this compresses well
/// (the "Up"/"Sub" filters turn it into zero runs). To be replaced by the assets
/// module's encoder if it brings one (0.2.0-c).
pub mod png {
    /// BGRA pixels (PDFium's bitmap layout, `stride` bytes per row) to PNG. Grey when
    /// every pixel has R = G = B (scans usually are), RGB otherwise; alpha is dropped
    /// (the page is rendered on white).
    pub fn encode_bgra(bgra: &[u8], width: usize, height: usize, stride: usize) -> Vec<u8> {
        let px = |y: usize, x: usize| {
            let i = y * stride + x * 4;
            (bgra[i + 2], bgra[i + 1], bgra[i])
        };
        let gray = (0..height).all(|y| {
            (0..width).all(|x| {
                let (r, g, b) = px(y, x);
                r == g && g == b
            })
        });
        let channels = if gray { 1 } else { 3 };
        let mut raw = Vec::with_capacity(height * width * channels);
        for y in 0..height {
            for x in 0..width {
                let (r, g, b) = px(y, x);
                if gray {
                    raw.push(r);
                } else {
                    raw.extend([r, g, b]);
                }
            }
        }
        encode(&raw, width, height, channels)
    }

    /// `raw`: rows of `width * channels` bytes (1 = grey, 3 = RGB).
    pub fn encode(raw: &[u8], width: usize, height: usize, channels: usize) -> Vec<u8> {
        let row = width * channels;
        let mut filtered = Vec::with_capacity(height * (row + 1));
        let mut prev = vec![0u8; row];
        for y in 0..height {
            let cur = &raw[y * row..(y + 1) * row];
            let sub: Vec<u8> = (0..row)
                .map(|i| {
                    let left = if i >= channels { cur[i - channels] } else { 0 };
                    cur[i].wrapping_sub(left)
                })
                .collect();
            let up: Vec<u8> = (0..row).map(|i| cur[i].wrapping_sub(prev[i])).collect();
            // Standard heuristic: the filter with the smallest sum of |signed byte|.
            let cost =
                |v: &[u8]| -> u64 { v.iter().map(|&b| u64::from((b as i8).unsigned_abs())).sum() };
            let candidates: [(u8, &[u8]); 3] = [(0, cur), (1, &sub), (2, &up)];
            let (ft, data) = candidates
                .iter()
                .min_by_key(|(_, v)| cost(v))
                .copied()
                .unwrap_or((0, cur)); // the array is never empty
            filtered.push(ft);
            filtered.extend_from_slice(data);
            prev.copy_from_slice(cur);
        }
        let mut z = vec![0x78, 0x01];
        z.extend(deflate(&filtered));
        z.extend(adler32(&filtered).to_be_bytes());

        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut ihdr = Vec::new();
        ihdr.extend((width as u32).to_be_bytes());
        ihdr.extend((height as u32).to_be_bytes());
        ihdr.extend([8, if channels == 1 { 0 } else { 2 }, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &z);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let crc = crc32(&out[start..]);
        out.extend(crc.to_be_bytes());
    }

    pub fn crc32(data: &[u8]) -> u32 {
        let mut table = [0u32; 256];
        for (n, t) in table.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
            *t = c;
        }
        let mut c = 0xFFFF_FFFFu32;
        for &b in data {
            c = table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
        }
        c ^ 0xFFFF_FFFF
    }

    pub fn adler32(data: &[u8]) -> u32 {
        let (mut a, mut b) = (1u32, 0u32);
        for chunk in data.chunks(5552) {
            for &x in chunk {
                a += u32::from(x);
                b += a;
            }
            a %= 65521;
            b %= 65521;
        }
        (b << 16) | a
    }

    struct Bits {
        out: Vec<u8>,
        acc: u64,
        n: u32,
    }

    impl Bits {
        /// `value`'s low `count` bits, least significant first.
        fn put(&mut self, value: u32, count: u32) {
            self.acc |= u64::from(value) << self.n;
            self.n += count;
            while self.n >= 8 {
                self.out.push(self.acc as u8);
                self.acc >>= 8;
                self.n -= 8;
            }
        }

        /// A Huffman code, most significant bit first.
        fn code(&mut self, code: u32, len: u32) {
            self.put(code.reverse_bits() >> (32 - len), len);
        }

        fn finish(mut self) -> Vec<u8> {
            if self.n > 0 {
                self.out.push(self.acc as u8);
            }
            self.out
        }
    }

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    fn literal(bits: &mut Bits, sym: u16) {
        match sym {
            0..=143 => bits.code(0x30 + u32::from(sym), 8),
            144..=255 => bits.code(0x190 + u32::from(sym) - 144, 9),
            256..=279 => bits.code(u32::from(sym) - 256, 7),
            _ => bits.code(0xC0 + u32::from(sym) - 280, 8),
        }
    }

    const WINDOW: usize = 32 * 1024;
    const MAX_CHAIN: usize = 16;

    /// One fixed-Huffman block (RFC 1951, 3.2.6), greedy LZ77 with hash chains.
    pub fn deflate(data: &[u8]) -> Vec<u8> {
        let mut bits = Bits {
            out: Vec::new(),
            acc: 0,
            n: 0,
        };
        bits.put(1, 1); // BFINAL
        bits.put(1, 2); // BTYPE = 01, fixed Huffman
        const HASH: usize = 1 << 15;
        let hash = |i: usize| {
            let v = u32::from(data[i]) << 16 | u32::from(data[i + 1]) << 8 | u32::from(data[i + 2]);
            (v.wrapping_mul(2_654_435_761) >> 17) as usize & (HASH - 1)
        };
        let mut head = vec![usize::MAX; HASH];
        let mut prev = vec![usize::MAX; WINDOW];
        let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
            if i + 2 < data.len() {
                let h = hash(i);
                prev[i % WINDOW] = head[h];
                head[h] = i;
            }
        };
        let mut i = 0;
        while i < data.len() {
            let mut best = (0usize, 0usize);
            if i + 2 < data.len() {
                let mut cand = head[hash(i)];
                let mut chain = 0;
                while cand != usize::MAX && i - cand <= WINDOW && chain < MAX_CHAIN {
                    let max = (data.len() - i).min(258);
                    let mut l = 0;
                    while l < max && data[cand + l] == data[i + l] {
                        l += 1;
                    }
                    if l > best.0 {
                        best = (l, i - cand);
                        if l == max {
                            break;
                        }
                    }
                    let next = prev[cand % WINDOW];
                    // Chains only go back in time; a stale slot points forward.
                    if next == usize::MAX || next >= cand {
                        break;
                    }
                    cand = next;
                    chain += 1;
                }
            }
            if best.0 >= 3 {
                let (len, dist) = best;
                let li = LEN_BASE
                    .iter()
                    .rposition(|&b| usize::from(b) <= len)
                    .unwrap_or(0);
                literal(&mut bits, 257 + li as u16);
                bits.put(
                    (len - usize::from(LEN_BASE[li])) as u32,
                    u32::from(LEN_EXTRA[li]),
                );
                let di = DIST_BASE
                    .iter()
                    .rposition(|&b| usize::from(b) <= dist)
                    .unwrap_or(0);
                bits.code(di as u32, 5);
                bits.put(
                    (dist - usize::from(DIST_BASE[di])) as u32,
                    u32::from(DIST_EXTRA[di]),
                );
                for k in i..i + len {
                    insert(k, &mut head, &mut prev);
                }
                i += len;
            } else {
                literal(&mut bits, u16::from(data[i]));
                insert(i, &mut head, &mut prev);
                i += 1;
            }
        }
        literal(&mut bits, 256);
        bits.finish()
    }
}

// ---------------------------------------------------------------- writing

/// Where rendered page images go. The temporary [`TempAssets`] follows ADR 0004; the
/// assets module (0.2.0-c) replaces it at merge.
pub trait AssetSink {
    /// Writes `bytes` as `name` and returns the link to put in the Markdown.
    fn write(&mut self, name: &str, bytes: &[u8]) -> anyhow::Result<String>;
}

/// File name of a rendered page (ADR 0004 naming, `page` instead of the image number).
pub fn page_image_name(page: usize) -> String {
    format!("p{page:03}-page.png")
}

/// ADR 0004, minimal: stdout → `<tmp>/pdfsift/<stem>-<hash8>/` with absolute links;
/// `-o out.md` → `out_assets/` beside it with relative links. Created on first write.
pub struct TempAssets {
    pdf: std::path::PathBuf,
    output: Option<std::path::PathBuf>,
    /// Directory and link prefix (absolute directory, or the relative `out_assets/`),
    /// resolved on the first write: hashing the PDF is only worth it when a page is saved.
    resolved: Option<(std::path::PathBuf, String)>,
}

impl TempAssets {
    pub fn new(pdf: &std::path::Path, output: Option<&std::path::Path>) -> Self {
        TempAssets {
            pdf: pdf.to_path_buf(),
            output: output.map(std::path::Path::to_path_buf),
            resolved: None,
        }
    }

    fn resolve(&self) -> (std::path::PathBuf, String) {
        let stem = |p: &std::path::Path| {
            p.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "pdf".into())
        };
        if let Some(out) = &self.output {
            let name = format!("{}_assets", stem(out));
            let dir = out.parent().unwrap_or(std::path::Path::new("")).join(&name);
            return (dir, format!("{name}/"));
        }
        // FNV-1a over the file: the same PDF always lands in the same directory.
        let bytes = std::fs::read(&self.pdf).unwrap_or_default();
        let mut h: u32 = 0x811C_9DC5;
        for &b in &bytes {
            h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
        }
        let dir = std::env::temp_dir()
            .join("pdfsift")
            .join(format!("{}-{h:08x}", stem(&self.pdf)));
        let mut prefix = dir.to_string_lossy().replace('\\', "/");
        prefix.push('/');
        (dir, prefix)
    }
}

impl AssetSink for TempAssets {
    fn write(&mut self, name: &str, bytes: &[u8]) -> anyhow::Result<String> {
        use anyhow::Context;
        let (dir, prefix) = match &self.resolved {
            Some(r) => r.clone(),
            None => {
                let r = self.resolve();
                self.resolved = Some(r.clone());
                r
            }
        };
        std::fs::create_dir_all(&dir)
            .with_context(|| format!("cannot create {}", dir.display()))?;
        let path = dir.join(name);
        std::fs::write(&path, bytes).with_context(|| format!("cannot write {}", path.display()))?;
        Ok(format!("{prefix}{name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CharKind, CharSource, Style};

    /// Test-only inflate for one fixed-Huffman block (what [`png::deflate`] writes).
    fn inflate_fixed(z: &[u8]) -> Vec<u8> {
        let mut pos = 0usize;
        let mut bit = |n: u32| -> u32 {
            let mut v = 0;
            for k in 0..n {
                let b = (z[pos / 8] >> (pos % 8)) & 1;
                v |= u32::from(b) << k;
                pos += 1;
            }
            v
        };
        assert_eq!(bit(1), 1);
        assert_eq!(bit(2), 1);
        let mut out: Vec<u8> = Vec::new();
        loop {
            // Huffman codes arrive MSB first.
            let mut code = 0u32;
            for _ in 0..7 {
                code = code << 1 | bit(1);
            }
            let sym = if code <= 0x17 {
                256 + code
            } else {
                code = code << 1 | bit(1);
                if (0x30..=0xBF).contains(&code) {
                    code - 0x30
                } else if (0xC0..=0xC7).contains(&code) {
                    280 + code - 0xC0
                } else {
                    code = code << 1 | bit(1);
                    144 + code - 0x190
                }
            };
            match sym {
                0..=255 => out.push(sym as u8),
                256 => break,
                _ => {
                    let li = (sym - 257) as usize;
                    let len =
                        usize::from(LEN_BASE_T[li]) + bit(u32::from(LEN_EXTRA_T[li])) as usize;
                    let mut dc = 0u32;
                    for _ in 0..5 {
                        dc = dc << 1 | bit(1);
                    }
                    let di = dc as usize;
                    let dist =
                        usize::from(DIST_BASE_T[di]) + bit(u32::from(DIST_EXTRA_T[di])) as usize;
                    for _ in 0..len {
                        out.push(out[out.len() - dist]);
                    }
                }
            }
        }
        out
    }

    const LEN_BASE_T: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA_T: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE_T: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA_T: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    #[test]
    fn deflate_round_trips() {
        let mut data: Vec<u8> = Vec::new();
        // Runs, repeats at long distances, every byte value, pseudo-random noise.
        data.extend(std::iter::repeat_n(255u8, 5000));
        data.extend((0..=255u8).cycle().take(3000));
        let mut x: u32 = 12345;
        for _ in 0..40_000 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            data.push((x >> 16) as u8 & 0x0F);
        }
        let again = data[1000..20_000].to_vec();
        data.extend(again);
        let z = png::deflate(&data);
        assert_eq!(inflate_fixed(&z), data);
        assert!(z.len() < data.len());
        assert_eq!(inflate_fixed(&png::deflate(&[])), Vec::<u8>::new());
        assert_eq!(inflate_fixed(&png::deflate(b"ab")), b"ab");
    }

    #[test]
    fn png_checksums_match_known_values() {
        assert_eq!(png::crc32(b"IEND"), 0xAE42_6082);
        assert_eq!(png::adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn png_is_grey_for_grey_pixels_and_compresses_white() {
        let (w, h) = (300usize, 200usize);
        let mut bgra = vec![255u8; w * h * 4];
        let p = png::encode_bgra(&bgra, w, h, w * 4);
        assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(p[25], 0, "colour type grey");
        assert!(p.len() < 2000, "{}", p.len());
        bgra[0] = 0; // blue channel differs: RGB
        assert_eq!(png::encode_bgra(&bgra, w, h, w * 4)[25], 2);
    }

    #[test]
    fn render_size_is_150_dpi_and_capped() {
        assert_eq!(render_size(595.0, 842.0), Some((1240, 1754)));
        let (w, h) = render_size(2384.0, 3370.0).unwrap(); // A0
        assert_eq!(h, 2400);
        assert!((w as f32 - 2400.0 * 2384.0 / 3370.0).abs() <= 1.0);
        assert_eq!(render_size(0.0, 842.0), None);
        assert_eq!(render_size(f32::NAN, 842.0), None);
        assert_eq!(page_image_name(7), "p007-page.png");
    }

    const A4: (f32, f32) = (595.0, 842.0);

    fn ch(c: char, invisible: bool) -> Char {
        Char {
            ch: c,
            bbox: Rect::new(10.0, 10.0, 15.0, 20.0),
            ink: None,
            baseline: 20.0,
            size: 10.0,
            font: "Serif".into(),
            style: Style::default(),
            generated: false,
            kind: CharKind::Text,
            source: CharSource {
                invisible,
                ..Default::default()
            },
        }
    }

    fn facts(images: Vec<Rect>, chars: &[Char]) -> PageFacts {
        PageFacts::new(A4.0, A4.1, images, chars)
    }

    fn full() -> Rect {
        Rect::new(0.0, 0.0, A4.0, A4.1)
    }

    #[test]
    fn full_page_image_without_text_is_scanned() {
        assert_eq!(classify(&facts(vec![full()], &[])), PageKind::Scanned);
    }

    #[test]
    fn invisible_text_over_the_image_is_an_ocr_layer() {
        let chars = [ch('O', true), ch('C', true), ch('R', true)];
        let f = facts(vec![full()], &chars);
        assert_eq!(f.invisible_chars, 3);
        assert_eq!(classify(&f), PageKind::ScannedWithOcr);
    }

    #[test]
    fn visible_text_over_the_image_is_mixed() {
        let chars = [ch('O', true), ch('x', false)];
        assert_eq!(classify(&facts(vec![full()], &chars)), PageKind::Mixed);
    }

    #[test]
    fn generated_and_whitespace_chars_do_not_count() {
        let mut sp = ch(' ', false);
        sp.generated = true;
        let mut nl = ch('\n', false);
        nl.generated = true;
        let f = facts(vec![full()], &[sp, nl, ch(' ', false)]);
        assert_eq!((f.visible_chars, f.invisible_chars), (0, 0));
        assert_eq!(classify(&f), PageKind::Scanned);
    }

    #[test]
    fn big_photo_on_a_text_page_is_text() {
        // Twice the highest corpus coverage (USGS p. 2, 0.177), still text.
        let photo = Rect::new(0.0, 0.0, A4.0, 0.4 * A4.1);
        assert_eq!(classify(&facts(vec![photo], &[])), PageKind::Text);
        assert_eq!(classify(&facts(vec![], &[])), PageKind::Text);
    }

    #[test]
    fn scanner_margins_still_count() {
        // A scan placed with a 2 % margin on every side: coverage 0.92.
        let r = Rect::new(0.02 * A4.0, 0.02 * A4.1, 0.98 * A4.0, 0.98 * A4.1);
        assert_eq!(classify(&facts(vec![r], &[])), PageKind::Scanned);
    }

    #[test]
    fn strips_are_united_and_overlaps_counted_once() {
        // Scanners sometimes emit the page as horizontal strips; overlapping ones too.
        let strips: Vec<Rect> = (0..4)
            .map(|i| {
                let h = A4.1 / 4.0;
                Rect::new(0.0, i as f32 * h, A4.0, (i as f32 + 1.0) * h + 5.0)
            })
            .collect();
        let f = facts(strips, &[]);
        assert!((f.coverage() - 1.0).abs() < 1e-4, "{}", f.coverage());
        let twice = facts(vec![full(), full()], &[]);
        assert!((twice.coverage() - 1.0).abs() < 1e-4);
    }

    #[test]
    fn images_outside_the_page_and_nan_are_clipped() {
        let off = Rect::new(-1000.0, -1000.0, 2000.0, 2000.0);
        assert!((facts(vec![off], &[]).coverage() - 1.0).abs() < 1e-4);
        let nan = Rect {
            left: f32::NAN,
            top: 0.0,
            right: 10.0,
            bottom: 10.0,
        };
        assert_eq!(facts(vec![nan], &[]).coverage(), 0.0);
        let zero = PageFacts::new(0.0, 0.0, vec![full()], &[]);
        assert_eq!(classify(&zero), PageKind::Text);
    }

    /// LibreOffice's scanned page (achado 014): a 458 × 648 image inside 2.5 cm margins,
    /// and the page number "4" below it, which furniture removes.
    fn libreoffice_scan() -> Rect {
        Rect::new(68.7, 70.9, 526.7, 718.9)
    }

    fn type_area() -> Rect {
        Rect::new(70.9, 70.9, 524.4, 735.0)
    }

    #[test]
    fn scan_inside_the_margins_covers_the_type_area() {
        let mut f = facts(vec![libreoffice_scan()], &[ch('4', false)]);
        assert_eq!(classify(&f), PageKind::Text, "no type area: sheet only");
        f.content = Some(type_area());
        assert!(f.coverage() < 0.6 && f.content_coverage() > 0.95);
        assert_eq!(
            classify(&f),
            PageKind::Mixed,
            "the caller drops furniture-only pages"
        );
        f.visible_chars = 0;
        assert_eq!(classify(&f), PageKind::Scanned);
    }

    #[test]
    fn photo_in_the_type_area_is_text() {
        // Kitchen-sink and USGS photos cover at most 0.198 of the type area.
        let photo = Rect::new(70.9, 70.9, 524.4, 300.0);
        let mut f = facts(vec![photo], &[]);
        f.content = Some(type_area());
        assert_eq!(classify(&f), PageKind::Text);
    }

    #[test]
    fn a_tiny_type_area_is_not_trusted() {
        // Another page with one short line must not make a small image a scan.
        let mut f = facts(vec![Rect::new(70.0, 70.0, 300.0, 120.0)], &[]);
        f.content = Some(Rect::new(70.0, 70.0, 300.0, 120.0));
        assert_eq!(f.content_coverage(), 0.0);
        assert_eq!(classify(&f), PageKind::Text);
    }

    #[test]
    fn content_area_skips_the_page_itself() {
        let block = |r: Rect| crate::layout::Block {
            lines: Vec::new(),
            bbox: r,
            size: 10.0,
            style: Style::default(),
            region: 0,
        };
        let page = |blocks: Vec<crate::layout::Block>| Page {
            number: 1,
            width: A4.0,
            height: A4.1,
            regions: Vec::new(),
            blocks,
            furniture: Vec::new(),
            chars: Vec::new(),
        };
        let pages = [
            page(vec![
                block(Rect::new(72.0, 72.0, 520.0, 100.0)),
                block(Rect::new(80.0, 600.0, 500.0, 760.0)),
            ]),
            page(vec![block(Rect::new(0.0, 0.0, A4.0, A4.1))]),
            page(Vec::new()),
        ];
        assert_eq!(
            content_area(&pages, 1),
            Some(Rect::new(72.0, 72.0, 520.0, 760.0))
        );
        assert_eq!(content_area(&pages[2..], 0), None);
    }

    #[test]
    fn half_covered_by_two_images_is_text() {
        let a = Rect::new(0.0, 0.0, A4.0 / 2.0, A4.1 / 2.0);
        let b = Rect::new(A4.0 / 2.0, A4.1 / 2.0, A4.0, A4.1);
        let f = facts(vec![a, b], &[]);
        assert!((f.coverage() - 0.5).abs() < 1e-4);
        assert_eq!(classify(&f), PageKind::Text);
    }
}
