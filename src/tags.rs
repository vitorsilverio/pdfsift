//! Reads the tagged-PDF structure tree and marked content through PDFium's raw C API.
//!
//! `pdfium-render` 0.9.6 exposes `PdfPage::structure_tree()` only as an opaque handle,
//! and does not expose marked-content IDs or content marks of page objects. As a
//! workaround we open a second, raw handle to the same file and call the C functions.

use std::collections::HashMap;
use std::ffi::c_void;
use std::os::raw::{c_int, c_ulong};

use pdfium_render::prelude::*;

/// A node of the structure tree for one page.
pub struct Elem {
    pub kind: String,
    pub alt: Option<String>,
    pub actual_text: Option<String>,
    /// `/E`: expansion of an abbreviation.
    pub expansion: Option<String>,
    pub mcids: Vec<i32>,
    pub children: Vec<Elem>,
}

/// One marked-content mark (`/Tag <<params>> BDC … EMC`, or `/Tag BMC`) enclosing a page
/// object. PDFium resolves `/Tag /Name BDC` through the page's `/Properties` resources, so
/// inline and named property dicts both show up as params.
#[derive(Clone, Debug)]
pub struct Mark {
    pub name: String,
    /// Params in PDFium's order.
    pub params: Vec<(String, MarkValue)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MarkValue {
    Int(i32),
    Str(String),
    /// A PDF name, without the slash.
    Name(String),
    /// A value of another PDF type, which we only name (`name`, `dict`, `array`…).
    Other(&'static str),
}

impl Mark {
    pub fn get(&self, key: &str) -> Option<&MarkValue> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn str_param(&self, key: &str) -> Option<&str> {
        match self.get(key) {
            Some(MarkValue::Str(s)) => Some(s),
            _ => None,
        }
    }
}

/// Marks of one page object, outermost first, plus those of its children for form XObjects.
#[derive(Clone, Debug, Default)]
pub struct ObjMarks {
    pub marks: Vec<Mark>,
    pub children: Vec<ObjMarks>,
}

/// Raw view of a document, used only for what the high-level API lacks.
pub struct RawDoc<'a> {
    b: &'a dyn PdfiumLibraryBindings,
    doc: FPDF_DOCUMENT,
}

pub struct RawPage<'a> {
    b: &'a dyn PdfiumLibraryBindings,
    page: FPDF_PAGE,
}

impl<'a> RawDoc<'a> {
    pub fn open(b: &'a dyn PdfiumLibraryBindings, path: &str) -> Option<Self> {
        let doc = unsafe { b.FPDF_LoadDocument(path, None) };
        (!doc.is_null()).then_some(RawDoc { b, doc })
    }

    pub fn is_tagged(&self) -> bool {
        unsafe { self.b.FPDFCatalog_IsTagged(self.doc) != 0 }
    }

    pub fn page(&self, index: PdfPageIndex) -> Option<RawPage<'a>> {
        let page = unsafe { self.b.FPDF_LoadPage(self.doc, index as c_int) };
        (!page.is_null()).then_some(RawPage { b: self.b, page })
    }
}

impl RawDoc<'_> {
    /// Every image object of `page` (top level and inside form XObjects, depth first), with
    /// what PDFium can tell about it. Debug view for `dump --images` (achado 015): it also
    /// rasterizes each image with its mask, so it is slow on image-heavy pages.
    pub fn page_images(&self, page: &RawPage) -> Vec<ImageInfo> {
        let mut walk = ImageWalk {
            b: self.b,
            doc: self.doc,
            page: page.page,
            out: Vec::new(),
        };
        unsafe {
            let n = self.b.FPDFPage_CountObjects(page.page).max(0);
            for i in 0..n {
                let obj = self.b.FPDFPage_GetObject(page.page, i);
                walk.visit(obj, vec![i as usize], -1, 0);
            }
        }
        walk.out
    }
}

impl Drop for RawDoc<'_> {
    fn drop(&mut self) {
        unsafe { self.b.FPDF_CloseDocument(self.doc) }
    }
}

impl RawPage<'_> {
    /// Marked-content ID of each top-level page object, in content-stream order
    /// (same order as `PdfPage::objects()`). -1 means "not marked".
    pub fn object_mcids(&self) -> Vec<i32> {
        let n = unsafe { self.b.FPDFPage_CountObjects(self.page) };
        (0..n)
            .map(|i| unsafe {
                let obj = self.b.FPDFPage_GetObject(self.page, i);
                if obj.is_null() {
                    -1
                } else {
                    self.b.FPDFPageObj_GetMarkedContentID(obj)
                }
            })
            .collect()
    }

    /// Content marks of every page object, in content-stream order (same order and nesting
    /// as `PdfPage::objects()` and the children of form XObjects).
    pub fn object_marks(&self) -> Vec<ObjMarks> {
        let b = self.b;
        unsafe {
            let n = b.FPDFPage_CountObjects(self.page).max(0);
            (0..n)
                .map(|i| read_obj_marks(b, b.FPDFPage_GetObject(self.page, i), 0))
                .collect()
        }
    }

    /// For each char of the page text layer (same indices as `PdfPageText::chars()`, since
    /// both come from the same PDFium text page builder), the path of the page object it
    /// came from: `[i]` for top-level object `i`, `[i, j]` for child `j` of form XObject `i`.
    /// None when PDFium links the char to no object we can find.
    pub fn char_objects(&self) -> Vec<Option<Vec<usize>>> {
        let b = self.b;
        unsafe {
            // Pointer -> path lookup only; never iterated, so HashMap order is irrelevant.
            let mut index: HashMap<usize, Vec<usize>> = HashMap::new();
            let n = b.FPDFPage_CountObjects(self.page).max(0);
            for i in 0..n {
                let obj = b.FPDFPage_GetObject(self.page, i);
                index_objects(b, obj, vec![i as usize], &mut index, 0);
            }
            let tp = b.FPDFText_LoadPage(self.page);
            if tp.is_null() {
                return Vec::new();
            }
            let count = b.FPDFText_CountChars(tp).max(0);
            let out = (0..count)
                .map(|c| {
                    let obj = b.FPDFText_GetTextObject(tp, c);
                    if obj.is_null() {
                        None
                    } else {
                        index.get(&(obj as usize)).cloned()
                    }
                })
                .collect();
            b.FPDFText_ClosePage(tp);
            out
        }
    }

    pub fn structure(&self) -> Vec<Elem> {
        let b = self.b;
        unsafe {
            let tree = b.FPDF_StructTree_GetForPage(self.page);
            if tree.is_null() {
                return Vec::new();
            }
            let n = b.FPDF_StructTree_CountChildren(tree);
            let out = (0..n)
                .filter_map(|i| {
                    let e = b.FPDF_StructTree_GetChildAtIndex(tree, i);
                    (!e.is_null()).then(|| read_elem(b, e, 0))
                })
                .collect();
            b.FPDF_StructTree_Close(tree);
            out
        }
    }
}

impl Drop for RawPage<'_> {
    fn drop(&mut self) {
        unsafe { self.b.FPDF_ClosePage(self.page) }
    }
}

const MAX_DEPTH: usize = 64;

// Values from PDFium's public headers (fpdf_edit.h / fpdfview.h). pdfium-render 0.9.6 does
// not re-export these constants, and they are part of PDFium's stable C ABI.
const PAGEOBJ_IMAGE: c_int = 3;
const PAGEOBJ_FORM: c_int = 5;
// FPDFBitmap_GetFormat values (fpdfview.h).
const BITMAP_GRAY: c_int = 1;
const BITMAP_BGR: c_int = 2;
const BITMAP_BGRX: c_int = 3;
const BITMAP_BGRA: c_int = 4;
const OBJECT_BOOLEAN: c_int = 1;
const OBJECT_NUMBER: c_int = 2;
const OBJECT_STRING: c_int = 3;
const OBJECT_NAME: c_int = 4;
const OBJECT_ARRAY: c_int = 5;
const OBJECT_DICTIONARY: c_int = 6;
const OBJECT_REFERENCE: c_int = 9;

unsafe fn is_form(b: &dyn PdfiumLibraryBindings, obj: FPDF_PAGEOBJECT) -> bool {
    unsafe { b.FPDFPageObj_GetType(obj) == PAGEOBJ_FORM }
}

unsafe fn index_objects(
    b: &dyn PdfiumLibraryBindings,
    obj: FPDF_PAGEOBJECT,
    path: Vec<usize>,
    index: &mut HashMap<usize, Vec<usize>>,
    depth: usize,
) {
    if obj.is_null() {
        return;
    }
    unsafe {
        if depth < MAX_DEPTH && is_form(b, obj) {
            for j in 0..b.FPDFFormObj_CountObjects(obj).max(0) {
                let child = b.FPDFFormObj_GetObject(obj, j as c_ulong);
                let mut p = path.clone();
                p.push(j as usize);
                index_objects(b, child, p, index, depth + 1);
            }
        }
    }
    index.insert(obj as usize, path);
}

/// What PDFium reports about one image object (achado 015).
#[derive(Clone, Debug)]
pub struct ImageInfo {
    /// Object path, as in [`RawPage::char_objects`].
    pub path: Vec<usize>,
    /// Bounds in PDF user space (bottom-left origin): left, bottom, right, top.
    pub bounds: Option<[f32; 4]>,
    /// Transformation matrix `[a b c d e f]` of the object as PDFium reports it (for a
    /// form child, relative to the form).
    pub matrix: Option<[f32; 6]>,
    /// Native pixel size (FPDFImageObj_GetImagePixelSize).
    pub pixels: Option<(u32, u32)>,
    /// FPDFImageObj_GetImageMetadata: dpi (pixels over displayed size), bits per pixel and
    /// FPDF_COLORSPACE_* code.
    pub dpi: (f32, f32),
    pub bits_per_pixel: u32,
    pub colorspace: i32,
    /// MCID of the object itself, or of the innermost enclosing form that has one.
    pub mcid: Option<i32>,
    pub filters: Vec<String>,
    /// Length and FNV-1a 64 hash of the stream data as stored (FPDFImageObj_GetImageDataRaw).
    pub raw_len: usize,
    pub raw_hash: u64,
    /// First bytes of the stored data (JPEG `ffd8ff`, JP2 `0000000c6a502020`).
    pub raw_magic: Vec<u8>,
    /// Length of FPDFImageObj_GetImageDataDecoded.
    pub decoded_len: usize,
    /// FPDFPageObj_HasTransparency.
    pub transparency: bool,
    /// FPDFImageObj_GetBitmap (no mask, no matrix): format, width, height.
    pub bitmap: Option<(&'static str, i32, i32)>,
    /// FPDFImageObj_GetRenderedBitmap (mask and matrix applied): format, size, and the
    /// number of pixels with alpha < 255 and with alpha == 0 (BGRA only).
    pub rendered: Option<(&'static str, i32, i32, usize, usize)>,
}

fn bitmap_format(f: c_int) -> &'static str {
    match f {
        BITMAP_GRAY => "Gray",
        BITMAP_BGR => "BGR",
        BITMAP_BGRX => "BGRx",
        BITMAP_BGRA => "BGRA",
        _ => "?",
    }
}

/// FNV-1a 64: a stable content hash without a dependency (debug output only).
pub fn fnv1a(data: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in data {
        h ^= byte as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Calls a "fill the buffer, return the needed length" function (FPDFImageObj_GetImageData*).
fn sized_bytes(f: impl Fn(*mut c_void, c_ulong) -> c_ulong) -> Vec<u8> {
    let needed = f(std::ptr::null_mut(), 0) as usize;
    if needed == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; needed];
    let got = f(buf.as_mut_ptr() as *mut c_void, needed as c_ulong) as usize;
    buf.truncate(got.min(needed));
    buf
}

/// Counts pixels with alpha < 255 and alpha == 0 in a BGRA bitmap.
unsafe fn alpha_counts(b: &dyn PdfiumLibraryBindings, bm: FPDF_BITMAP) -> (usize, usize) {
    unsafe {
        let (w, h) = (b.FPDFBitmap_GetWidth(bm), b.FPDFBitmap_GetHeight(bm));
        if b.FPDFBitmap_GetFormat(bm) != BITMAP_BGRA || w <= 0 || h <= 0 {
            return (0, 0);
        }
        let stride = b.FPDFBitmap_GetStride(bm).max(0) as usize;
        let buf = b.FPDFBitmap_GetBuffer_as_slice(bm);
        let (mut partial, mut clear) = (0, 0);
        for row in 0..h as usize {
            for col in 0..w as usize {
                if let Some(&a) = buf.get(row * stride + col * 4 + 3) {
                    partial += usize::from(a < 255);
                    clear += usize::from(a == 0);
                }
            }
        }
        (partial, clear)
    }
}

struct ImageWalk<'w> {
    b: &'w dyn PdfiumLibraryBindings,
    doc: FPDF_DOCUMENT,
    page: FPDF_PAGE,
    out: Vec<ImageInfo>,
}

impl ImageWalk<'_> {
    unsafe fn visit(
        &mut self,
        obj: FPDF_PAGEOBJECT,
        path: Vec<usize>,
        outer_mcid: i32,
        depth: usize,
    ) {
        if obj.is_null() {
            return;
        }
        let b = self.b;
        unsafe {
            let own = b.FPDFPageObj_GetMarkedContentID(obj);
            let mcid = if own >= 0 { own } else { outer_mcid };
            if is_form(b, obj) {
                if depth < MAX_DEPTH {
                    for j in 0..b.FPDFFormObj_CountObjects(obj).max(0) {
                        let child = b.FPDFFormObj_GetObject(obj, j as c_ulong);
                        let mut p = path.clone();
                        p.push(j as usize);
                        self.visit(child, p, mcid, depth + 1);
                    }
                }
                return;
            }
            if b.FPDFPageObj_GetType(obj) != PAGEOBJ_IMAGE {
                return;
            }
            let info = self.image(obj, path, mcid);
            self.out.push(info);
        }
    }

    unsafe fn image(&self, obj: FPDF_PAGEOBJECT, path: Vec<usize>, mcid: i32) -> ImageInfo {
        let b = self.b;
        unsafe {
            let (mut l, mut bo, mut r, mut t) = (0f32, 0f32, 0f32, 0f32);
            let bounds = (b.FPDFPageObj_GetBounds(obj, &mut l, &mut bo, &mut r, &mut t) != 0)
                .then_some([l, bo, r, t]);
            let mut m = FS_MATRIX {
                a: 0.0,
                b: 0.0,
                c: 0.0,
                d: 0.0,
                e: 0.0,
                f: 0.0,
            };
            let matrix = (b.FPDFPageObj_GetMatrix(obj, &mut m) != 0)
                .then_some([m.a, m.b, m.c, m.d, m.e, m.f]);
            let (mut pw, mut ph) = (0u32, 0u32);
            let pixels =
                (b.FPDFImageObj_GetImagePixelSize(obj, &mut pw, &mut ph) != 0).then_some((pw, ph));
            let mut md = FPDF_IMAGEOBJ_METADATA {
                width: 0,
                height: 0,
                horizontal_dpi: 0.0,
                vertical_dpi: 0.0,
                bits_per_pixel: 0,
                colorspace: 0,
                marked_content_id: -1,
            };
            b.FPDFImageObj_GetImageMetadata(obj, self.page, &mut md);
            let filters = (0..b.FPDFImageObj_GetImageFilterCount(obj).max(0))
                .map(|i| {
                    let raw =
                        sized_bytes(|buf, len| b.FPDFImageObj_GetImageFilter(obj, i, buf, len));
                    String::from_utf8_lossy(&raw)
                        .trim_end_matches('\0')
                        .to_string()
                })
                .collect();
            let raw = sized_bytes(|buf, len| b.FPDFImageObj_GetImageDataRaw(obj, buf, len));
            let decoded_len =
                b.FPDFImageObj_GetImageDataDecoded(obj, std::ptr::null_mut(), 0) as usize;
            let bitmap = {
                let bm = b.FPDFImageObj_GetBitmap(obj);
                (!bm.is_null()).then(|| {
                    let v = (
                        bitmap_format(b.FPDFBitmap_GetFormat(bm)),
                        b.FPDFBitmap_GetWidth(bm),
                        b.FPDFBitmap_GetHeight(bm),
                    );
                    b.FPDFBitmap_Destroy(bm);
                    v
                })
            };
            let rendered = {
                let bm = b.FPDFImageObj_GetRenderedBitmap(self.doc, self.page, obj);
                (!bm.is_null()).then(|| {
                    let (partial, clear) = alpha_counts(b, bm);
                    let v = (
                        bitmap_format(b.FPDFBitmap_GetFormat(bm)),
                        b.FPDFBitmap_GetWidth(bm),
                        b.FPDFBitmap_GetHeight(bm),
                        partial,
                        clear,
                    );
                    b.FPDFBitmap_Destroy(bm);
                    v
                })
            };
            ImageInfo {
                path,
                bounds,
                matrix,
                pixels,
                dpi: (md.horizontal_dpi, md.vertical_dpi),
                bits_per_pixel: md.bits_per_pixel,
                colorspace: md.colorspace,
                mcid: (mcid >= 0).then_some(mcid),
                filters,
                raw_len: raw.len(),
                raw_hash: fnv1a(&raw),
                raw_magic: raw.iter().take(8).copied().collect(),
                decoded_len,
                transparency: b.FPDFPageObj_HasTransparency(obj) != 0,
                bitmap,
                rendered,
            }
        }
    }
}

unsafe fn read_obj_marks(
    b: &dyn PdfiumLibraryBindings,
    obj: FPDF_PAGEOBJECT,
    depth: usize,
) -> ObjMarks {
    if obj.is_null() {
        return ObjMarks::default();
    }
    unsafe {
        let marks = (0..b.FPDFPageObj_CountMarks(obj).max(0))
            .filter_map(|i| {
                let m = b.FPDFPageObj_GetMark(obj, i as c_ulong);
                (!m.is_null()).then(|| read_mark(b, m))
            })
            .collect();
        let children = if depth < MAX_DEPTH && is_form(b, obj) {
            (0..b.FPDFFormObj_CountObjects(obj).max(0))
                .map(|j| read_obj_marks(b, b.FPDFFormObj_GetObject(obj, j as c_ulong), depth + 1))
                .collect()
        } else {
            Vec::new()
        };
        ObjMarks { marks, children }
    }
}

unsafe fn read_mark(b: &dyn PdfiumLibraryBindings, m: FPDF_PAGEOBJECTMARK) -> Mark {
    unsafe {
        let name = utf16_out(|buf, len, out| b.FPDFPageObjMark_GetName(m, buf, len, out))
            .unwrap_or_default();
        let params = (0..b.FPDFPageObjMark_CountParams(m).max(0))
            .filter_map(|i| {
                let key = utf16_out(|buf, len, out| {
                    b.FPDFPageObjMark_GetParamKey(m, i as c_ulong, buf, len, out)
                })?;
                // The crate turns `key` into a CString with unwrap(): a NUL would panic.
                if key.contains('\0') {
                    return None;
                }
                let ty = b.FPDFPageObjMark_GetParamValueType(m, &key);
                let value = match ty {
                    OBJECT_NUMBER => {
                        let mut v: c_int = 0;
                        if b.FPDFPageObjMark_GetParamIntValue(m, &key, &mut v) != 0 {
                            MarkValue::Int(v)
                        } else {
                            MarkValue::Other("number")
                        }
                    }
                    // Not FPDFPageObjMark_GetParamStringValue: PDFium (chromium/8179) decodes
                    // the raw string bytes as UTF-8, which mangles PDF text strings: the
                    // UTF-16BE `<FEFF00AD>` comes back as "\0", `<FEFF006100AD>` as "\0a"
                    // (achado 007). We read the raw bytes and decode them ourselves.
                    OBJECT_STRING => MarkValue::Str(
                        blob(|buf, len, out| {
                            b.FPDFPageObjMark_GetParamBlobValue(m, &key, buf, len, out)
                        })
                        .map(|raw| decode_text_string(&raw))
                        .unwrap_or_default(),
                    ),
                    OBJECT_BOOLEAN => MarkValue::Other("bool"),
                    // Names: the blob call refuses them, and with chromium/8179 the string
                    // call fails too (`/Subtype /Header` comes back as Other("name"),
                    // achados 007 and 009). Tried anyway, for a PDFium that accepts them.
                    // The page content stream itself is not reachable through PDFium's
                    // API, so there is no safe fallback without our own PDF parser.
                    OBJECT_NAME => utf16_out(|buf, len, out| {
                        b.FPDFPageObjMark_GetParamStringValue(m, &key, buf, len, out)
                    })
                    .map_or(MarkValue::Other("name"), MarkValue::Name),
                    OBJECT_ARRAY => MarkValue::Other("array"),
                    OBJECT_DICTIONARY => MarkValue::Other("dict"),
                    OBJECT_REFERENCE => MarkValue::Other("ref"),
                    _ => MarkValue::Other("?"),
                };
                Some((key, value))
            })
            .collect();
        Mark { name, params }
    }
}

unsafe fn read_elem(b: &dyn PdfiumLibraryBindings, e: FPDF_STRUCTELEMENT, depth: usize) -> Elem {
    unsafe {
        let kind = utf16(|buf, len| b.FPDF_StructElement_GetType(e, buf, len)).unwrap_or_default();
        let alt = utf16(|buf, len| b.FPDF_StructElement_GetAltText(e, buf, len));
        let actual_text = utf16(|buf, len| b.FPDF_StructElement_GetActualText(e, buf, len));
        let expansion = utf16(|buf, len| b.FPDF_StructElement_GetExpansion(e, buf, len));
        let mcids = (0..b.FPDF_StructElement_GetMarkedContentIdCount(e).max(0))
            .map(|i| b.FPDF_StructElement_GetMarkedContentIdAtIndex(e, i))
            .collect();
        let children = if depth >= MAX_DEPTH {
            Vec::new()
        } else {
            (0..b.FPDF_StructElement_CountChildren(e).max(0))
                .filter_map(|i| {
                    let c = b.FPDF_StructElement_GetChildAtIndex(e, i);
                    (!c.is_null()).then(|| read_elem(b, c, depth + 1))
                })
                .collect()
        };
        Elem {
            kind,
            alt,
            actual_text,
            expansion,
            mcids,
            children,
        }
    }
}

/// Calls a PDFium "fill a UTF-16LE buffer" function (two-call protocol: size, then data).
fn utf16(f: impl Fn(*mut c_void, c_ulong) -> c_ulong) -> Option<String> {
    let bytes = f(std::ptr::null_mut(), 0) as usize;
    if bytes <= 2 {
        return None;
    }
    let mut buf = vec![0u16; bytes / 2];
    f(buf.as_mut_ptr() as *mut c_void, bytes as c_ulong);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    let s = String::from_utf16_lossy(&buf);
    (!s.is_empty()).then_some(s)
}

/// Calls a PDFium "fill a byte buffer, report the needed size through an out pointer"
/// function and returns the raw bytes.
fn blob(f: impl Fn(*mut u8, c_ulong, *mut c_ulong) -> FPDF_BOOL) -> Option<Vec<u8>> {
    let mut needed: c_ulong = 0;
    if f(std::ptr::null_mut(), 0, &mut needed) == 0 {
        return None;
    }
    let mut buf = vec![0u8; needed as usize];
    if needed > 0 {
        let mut got: c_ulong = 0;
        if f(buf.as_mut_ptr(), needed, &mut got) == 0 {
            return None;
        }
        buf.truncate(got.min(needed) as usize);
    }
    Some(buf)
}

/// Decodes a PDF text string (ISO 32000-2 §7.9.2.2): UTF-16BE with a `FE FF` BOM, UTF-8
/// with an `EF BB BF` BOM (PDF 2.0), otherwise PDFDocEncoding.
pub fn decode_text_string(raw: &[u8]) -> String {
    if let Some(rest) = raw.strip_prefix(&[0xFE, 0xFF]) {
        let units: Vec<u16> = rest
            .chunks_exact(2)
            .map(|p| u16::from_be_bytes([p[0], p[1]]))
            .collect();
        return String::from_utf16_lossy(&units);
    }
    if let Some(rest) = raw.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    raw.iter().map(|&c| pdf_doc_char(c)).collect()
}

/// PDFDocEncoding (ISO 32000-2 Annex D.2). It equals Latin-1 except for 0x18–0x1F,
/// 0x80–0xA0 and the undefined 0x7F, 0x9F, 0xAD.
fn pdf_doc_char(c: u8) -> char {
    const LOW: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
    const HIGH: [char; 33] = [
        '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚',
        '™', 'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{FFFD}', '€',
    ];
    match c {
        0x18..=0x1F => LOW[(c - 0x18) as usize],
        0x80..=0xA0 => HIGH[(c - 0x80) as usize],
        0x7F | 0xAD => '\u{FFFD}',
        _ => c as char,
    }
}

/// Same as [`utf16`] for the `FPDFPageObjMark_*` protocol: the needed size in bytes comes
/// back through an out pointer and the result is an FPDF_BOOL. Unlike [`utf16`], an empty
/// string is returned as `Some("")`: an empty ActualText is meaningful (it hides a glyph).
fn utf16_out(f: impl Fn(*mut u16, c_ulong, *mut c_ulong) -> FPDF_BOOL) -> Option<String> {
    let mut needed: c_ulong = 0;
    if f(std::ptr::null_mut(), 0, &mut needed) == 0 {
        return None;
    }
    if needed < 2 {
        return Some(String::new());
    }
    let mut buf = vec![0u16; needed as usize / 2];
    let mut got: c_ulong = 0;
    if f(buf.as_mut_ptr(), needed, &mut got) == 0 {
        return None;
    }
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Some(String::from_utf16_lossy(&buf))
}

#[cfg(test)]
mod tests {
    use super::{decode_text_string, fnv1a};

    #[test]
    fn fnv1a_reference_values() {
        // Published FNV-1a 64 test vectors.
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn text_string_utf16be_with_bom() {
        // Chrome's soft hyphen and Typst's "letter + soft hyphen" ActualText (achado 007).
        assert_eq!(decode_text_string(&[0xFE, 0xFF, 0x00, 0xAD]), "\u{AD}");
        assert_eq!(
            decode_text_string(&[0xFE, 0xFF, 0x00, 0x61, 0x00, 0xAD]),
            "a\u{AD}"
        );
        // Surrogate-free BMP pair plus variation selector (Chrome footnote back-link).
        assert_eq!(
            decode_text_string(&[0xFE, 0xFF, 0x21, 0xA9, 0xFE, 0x0E]),
            "\u{21A9}\u{FE0E}"
        );
    }

    #[test]
    fn text_string_pdfdoc_and_utf8() {
        assert_eq!(decode_text_string(b"fi"), "fi");
        assert_eq!(decode_text_string(b"-"), "-");
        assert_eq!(decode_text_string(&[0x93, 0xE1]), "\u{FB01}á");
        assert_eq!(decode_text_string(&[0xEF, 0xBB, 0xBF, 0xC3, 0xA1]), "á");
        assert_eq!(decode_text_string(&[]), "");
    }
}
