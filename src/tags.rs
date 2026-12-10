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
    /// Attributes (`/A`), one entry per key, in PDFium's order: (owner `/O`, key, value).
    /// Tables use owner `Table` for `/ColSpan`, `/RowSpan`, `/Scope` (ISO 32000-1 §14.8.5.7).
    pub attrs: Vec<Attr>,
}

/// One structure attribute (achado 029).
#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    /// The `/O` of its attribute dictionary (`Table`, `Layout`, `List`…), when readable.
    pub owner: Option<String>,
    pub key: String,
    pub value: MarkValue,
}

impl Elem {
    /// Number value of attribute `key` with owner `owner` (or no readable owner).
    pub fn num_attr(&self, owner: &str, key: &str) -> Option<f32> {
        self.attrs
            .iter()
            .filter(|a| a.key == key && a.owner.as_deref().is_none_or(|o| o == owner))
            .find_map(|a| match a.value {
                MarkValue::Int(v) => Some(v as f32),
                MarkValue::Num(v) => Some(v),
                _ => None,
            })
    }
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
    /// A real number (structure attributes; mark params are read as integers).
    Num(f32),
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
    #[cfg(test)]
    pub fn open(b: &'a dyn PdfiumLibraryBindings, path: &str) -> Option<Self> {
        Self::open_with_password(b, path, None)
    }

    /// [`Self::open`] for an encrypted file (`--password`).
    pub fn open_with_password(
        b: &'a dyn PdfiumLibraryBindings,
        path: &str,
        password: Option<&str>,
    ) -> Option<Self> {
        let doc = unsafe { b.FPDF_LoadDocument(path, password) };
        (!doc.is_null()).then_some(RawDoc { b, doc })
    }

    /// The standard security handler's revision (2–6), `None` when the file is not
    /// encrypted (PDFium returns -1), and the permission flags (`/P`) in effect for
    /// this handle: PDFium grants every bit when there is no encryption
    /// (`0xFFFF_FFFF`) or the owner password opened the file (`0xFFFF_FFFC`, measured:
    /// bits 1–2 are reserved and stay 0); `user_permissions` are the flags as written,
    /// whichever password opened it (finding 036).
    pub fn security(&self) -> crate::engine::Security {
        let (b, doc) = (self.b, self.doc);
        let revision = unsafe { b.FPDF_GetSecurityHandlerRevision(doc) };
        // `c_ulong` is 32 bits on Windows and 64 on Unix; `/P` is a 32-bit field.
        let permissions = unsafe { b.FPDF_GetDocPermissions(doc) };
        let user_permissions = unsafe { b.FPDF_GetDocUserPermissions(doc) };
        crate::engine::Security {
            revision: u8::try_from(revision).ok(),
            permissions: low32(permissions),
            user_permissions: low32(user_permissions),
        }
    }

    pub fn is_tagged(&self) -> bool {
        unsafe { self.b.FPDFCatalog_IsTagged(self.doc) != 0 }
    }

    /// The catalog's `/Lang` (`en-US`, `pt-BR`), when present and not empty. It is the
    /// document's default language only: structure elements and spans may override it.
    pub fn language(&self) -> Option<String> {
        let (b, doc) = (self.b, self.doc);
        utf16(|buf, len| unsafe { b.FPDFCatalog_GetLanguage(doc, buf as *mut FPDF_WCHAR, len) })
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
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
        self.walk_images(page, true)
    }

    /// Same walk as [`Self::page_images`] without the debug-only work (no rasterization,
    /// no decoded length, no bitmap format): what image export needs (achado 016).
    pub fn page_image_objects(&self, page: &RawPage) -> Vec<ImageInfo> {
        self.walk_images(page, false)
    }

    fn walk_images(&self, page: &RawPage, debug: bool) -> Vec<ImageInfo> {
        let mut walk = ImageWalk {
            b: self.b,
            doc: self.doc,
            page: page.page,
            debug,
            form_bounds: None,
            out: Vec::new(),
        };
        unsafe {
            let n = self.b.FPDFPage_CountObjects(page.page).max(0);
            for i in 0..n {
                let obj = self.b.FPDFPage_GetObject(page.page, i);
                walk.form_bounds = if is_form(self.b, obj) {
                    content_bounds(self.b, obj, 0)
                } else {
                    None
                };
                walk.visit(obj, vec![i as usize], -1, false, 0);
            }
        }
        walk.out
    }

    /// The stored stream of the image object at `path` (filters not applied).
    pub fn image_raw_data(&self, page: &RawPage, path: &[usize]) -> Vec<u8> {
        let b = self.b;
        unsafe {
            match object_at(b, page.page, path) {
                Some(obj) if b.FPDFPageObj_GetType(obj) == PAGEOBJ_IMAGE => {
                    sized_bytes(|buf, len| b.FPDFImageObj_GetImageDataRaw(obj, buf, len))
                }
                _ => Vec::new(),
            }
        }
    }

    /// Pixels of the image object at `path` from FPDFImageObj_GetBitmap: native size,
    /// colour space converted, no mask, no matrix (achado 015, item 2). None when PDFium
    /// cannot decode it or it has more than `max_pixels` pixels.
    pub fn image_pixels(
        &self,
        page: &RawPage,
        path: &[usize],
        max_pixels: u64,
    ) -> Option<NativePixels> {
        let b = self.b;
        unsafe {
            let obj = object_at(b, page.page, path)?;
            if b.FPDFPageObj_GetType(obj) != PAGEOBJ_IMAGE {
                return None;
            }
            let (mut pw, mut ph) = (0u32, 0u32);
            if b.FPDFImageObj_GetImagePixelSize(obj, &mut pw, &mut ph) == 0
                || u64::from(pw) * u64::from(ph) > max_pixels
            {
                return None;
            }
            let bm = b.FPDFImageObj_GetBitmap(obj);
            if bm.is_null() {
                return None;
            }
            let px = bitmap_pixels(b, bm);
            b.FPDFBitmap_Destroy(bm);
            px
        }
    }
}

impl RawDoc<'_> {
    /// The image object at `path` rendered with its own masks (`/SMask`, `/Mask`) at its
    /// **native** pixel size, as RGBA (achado 016, "Máscara e alfa").
    ///
    /// `FPDFImageObj_GetRenderedBitmap` sizes its output from the object's matrix (1 px
    /// per point: 72 dpi, achado 015, item 2), so the matrix is set to `[w 0 0 h 0 0]`
    /// for the call: the image is drawn 1:1, pixel on pixel (colours equal `GetBitmap`'s
    /// on every corpus image), and only the mask is new. The call also applies the
    /// object's **clip path** (USGS p. 2: InDesign's rounded frame left a 2 px transparent
    /// border on two photos without any mask), which is page geometry, not image data: the
    /// clip is scaled [`CLIP_NEUTRAL_SCALE`] times about its centre for the call, so it
    /// covers the whole image. Matrix and clip are restored before returning. This mutates
    /// the raw document only, never the one rendered or read for text. None when PDFium
    /// cannot render it, the size is over `max_pixels`, or the bitmap is not `w × h`.
    pub fn image_rendered_native(
        &self,
        page: &RawPage,
        path: &[usize],
        max_pixels: u64,
    ) -> Option<NativePixels> {
        let b = self.b;
        unsafe {
            let obj = object_at(b, page.page, path)?;
            if b.FPDFPageObj_GetType(obj) != PAGEOBJ_IMAGE {
                return None;
            }
            let (mut pw, mut ph) = (0u32, 0u32);
            if b.FPDFImageObj_GetImagePixelSize(obj, &mut pw, &mut ph) == 0
                || pw == 0
                || ph == 0
                || u64::from(pw) * u64::from(ph) > max_pixels
                // The sides go through f32, exact only up to 2^24.
                || pw > 1 << 24
                || ph > 1 << 24
            {
                return None;
            }
            let mut saved = FS_MATRIX {
                a: 0.0,
                b: 0.0,
                c: 0.0,
                d: 0.0,
                e: 0.0,
                f: 0.0,
            };
            if b.FPDFPageObj_GetMatrix(obj, &mut saved) == 0 {
                return None;
            }
            let native = FS_MATRIX {
                a: pw as f32,
                b: 0.0,
                c: 0.0,
                d: ph as f32,
                e: 0.0,
                f: 0.0,
            };
            if b.FPDFPageObj_SetMatrix(obj, &native) == 0 {
                return None;
            }
            let centre = clip_centre(b, obj);
            if let Some((cx, cy)) = centre {
                let k = CLIP_NEUTRAL_SCALE;
                b.FPDFPageObj_TransformClipPath(obj, k, 0.0, 0.0, k, cx - k * cx, cy - k * cy);
            }
            let bm = b.FPDFImageObj_GetRenderedBitmap(self.doc, page.page, obj);
            // Restore before anything can return: later calls (bounds, other images of a
            // form) must see the document as it was. The clip comes back within ~1e-4 pt
            // (f32 points scaled up and down).
            if let Some((cx, cy)) = centre {
                let k = 1.0 / CLIP_NEUTRAL_SCALE;
                b.FPDFPageObj_TransformClipPath(obj, k, 0.0, 0.0, k, cx - k * cx, cy - k * cy);
            }
            b.FPDFPageObj_SetMatrix(obj, &saved);
            if bm.is_null() {
                return None;
            }
            let px = bitmap_pixels(b, bm);
            b.FPDFBitmap_Destroy(bm);
            px.filter(|p| p.width == pw && p.height == ph && p.channels == 4)
        }
    }
}

impl RawPage<'_> {
    /// Index of the page's only drawing, when the page (`/Rotate 0`) holds one top-level
    /// image object drawn upright (`b = c = 0`, `a > 0`, `d > 0`) and otherwise only text
    /// objects: the shape of a scanned page whose JPEG can be copied as the page image
    /// (achado 017, "Cópia do JPEG"). Paths, shadings, forms or a second image (strips)
    /// give None: the page is rendered then. Whether the text is visible is the caller's
    /// business (furniture only, from the classification).
    pub fn sole_image(&self) -> Option<usize> {
        let b = self.b;
        unsafe {
            if b.FPDFPage_GetRotation(self.page) != 0 {
                return None;
            }
            let mut image = None;
            for i in 0..b.FPDFPage_CountObjects(self.page).max(0) {
                let obj = b.FPDFPage_GetObject(self.page, i);
                if obj.is_null() {
                    return None;
                }
                match b.FPDFPageObj_GetType(obj) {
                    PAGEOBJ_TEXT => {}
                    PAGEOBJ_IMAGE if image.is_none() => image = Some((i, obj)),
                    _ => return None,
                }
            }
            let (i, obj) = image?;
            let mut m = FS_MATRIX {
                a: 0.0,
                b: 0.0,
                c: 0.0,
                d: 0.0,
                e: 0.0,
                f: 0.0,
            };
            let upright = b.FPDFPageObj_GetMatrix(obj, &mut m) != 0
                && m.b == 0.0
                && m.c == 0.0
                && m.a > 0.0
                && m.d > 0.0;
            if !upright {
                return None;
            }
            usize::try_from(i).ok()
        }
    }
}

/// Scale applied to an image's clip path while measuring its mask
/// ([`RawDoc::image_rendered_native`]). A clip 1 pt wide becomes 10 000 pt, wider than any
/// image the pixel cap lets through at 1 px per point in either coordinate reading.
const CLIP_NEUTRAL_SCALE: f64 = 1e4;

/// Centre of the bounding box of the object's clip path points, None without a clip.
unsafe fn clip_centre(b: &dyn PdfiumLibraryBindings, obj: FPDF_PAGEOBJECT) -> Option<(f64, f64)> {
    unsafe {
        let clip = b.FPDFPageObj_GetClipPath(obj);
        if clip.is_null() {
            return None;
        }
        let mut bb: Option<[f32; 4]> = None;
        for p in 0..b.FPDFClipPath_CountPaths(clip).clamp(0, 1024) {
            for k in 0..b.FPDFClipPath_CountPathSegments(clip, p).clamp(0, 1 << 16) {
                let seg = b.FPDFClipPath_GetPathSegment(clip, p, k);
                let (mut x, mut y) = (0f32, 0f32);
                if seg.is_null()
                    || b.FPDFPathSegment_GetPoint(seg, &mut x, &mut y) == 0
                    || !x.is_finite()
                    || !y.is_finite()
                {
                    continue;
                }
                bb = Some(match bb {
                    None => [x, y, x, y],
                    Some(r) => [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)],
                });
            }
        }
        let r = bb?;
        Some((
            (f64::from(r[0]) + f64::from(r[2])) / 2.0,
            (f64::from(r[1]) + f64::from(r[3])) / 2.0,
        ))
    }
}

/// Decoded pixels, packed rows, 8 bits per channel: 1 = grey, 3 = RGB, 4 = RGBA.
#[derive(Clone, Debug, PartialEq)]
pub struct NativePixels {
    pub width: u32,
    pub height: u32,
    pub channels: u8,
    pub data: Vec<u8>,
}

/// Copies a PDFium bitmap (BGR-ordered, `stride` bytes per row) into packed RGB/RGBA/grey.
unsafe fn bitmap_pixels(b: &dyn PdfiumLibraryBindings, bm: FPDF_BITMAP) -> Option<NativePixels> {
    unsafe {
        let (w, h) = (b.FPDFBitmap_GetWidth(bm), b.FPDFBitmap_GetHeight(bm));
        let (w, h) = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
        let stride = usize::try_from(b.FPDFBitmap_GetStride(bm)).ok()?;
        let (src, dst) = match b.FPDFBitmap_GetFormat(bm) {
            BITMAP_GRAY => (1, 1),
            BITMAP_BGR => (3, 3),
            BITMAP_BGRX => (4, 3),
            BITMAP_BGRA => (4, 4),
            _ => return None,
        };
        if w == 0 || h == 0 || stride < w * src {
            return None;
        }
        let buf = b.FPDFBitmap_GetBuffer_as_slice(bm);
        if buf.len() < stride * (h - 1) + w * src {
            return None;
        }
        let mut data = Vec::with_capacity(w * h * dst);
        for row in 0..h {
            let line = &buf[row * stride..row * stride + w * src];
            for px in line.chunks_exact(src) {
                match dst {
                    1 => data.push(px[0]),
                    3 => data.extend_from_slice(&[px[2], px[1], px[0]]),
                    _ => data.extend_from_slice(&[px[2], px[1], px[0], px[3]]),
                }
            }
        }
        Some(NativePixels {
            width: u32::try_from(w).ok()?,
            height: u32::try_from(h).ok()?,
            channels: dst as u8,
            data,
        })
    }
}

/// The object at `path` (`[i]` top level, `[i, j, …]` inside forms).
unsafe fn object_at(
    b: &dyn PdfiumLibraryBindings,
    page: FPDF_PAGE,
    path: &[usize],
) -> Option<FPDF_PAGEOBJECT> {
    unsafe {
        let (&first, rest) = path.split_first()?;
        let mut obj = b.FPDFPage_GetObject(page, c_int::try_from(first).ok()?);
        for &j in rest {
            if obj.is_null() || !is_form(b, obj) {
                return None;
            }
            obj = b.FPDFFormObj_GetObject(obj, c_ulong::try_from(j).ok()?);
        }
        (!obj.is_null()).then_some(obj)
    }
}

/// Union of the bounds of a form's descendants that have an area. An empty child form
/// stretches PDFium's bounds of the USGS map form to the page corner (achado 015,
/// item 5): `x=0 y=792 w=0 h=0` against children at x 141–569, y 508–757.
unsafe fn content_bounds(
    b: &dyn PdfiumLibraryBindings,
    obj: FPDF_PAGEOBJECT,
    depth: usize,
) -> Option<[f32; 4]> {
    if obj.is_null() {
        return None;
    }
    unsafe {
        if is_form(b, obj) {
            if depth >= MAX_DEPTH {
                return None;
            }
            let mut acc: Option<[f32; 4]> = None;
            for j in 0..b.FPDFFormObj_CountObjects(obj).max(0) {
                let child = b.FPDFFormObj_GetObject(obj, j as c_ulong);
                if let Some(r) = content_bounds(b, child, depth + 1) {
                    acc = Some(match acc {
                        None => r,
                        Some(a) => [
                            a[0].min(r[0]),
                            a[1].min(r[1]),
                            a[2].max(r[2]),
                            a[3].max(r[3]),
                        ],
                    });
                }
            }
            return acc;
        }
        let (mut l, mut bo, mut r, mut t) = (0f32, 0f32, 0f32, 0f32);
        if b.FPDFPageObj_GetBounds(obj, &mut l, &mut bo, &mut r, &mut t) == 0 {
            return None;
        }
        (r - l > 0.0 && t - bo > 0.0 && [l, bo, r, t].iter().all(|v| v.is_finite()))
            .then_some([l, bo, r, t])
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
const PAGEOBJ_TEXT: c_int = 1;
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
    /// For an image inside a top-level form XObject: that form's content bounds (PDF
    /// user space, left, bottom, right, top), children without area ignored.
    pub form_bounds: Option<[f32; 4]>,
    /// The object or an enclosing form is inside `/Artifact` marked content (achado
    /// 019: decorative by declaration, ISO 32000-1 § 14.8.2.2).
    pub artifact: bool,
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
    /// Also the debug-only measures (decoded length, bitmap format, rendered bitmap).
    debug: bool,
    /// [`ImageInfo::form_bounds`] of the top-level object being walked.
    form_bounds: Option<[f32; 4]>,
    out: Vec<ImageInfo>,
}

impl ImageWalk<'_> {
    unsafe fn visit(
        &mut self,
        obj: FPDF_PAGEOBJECT,
        path: Vec<usize>,
        outer_mcid: i32,
        outer_artifact: bool,
        depth: usize,
    ) {
        if obj.is_null() {
            return;
        }
        let b = self.b;
        unsafe {
            let own = b.FPDFPageObj_GetMarkedContentID(obj);
            let mcid = if own >= 0 { own } else { outer_mcid };
            let artifact = outer_artifact || has_artifact_mark(b, obj);
            if is_form(b, obj) {
                if depth < MAX_DEPTH {
                    for j in 0..b.FPDFFormObj_CountObjects(obj).max(0) {
                        let child = b.FPDFFormObj_GetObject(obj, j as c_ulong);
                        let mut p = path.clone();
                        p.push(j as usize);
                        self.visit(child, p, mcid, artifact, depth + 1);
                    }
                }
                return;
            }
            if b.FPDFPageObj_GetType(obj) != PAGEOBJ_IMAGE {
                return;
            }
            let mut info = self.image(obj, path, mcid);
            info.artifact = artifact;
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
            let debug = self.debug;
            let decoded_len = if debug {
                b.FPDFImageObj_GetImageDataDecoded(obj, std::ptr::null_mut(), 0) as usize
            } else {
                0
            };
            let bitmap = if !debug {
                None
            } else {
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
            let rendered = if !debug {
                None
            } else {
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
            let form_bounds = if path.len() > 1 {
                self.form_bounds
            } else {
                None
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
                form_bounds,
                artifact: false,
            }
        }
    }
}

/// Whether one of the object's marks is `/Artifact` (bare `BMC` or with properties).
unsafe fn has_artifact_mark(b: &dyn PdfiumLibraryBindings, obj: FPDF_PAGEOBJECT) -> bool {
    unsafe {
        (0..b.FPDFPageObj_CountMarks(obj).max(0)).any(|i| {
            let m = b.FPDFPageObj_GetMark(obj, i as c_ulong);
            !m.is_null()
                && utf16_out(|buf, len, out| b.FPDFPageObjMark_GetName(m, buf, len, out))
                    .is_some_and(|n| n == "Artifact")
        })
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
            attrs: read_attrs(b, e),
        }
    }
}

/// Every attribute of every attribute dictionary of `e` (achado 029). Numbers, names,
/// strings and booleans are read; arrays and dictionaries are only named. Names are read
/// with `FPDF_StructElement_Attr_GetStringValue`, which accepts `FPDF_OBJECT_NAME` here
/// (unlike the mark-param call, achado 007): `/Scope /Column` comes back as `Column`.
unsafe fn read_attrs(b: &dyn PdfiumLibraryBindings, e: FPDF_STRUCTELEMENT) -> Vec<Attr> {
    unsafe {
        let mut out = Vec::new();
        for i in 0..b
            .FPDF_StructElement_GetAttributeCount(e)
            .clamp(0, MAX_ATTRS)
        {
            let a = b.FPDF_StructElement_GetAttributeAtIndex(e, i);
            if a.is_null() {
                continue;
            }
            let mut dict = Vec::new();
            for k in 0..b.FPDF_StructElement_Attr_GetCount(a).clamp(0, MAX_ATTRS) {
                let Some(key) = utf8_out(|buf, len, out| {
                    b.FPDF_StructElement_Attr_GetName(a, k, buf, len, out)
                }) else {
                    continue;
                };
                // The crate turns `key` into a CString with unwrap(): a NUL would panic.
                if key.is_empty() || key.contains('\0') {
                    continue;
                }
                let v = b.FPDF_StructElement_Attr_GetValue(a, &key);
                if v.is_null() {
                    continue;
                }
                let value = match b.FPDF_StructElement_Attr_GetType(v) {
                    OBJECT_NUMBER => {
                        let mut f: f32 = 0.0;
                        if b.FPDF_StructElement_Attr_GetNumberValue(v, &mut f) != 0 && f.is_finite()
                        {
                            MarkValue::Num(f)
                        } else {
                            MarkValue::Other("number")
                        }
                    }
                    OBJECT_NAME => utf16_out_void(|buf, len, out| {
                        b.FPDF_StructElement_Attr_GetStringValue(v, buf, len, out)
                    })
                    .map_or(MarkValue::Other("name"), MarkValue::Name),
                    OBJECT_STRING => blob(|buf, len, out| {
                        b.FPDF_StructElement_Attr_GetBlobValue(v, buf as *mut c_void, len, out)
                    })
                    .map_or(MarkValue::Other("string"), |raw| {
                        MarkValue::Str(decode_text_string(&raw))
                    }),
                    OBJECT_BOOLEAN => {
                        let mut f: FPDF_BOOL = 0;
                        if b.FPDF_StructElement_Attr_GetBooleanValue(v, &mut f) != 0 {
                            MarkValue::Int(f)
                        } else {
                            MarkValue::Other("bool")
                        }
                    }
                    OBJECT_ARRAY => MarkValue::Other("array"),
                    OBJECT_DICTIONARY => MarkValue::Other("dict"),
                    _ => MarkValue::Other("?"),
                };
                dict.push((key, value));
            }
            let owner = dict.iter().find_map(|(k, v)| match v {
                MarkValue::Name(n) if k == "O" => Some(n.clone()),
                _ => None,
            });
            out.extend(
                dict.into_iter()
                    .filter(|(k, _)| k != "O")
                    .map(|(key, value)| Attr {
                        owner: owner.clone(),
                        key,
                        value,
                    }),
            );
        }
        out
    }
}

/// Bound on attribute dictionaries per element and keys per dictionary (untrusted counts).
const MAX_ATTRS: c_int = 256;

/// `FPDF_StructElement_Attr_GetName`: the key comes back as a NUL-terminated byte string
/// (ASCII for names in practice), the needed size through an out pointer.
fn utf8_out(f: impl Fn(*mut c_void, c_ulong, *mut c_ulong) -> FPDF_BOOL) -> Option<String> {
    let mut needed: c_ulong = 0;
    if f(std::ptr::null_mut(), 0, &mut needed) == 0 || needed == 0 {
        return None;
    }
    let mut buf = vec![0u8; needed as usize];
    let mut got: c_ulong = 0;
    if f(buf.as_mut_ptr() as *mut c_void, needed, &mut got) == 0 {
        return None;
    }
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// [`utf16_out`] for the `*mut c_void` buffer flavour of the struct-attribute calls.
fn utf16_out_void(f: impl Fn(*mut c_void, c_ulong, *mut c_ulong) -> FPDF_BOOL) -> Option<String> {
    utf16_out(|buf, len, out| f(buf as *mut c_void, len, out))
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
            .as_chunks::<2>()
            .0
            .iter()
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

/// Environment variable that keeps PDFium's system font lookup (the old behaviour).
pub const SYSTEM_FONTS_ENV: &str = "PDFSIFT_SYSTEM_FONTS";

unsafe extern "C" fn fi_release(_: *mut FPDF_SYSFONTINFO) {}
unsafe extern "C" fn fi_enum(_: *mut FPDF_SYSFONTINFO, _: *mut c_void) {}
unsafe extern "C" fn fi_map(
    _: *mut FPDF_SYSFONTINFO,
    _: c_int,
    _: FPDF_BOOL,
    _: c_int,
    _: c_int,
    _: *const std::os::raw::c_char,
    _: *mut FPDF_BOOL,
) -> *mut c_void {
    std::ptr::null_mut()
}
unsafe extern "C" fn fi_get(
    _: *mut FPDF_SYSFONTINFO,
    _: *const std::os::raw::c_char,
) -> *mut c_void {
    std::ptr::null_mut()
}
unsafe extern "C" fn fi_data(
    _: *mut FPDF_SYSFONTINFO,
    _: *mut c_void,
    _: std::os::raw::c_uint,
    _: *mut std::os::raw::c_uchar,
    _: c_ulong,
) -> c_ulong {
    0
}
unsafe extern "C" fn fi_name(
    _: *mut FPDF_SYSFONTINFO,
    _: *mut c_void,
    _: *mut std::os::raw::c_char,
    _: c_ulong,
) -> c_ulong {
    0
}
unsafe extern "C" fn fi_charset(_: *mut FPDF_SYSFONTINFO, _: *mut c_void) -> c_int {
    0
}
unsafe extern "C" fn fi_delete(_: *mut FPDF_SYSFONTINFO, _: *mut c_void) {}

/// Tells PDFium the machine has **no fonts**, so every font a PDF references without
/// embedding it (Arial, Times New Roman, Courier New, Helvetica...) is drawn with the
/// Foxit fonts built into PDFium itself (metric-compatible with the 14 standard fonts).
/// Without this PDFium asks the OS: GDI on Windows, `/usr/share/fonts` on Linux,
/// CoreText on macOS, and the substitute's ascent/descent (loose boxes), and its
/// widths when the PDF has no `/Widths`, differ per machine (finding 058). Must run
/// right after binding, before any document loads. Embedded fonts are not affected.
pub fn use_builtin_fonts(b: &dyn PdfiumLibraryBindings) {
    if std::env::var_os(SYSTEM_FONTS_ENV).is_some_and(|v| v != "0" && !v.is_empty()) {
        return;
    }
    // PDFium keeps the pointer for the life of the process (we never unset it), so the
    // table is leaked on purpose; this runs once, from `engine::load`.
    let info = Box::new(FPDF_SYSFONTINFO {
        version: 1,
        Release: Some(fi_release),
        EnumFonts: Some(fi_enum),
        MapFont: Some(fi_map),
        GetFont: Some(fi_get),
        GetFontData: Some(fi_data),
        GetFaceName: Some(fi_name),
        GetFontCharset: Some(fi_charset),
        DeleteFont: Some(fi_delete),
    });
    // SAFETY: the table is valid and never freed; every callback ignores its arguments.
    unsafe { b.FPDF_SetSystemFontInfo(Box::into_raw(info)) };
}

/// The low 32 bits of a C `unsigned long`, which is 32 bits on Windows and 64 on Unix
/// (`FPDF_GetDocPermissions`): `/P` is a 32-bit field. Generic over `Into<u64>` so it
/// compiles, without a lint, for both sizes.
#[allow(clippy::cast_possible_truncation)] // masked to 32 bits first
fn low32(v: impl Into<u64>) -> u32 {
    (v.into() & 0xFFFF_FFFF) as u32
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
