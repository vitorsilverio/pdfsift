//! `/Link` annotations with a URI action (achado 022). Extraction only: matching the
//! links to the words is pure and lives in [`crate::inline`].
//!
//! Internal links (GoTo actions and `/Dest` destinations: citations, footnote calls,
//! cross-references) are not returned: the text already says what they point to (`[12]`,
//! `Fig. 3`, `¹`), and a `(p. N)` after each one would cost tokens on every citation of
//! a paper (2502.12447 has 103 of them) for little use to the reader.

use pdfium_render::prelude::*;

use crate::layout::Rect;

/// A link to an external resource on one page.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    /// 1-based page number.
    pub page: usize,
    /// The annotation's `/Rect`, top-origin.
    pub rect: Rect,
    pub uri: String,
}

/// URI schemes that are emitted. Anything else (`javascript:`, `file:`, `launch`-style
/// URIs) comes from untrusted input and would be an active link in the reader's
/// Markdown viewer, so the text stays plain.
const SCHEMES: &[&str] = &["http://", "https://", "mailto:", "ftp://"];

/// Whether `uri` may become a Markdown link: a known scheme, no whitespace or control
/// characters, and a sane length.
pub fn safe_uri(uri: &str) -> bool {
    let lower = uri.to_ascii_lowercase();
    SCHEMES
        .iter()
        .any(|s| lower.starts_with(s) && uri.len() > s.len())
        && uri.len() <= 2048
        && !uri.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// The URI links of one page, in annotation order. Links whose rect PDFium cannot read,
/// or whose rect is not finite, are skipped.
pub fn page_links(page: &PdfPage, number: usize, fr: &crate::layout::frame::Frame) -> Vec<Link> {
    let mut out = Vec::new();
    for link in page.links().iter() {
        let Some(uri) = link
            .action()
            .and_then(|a| a.as_uri_action().and_then(|u| u.uri().ok()))
        else {
            continue;
        };
        let uri = uri.trim().to_string();
        if !safe_uri(&uri) {
            continue;
        }
        let Ok(r) = link.rect() else { continue };
        let v = [
            r.left().value,
            r.top().value,
            r.right().value,
            r.bottom().value,
        ];
        if !v.iter().all(|x| x.is_finite()) {
            continue;
        }
        out.push(Link {
            page: number,
            rect: fr.rect(v[0], v[3], v[2], v[1]),
            uri,
        });
    }
    out
}

/// The URI links of every page of `doc`, placed in each page's layout frame
/// ([`crate::layout::Page::frame`], achado 037; upright when `pages` lacks the page).
pub fn document_links(doc: &PdfDocument, pages: &[crate::layout::Page]) -> Vec<Link> {
    doc.pages()
        .iter()
        .enumerate()
        .flat_map(|(i, page)| {
            let fr = pages
                .get(i)
                .map_or_else(|| crate::layout::extract::page_frame(&page), |p| p.frame);
            page_links(&page, i + 1, &fr)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_schemes_are_safe() {
        assert!(safe_uri("https://github.com/vitorsilverio/pdfsift"));
        assert!(safe_uri("mailto:etanel@ntu.edu.sg"));
        assert!(safe_uri("HTTP://EXAMPLE.COM"));
        assert!(!safe_uri("javascript:alert(1)"));
        assert!(!safe_uri("file:///etc/passwd"));
        assert!(!safe_uri("https://a b"));
        assert!(!safe_uri("https://"));
        assert!(!safe_uri("mailto:"));
        assert!(!safe_uri("relative/path.html"));
    }
}
