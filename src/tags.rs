//! Reads the tagged-PDF structure tree through PDFium's raw C API.
//!
//! `pdfium-render` 0.9.6 exposes `PdfPage::structure_tree()` only as an opaque handle,
//! and does not expose marked-content IDs of page objects. As a workaround we open a
//! second, raw handle to the same file and walk the tree with the C functions.

use std::ffi::c_void;
use std::os::raw::{c_int, c_ulong};

use pdfium_render::prelude::*;

/// A node of the structure tree for one page.
pub struct Elem {
    pub kind: String,
    pub alt: Option<String>,
    pub actual_text: Option<String>,
    pub mcids: Vec<i32>,
    pub children: Vec<Elem>,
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

unsafe fn read_elem(b: &dyn PdfiumLibraryBindings, e: FPDF_STRUCTELEMENT, depth: usize) -> Elem {
    unsafe {
        let kind = utf16(|buf, len| b.FPDF_StructElement_GetType(e, buf, len)).unwrap_or_default();
        let alt = utf16(|buf, len| b.FPDF_StructElement_GetAltText(e, buf, len));
        let actual_text = utf16(|buf, len| b.FPDF_StructElement_GetActualText(e, buf, len));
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
