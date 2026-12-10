//! The page number printed on each page, for `pdfsift find`: a question about "page 23"
//! of a report means the printed folio, which is often not the page's position in the
//! file (unnumbered cover pages, front matter in roman numerals). The conversion drops
//! the folio as page furniture, so without this an agent has to re-read the page with
//! another tool to see it (round 6 of the agent experiment, `evals/agents/diario.md`).
//!
//! Sources, in order: the document's `/PageLabels` (what a viewer shows), then a
//! furniture block on the page that is a lone numeral.

use crate::layout::Page;
use crate::layout::furniture::{Furniture, Reason};

/// One entry per page of `pages`: its printed number, or None when neither source has
/// one. `labels` holds the `/PageLabels` label of each page (same order).
pub fn printed(pages: &[Page], labels: &[Option<String>]) -> Vec<Option<String>> {
    let mut found: Vec<Option<String>> =
        pages.iter().map(|p| from_furniture(&p.furniture)).collect();
    // A folio changes from page to page; a number that repeats on several pages is a
    // year or an edition in a running header. Two pages may share one (an abstract and
    // an introduction both numbered 1).
    let mut count = std::collections::HashMap::new();
    for n in found.iter().flatten() {
        *count.entry(n.clone()).or_insert(0usize) += 1;
    }
    for f in &mut found {
        if f.as_ref().is_some_and(|n| count[n] > MAX_REPEAT) {
            *f = None;
        }
    }
    found
        .into_iter()
        .enumerate()
        .map(|(i, f)| {
            labels
                .get(i)
                .and_then(|l| l.as_deref())
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .or(f)
        })
        .collect()
}

/// Pages that may print the same folio.
const MAX_REPEAT: usize = 2;

/// The lone numeral among the page's furniture blocks. When a page prints two
/// different ones (a header and a footer), the one judged a page number wins; if that
/// does not decide, none.
fn from_furniture(furniture: &[Furniture]) -> Option<String> {
    let found: Vec<(String, Reason)> = furniture
        .iter()
        .filter_map(|f| {
            let text: Vec<String> = f.block.lines.iter().map(|l| l.text()).collect();
            numeral(&text.join(" ")).map(|n| (n, f.reason))
        })
        .collect();
    let first = found.first()?;
    if found.iter().all(|(n, _)| *n == first.0) {
        return Some(first.0.clone());
    }
    let numbers: Vec<&String> = found
        .iter()
        .filter(|(_, r)| *r == Reason::PageNumber)
        .map(|(n, _)| n)
        .collect();
    match numbers.as_slice() {
        [n] => Some((*n).clone()),
        _ => None,
    }
}

/// `text` as a folio: arabic digits or a roman numeral, alone once surrounding dashes,
/// bars and brackets are trimmed (`- 23 -`, `[iv]`).
fn numeral(text: &str) -> Option<String> {
    let t = text.trim_matches(|c: char| {
        c.is_whitespace() || matches!(c, '-' | '–' | '—' | '|' | '[' | ']' | '(' | ')')
    });
    let arabic = !t.is_empty() && t.len() <= 5 && t.chars().all(|c| c.is_ascii_digit());
    let roman = !t.is_empty()
        && t.len() <= 8
        && (t.chars().all(|c| "ivxlcdm".contains(c)) || t.chars().all(|c| "IVXLCDM".contains(c)));
    (arabic || roman).then(|| t.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numerals_are_digits_or_roman_alone() {
        assert_eq!(numeral("23").as_deref(), Some("23"));
        assert_eq!(numeral("- 23 -").as_deref(), Some("23"));
        assert_eq!(numeral("[iv]").as_deref(), Some("iv"));
        assert_eq!(numeral("XII").as_deref(), Some("XII"));
        assert_eq!(numeral("Page 23"), None);
        assert_eq!(numeral("2024"), Some("2024".into()));
        assert_eq!(numeral("Mix"), None);
        assert_eq!(numeral(""), None);
    }
}
