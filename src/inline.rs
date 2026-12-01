//! Inline Markdown (achado 022): emphasis, inline code and links over the joined text
//! of a paragraph, heading, list item or table cell.
//!
//! Pure: the input is the item's text one char at a time with the attributes of the
//! word each char comes from ([`crate::markdown`] builds it while joining lines, so
//! de-hyphenation and the plain text stay exactly as before). Rules:
//!
//! - Separators (spaces between words and lines) take an attribute only when the words
//!   on both sides have it, so spaces sit outside the markers (`**word** next`).
//! - An emphasis that covers every letter of the item is dropped: a bold heading is
//!   already a heading, a fully bold or italic paragraph is a pseudo-heading, a caption
//!   or a quote, and the markers would only cost tokens.
//! - An emphasis run without a letter or digit (a bold `,`, an italic `−`) is dropped.
//! - Markers that CommonMark would not read as emphasis (a run starting with
//!   punctuation right after a letter, or one closing where another opens) are
//!   dropped: the text stays plain rather than showing stray `*`.
//! - A link whose text is its own URI (spaces removed, scheme and trailing `/` ignored)
//!   stays a bare URL; when the text was broken by a line break (`https://x.org/ a`),
//!   the spaces go, since the annotation proves they are not in the URL.
//! - Code spans take a fence longer than any backtick run inside; nothing is escaped in
//!   them.

use crate::markdown::escape_flags;

/// Attributes of one char of the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Attr<'a> {
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) code: bool,
    /// URI of the `/Link` annotation over the char ([`crate::links`]).
    pub(crate) link: Option<&'a str>,
}

/// A char of the joined text: `Some` for a char of a word, `None` for a separator the
/// joining inserted (a space between words or lines).
pub(crate) type RichChar<'a> = (char, Option<Attr<'a>>);

/// What kind of item the text belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Context {
    /// Paragraphs and list items.
    Body,
    /// A heading: a code span covering the whole heading is dropped too.
    Heading,
    /// A table cell. Whole-item emphasis is decided per row ([`row_style`]): a bold
    /// header row is the header's style, but one bold cell in a body row is emphasis
    /// (`rich-text`: `importante` in the `Exemplo` column).
    Cell { bold: bool, italic: bool },
}

/// Whether every letter of a table row (all its cells) is bold, and italic.
pub(crate) fn row_style(cells: &[Vec<RichChar>]) -> (bool, bool) {
    let mut letters = cells
        .iter()
        .flatten()
        .filter(|(c, _)| c.is_alphabetic())
        .filter_map(|(_, a)| *a)
        .peekable();
    if letters.peek().is_none() {
        return (false, false);
    }
    let (mut bold, mut italic) = (true, true);
    for a in letters {
        bold &= a.bold && !a.code;
        italic &= a.italic && !a.code;
    }
    (bold, italic)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dim {
    Bold,
    Italic,
}

fn get(a: &Attr, d: Dim) -> bool {
    match d {
        Dim::Bold => a.bold,
        Dim::Italic => a.italic,
    }
}

fn set(a: &mut Attr, d: Dim, v: bool) {
    match d {
        Dim::Bold => a.bold = v,
        Dim::Italic => a.italic = v,
    }
}

/// CommonMark's Unicode punctuation, approximately: neither alphanumeric nor space.
fn punct(c: Option<char>) -> bool {
    c.is_some_and(|c| !c.is_alphanumeric() && !c.is_whitespace())
}

fn space(c: Option<char>) -> bool {
    c.is_none_or(char::is_whitespace)
}

/// Maximal ranges where `f` holds.
fn ranges(n: usize, f: impl Fn(usize) -> bool) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if !f(i) {
            i += 1;
            continue;
        }
        let s = i;
        while i < n && f(i) {
            i += 1;
        }
        out.push((s, i));
    }
    out
}

/// Comparable form of a URL or of the text shown for it.
fn url_key(s: &str) -> String {
    let mut t: String = s
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    for p in ["mailto:", "https://", "http://", "ftp://", "www."] {
        if let Some(r) = t.strip_prefix(p) {
            t = r.to_string();
        }
    }
    t.trim_end_matches('/').to_string()
}

/// Renders `text` as inline Markdown (escaped; block-start escaping is the caller's).
pub(crate) fn render<'a>(text: &[RichChar<'a>], ctx: Context) -> String {
    // 1. Bare URLs: a link over its own URI keeps only the text, without line-break
    //    spaces.
    let mut chars: Vec<char> = Vec::with_capacity(text.len());
    let mut given: Vec<Option<Attr>> = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let link = text[i].1.and_then(|a| a.link);
        let Some(uri) = link else {
            chars.push(text[i].0);
            given.push(text[i].1);
            i += 1;
            continue;
        };
        // The run of chars under this link, separators between them included.
        let mut end = i;
        let mut last_word = i;
        while end < text.len() {
            match text[end].1 {
                Some(a) if a.link == Some(uri) => last_word = end,
                None => {}
                Some(_) => break,
            }
            end += 1;
        }
        let end = last_word + 1;
        // Punctuation after the URL can sit inside the rect (`etanel@ntu.edu.sg,`).
        let mut core = end;
        while core > i && matches!(text[core - 1].0, ',' | '.' | ';' | ':' | ')') {
            core -= 1;
        }
        let shown: String = text[i..core].iter().map(|(c, _)| *c).collect();
        let plain = |a: &Option<Attr<'a>>| {
            a.map(|a| Attr {
                link: None,
                code: false,
                ..a
            })
        };
        let (key, uri_key) = (url_key(&shown), url_key(uri));
        if key == uri_key {
            for (c, a) in text[i..end].iter().filter(|(c, _)| !c.is_whitespace()) {
                chars.push(*c);
                given.push(plain(a));
            }
        } else if !key.is_empty() && key.replace('-', "") == uri_key.replace('-', "") {
            // A hyphen of the URL lost at a line break (`streamflow-` / `information`
            // read as one word, USGS): the annotation has the real URL.
            let a = plain(&text[i].1);
            let shown_uri = uri.strip_prefix("mailto:").unwrap_or(uri);
            for c in shown_uri.chars() {
                chars.push(c);
                given.push(a);
            }
            for (c, a) in &text[core..end] {
                chars.push(*c);
                given.push(plain(a));
            }
        } else {
            for (c, a) in &text[i..end] {
                chars.push(*c);
                given.push(*a);
            }
        }
        i = end;
    }
    let n = chars.len();

    // 2. Separators: an attribute only when both neighbouring words have it.
    let mut attrs: Vec<Attr> = Vec::with_capacity(n);
    let mut prev: Option<Attr> = None;
    for k in 0..n {
        let a = match given[k] {
            Some(a) => a,
            None => {
                let next = given[k + 1..].iter().flatten().next();
                match (prev, next) {
                    (Some(p), Some(q)) => Attr {
                        bold: p.bold && q.bold,
                        italic: p.italic && q.italic,
                        code: p.code && q.code,
                        link: if p.link == q.link { p.link } else { None },
                    },
                    _ => Attr::default(),
                }
            }
        };
        if given[k].is_some() {
            prev = Some(a);
        }
        attrs.push(a);
    }
    let is_sep = |k: usize| given[k].is_none();

    // 3. Code is never emphasised inside (a bold mono keyword stays a code span).
    for a in attrs.iter_mut().filter(|a| a.code) {
        a.bold = false;
        a.italic = false;
    }

    // 4. Emphasis over every letter of the item is the item's style, not emphasis.
    let letters: Vec<usize> = (0..n).filter(|&k| chars[k].is_alphabetic()).collect();
    // In a cell the row decides, also for a cell without letters (`2023` under a bold
    // multi-level header, achado 029).
    if !letters.is_empty() || matches!(ctx, Context::Cell { .. }) {
        for d in [Dim::Bold, Dim::Italic] {
            let whole = match (ctx, d) {
                (Context::Cell { bold, .. }, Dim::Bold) => bold,
                (Context::Cell { italic, .. }, Dim::Italic) => italic,
                _ => letters.iter().all(|&k| get(&attrs[k], d)),
            };
            if whole {
                attrs.iter_mut().for_each(|a| set(a, d, false));
            }
        }
        if ctx == Context::Heading && letters.iter().all(|&k| attrs[k].code) {
            attrs.iter_mut().for_each(|a| a.code = false);
        }
    }

    // 5. Runs CommonMark could not read, or not worth markers.
    for d in [Dim::Bold, Dim::Italic] {
        for (s, e) in ranges(n, |k| get(&attrs[k], d)) {
            let at = |k: Option<usize>| k.and_then(|k| chars.get(k).copied());
            let (before, first) = (at(s.checked_sub(1)), at(Some(s)));
            let (last, after) = (at(e.checked_sub(1)), at(Some(e)));
            let left_flanking = !space(first) && (!punct(first) || space(before) || punct(before));
            let right_flanking = !space(last) && (!punct(last) || space(after) || punct(after));
            let wordy = chars[s..e].iter().any(|c| c.is_alphanumeric());
            // Another emphasis closing exactly where this one opens (`**a***b*`), or
            // opening where this one closes, glued without a space.
            // `k` → `l`: does another dimension close (`on` = false) or open (`on` = true)?
            let other = |k: usize, l: usize, on: bool| {
                [Dim::Bold, Dim::Italic]
                    .iter()
                    .any(|&o| o != d && get(&attrs[k], o) != on && get(&attrs[l], o) == on)
            };
            let clash = (s > 0 && !is_sep(s - 1) && other(s - 1, s, false))
                || (e < n && !is_sep(e) && other(e - 1, e, true));
            if !(left_flanking && right_flanking && wordy) || clash {
                attrs[s..e].iter_mut().for_each(|a| set(a, d, false));
            }
        }
    }

    // 6. Emission.
    let mut flags = escape_flags(&chars, false);
    for k in 0..n {
        let opens_link = |j: usize| {
            j < n && attrs[j].link.is_some() && (j == 0 || attrs[j - 1].link != attrs[j].link)
        };
        if attrs[k].code {
            flags[k] = false;
        } else if (attrs[k].link.is_some() && matches!(chars[k], '[' | ']'))
            || (matches!(chars[k], ']' | '!') && opens_link(k + 1))
        {
            // Brackets inside link text; `]` or `!` right before a link opener
            // (`[14][link](u)`, `![link](u)` would be an image).
            flags[k] = true;
        }
    }
    let mut out = String::with_capacity(n + 16);
    let mut stack: Vec<Mark> = Vec::new();
    for k in 0..n {
        let want = wanted(&attrs[k]);
        let keep = stack
            .iter()
            .zip(&want)
            .take_while(|(m, w)| m.same(w))
            .count();
        while stack.len() > keep {
            if let Some(m) = stack.pop() {
                out.push_str(&m.close());
            }
        }
        // Markers open on a word char, never on a space (`* b` is not emphasis).
        if !is_sep(k) || chars[k] != ' ' {
            for w in want.into_iter().skip(keep) {
                let w = match w {
                    Mark::Code(_) => {
                        let end = (k..n).find(|&j| !attrs[j].code).unwrap_or(n);
                        let body: String = chars[k..end].iter().collect();
                        Mark::Code(fence(&body))
                    }
                    w => w,
                };
                out.push_str(&w.open());
                stack.push(w);
            }
        }
        if flags[k] {
            out.push('\\');
        }
        out.push(chars[k]);
    }
    while let Some(m) = stack.pop() {
        out.push_str(&m.close());
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Mark<'a> {
    Link(&'a str),
    Bold,
    Italic,
    /// The fence, with the padding space when the body starts or ends with a backtick.
    Code((String, bool)),
}

impl Mark<'_> {
    fn same(&self, o: &Mark) -> bool {
        match (self, o) {
            (Mark::Code(_), Mark::Code(_)) => true,
            _ => self == o,
        }
    }

    fn open(&self) -> String {
        match self {
            Mark::Link(_) => "[".into(),
            Mark::Bold => "**".into(),
            Mark::Italic => "*".into(),
            Mark::Code((f, pad)) => format!("{f}{}", if *pad { " " } else { "" }),
        }
    }

    fn close(&self) -> String {
        match self {
            Mark::Link(uri) => format!("]({})", crate::assets::md_destination(uri)),
            Mark::Bold => "**".into(),
            Mark::Italic => "*".into(),
            Mark::Code((f, pad)) => format!("{}{f}", if *pad { " " } else { "" }),
        }
    }
}

/// The marks a char needs, outermost first.
fn wanted<'a>(a: &Attr<'a>) -> Vec<Mark<'a>> {
    let mut v = Vec::new();
    if let Some(u) = a.link {
        v.push(Mark::Link(u));
    }
    if a.bold {
        v.push(Mark::Bold);
    }
    if a.italic {
        v.push(Mark::Italic);
    }
    if a.code {
        v.push(Mark::Code((String::new(), false)));
    }
    v
}

/// A backtick fence longer than any run of backticks in `body`, and whether the body
/// needs a padding space (it starts or ends with a backtick).
fn fence(body: &str) -> (String, bool) {
    let mut longest = 0;
    let mut run = 0;
    for c in body.chars() {
        run = if c == '`' { run + 1 } else { 0 };
        longest = longest.max(run);
    }
    (
        "`".repeat(longest + 1),
        body.starts_with('`') || body.ends_with('`'),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: Attr = Attr {
        bold: true,
        italic: false,
        code: false,
        link: None,
    };
    const I: Attr = Attr {
        bold: false,
        italic: true,
        code: false,
        link: None,
    };
    const BI: Attr = Attr {
        bold: true,
        italic: true,
        code: false,
        link: None,
    };
    const C: Attr = Attr {
        bold: false,
        italic: false,
        code: true,
        link: None,
    };
    const R: Attr = Attr {
        bold: false,
        italic: false,
        code: false,
        link: None,
    };

    /// Words with attributes, joined by separators unless the word starts with `+`
    /// (glued).
    fn rich<'a>(words: &[(&str, Attr<'a>)]) -> Vec<RichChar<'a>> {
        let mut v = Vec::new();
        for (i, (w, a)) in words.iter().enumerate() {
            let w = match w.strip_prefix('+') {
                Some(w) => w,
                None => {
                    if i > 0 {
                        v.push((' ', None));
                    }
                    w
                }
            };
            v.extend(w.chars().map(|c| (c, Some(*a))));
        }
        v
    }

    fn md(words: &[(&str, Attr)]) -> String {
        render(&rich(words), Context::Body)
    }

    #[test]
    fn kitchen_sink_sentence() {
        let link = Attr {
            link: Some("https://github.com/x/y"),
            ..R
        };
        let s = md(&[
            ("conter", R),
            ("texto", B),
            ("em", B),
            ("negrito", B),
            ("+,", R),
            ("texto", I),
            ("em", I),
            ("itálico", I),
            ("+,", R),
            ("os", BI),
            ("dois", BI),
            ("+,", R),
            ("código", C),
            ("inline", C),
            ("e", R),
            ("um", R),
            ("link", link),
            ("para", link),
            ("o", link),
            ("repositório", link),
            ("+.", R),
        ]);
        assert_eq!(
            s,
            "conter **texto em negrito**, *texto em itálico*, ***os dois***, `código inline` e \
             um [link para o repositório](https://github.com/x/y)."
        );
    }

    #[test]
    fn whole_item_emphasis_is_dropped() {
        assert_eq!(
            md(&[("Tudo", B), ("negrito", B), ("+¹", R)]),
            "Tudo negrito¹"
        );
        assert_eq!(md(&[("Uma", I), ("citação", I)]), "Uma citação");
        // Bold and italic over everything, italic over part: only bold goes.
        assert_eq!(md(&[("a", BI), ("b", B)]), "*a* b");
        // Table cells: per row.
        let cells = [rich(&[("Negrito", R)]), rich(&[("importante", B)])];
        assert_eq!(row_style(&cells), (false, false));
        let cell = Context::Cell {
            bold: false,
            italic: false,
        };
        assert_eq!(render(&cells[1], cell), "**importante**");
        let header = [rich(&[("Estilo", B)]), rich(&[("Exemplo", B)])];
        let (bold, italic) = row_style(&header);
        assert_eq!(render(&header[0], Context::Cell { bold, italic }), "Estilo");
        let h = render(&rich(&[("main", C)]), Context::Heading);
        assert_eq!(h, "main");
        assert_eq!(md(&[("main", C)]), "`main`");
    }

    #[test]
    fn spaces_stay_outside_and_runs_merge_across_lines() {
        assert_eq!(md(&[("a", R), ("b", B), ("c", B), ("d", R)]), "a **b c** d");
        // A line break inside a bold run is a separator like any other.
        assert_eq!(md(&[("x", R), ("in-", B), ("+line", B)]), "x **in-line**");
    }

    #[test]
    fn unreadable_or_empty_runs_are_dropped() {
        // Bold punctuation only.
        assert_eq!(md(&[("a", R), ("+,", B), ("b", R)]), "a, b");
        // A run starting with punctuation glued to a letter: `a**(b)**` is not emphasis.
        assert_eq!(md(&[("a", R), ("+(b)", B), ("c", R)]), "a(b) c");
        // Bold closing where italic opens, glued: the first one goes.
        assert_eq!(
            md(&[("x", R), ("ab", B), ("+cd", I), ("y", R)]),
            "x ab*cd* y"
        );
    }

    #[test]
    fn links() {
        let u = Attr {
            link: Some("https://github.com/Hello3orld/MeanFlowSE"),
            ..R
        };
        // Bare URL broken by a line break: one bare URL, no duplication.
        assert_eq!(
            md(&[
                ("at", R),
                ("https://github.com/", u),
                ("Hello3orld/MeanFlowSE", u),
                ("+.", R)
            ]),
            "at https://github.com/Hello3orld/MeanFlowSE."
        );
        let m = Attr {
            link: Some("mailto:a@b.org"),
            ..R
        };
        assert_eq!(md(&[("a@b.org", m)]), "a@b.org");
        // Punctuation inside the rect stays, outside the comparison.
        assert_eq!(md(&[("a@b.org,", m), ("c", R)]), "a@b.org, c");
        // A URL hyphen lost at a line break: the annotation's URL is shown.
        let h = Attr {
            link: Some("https://x.gov/streamflow-information"),
            ..R
        };
        assert_eq!(
            md(&[
                ("at", R),
                ("https://x.gov/", h),
                ("streamflowinformation", h),
                ("+.", R)
            ]),
            "at https://x.gov/streamflow-information."
        );
        // Brackets inside the text are escaped; `!` before a link too.
        let l = Attr {
            link: Some("https://x.org/a(b)"),
            ..R
        };
        assert_eq!(
            md(&[("!", R), ("+[1]", l)]),
            "\\![\\[1\\]](<https://x.org/a(b)>)"
        );
        // Emphasis inside a link.
        let lb = Attr { bold: true, ..l };
        assert_eq!(
            md(&[("see", R), ("the", l), ("docs", lb)]),
            "see [the **docs**](<https://x.org/a(b)>)"
        );
    }

    #[test]
    fn code_spans() {
        assert_eq!(md(&[("run", R), ("a`b", C)]), "run ``a`b``");
        assert_eq!(md(&[("run", R), ("`x", C)]), "run `` `x ``");
        // Nothing is escaped inside code; outside it is.
        assert_eq!(md(&[("*p", C), ("*q", R)]), "`*p` \\*q");
    }
}
