//! `--line-breaks sentence` (achado 053): one sentence per line inside prose.
//!
//! A pure post-process of the finished Markdown. A soft line break inside a CommonMark
//! paragraph renders as a space, so the paragraph is the same, but a `grep` on the text
//! returns one sentence instead of the whole paragraph (-52 % characters, +0.1 % tokens in
//! the achado 053 measurement). Only prose lines are touched: paragraphs, list item text,
//! block quotes and footnote definitions. Headings, tables, fenced blocks (code and
//! layout blocks), HTML comments and image lines pass through unchanged, and JSON is
//! built elsewhere. Words are never split, and the text before and after is joined back
//! with exactly one space, so removing the inserted newlines restores the joined output.
//!
//! A boundary needs terminal punctuation, a space and an uppercase letter or digit
//! (after opening quotes and brackets), and is refused after abbreviations, initials and
//! ellipses, inside code spans and links, and wherever the new line would read as a block
//! marker. When unsure it does not break.

/// Abbreviations (lowercase, without the final period) after which a period is not a
/// sentence end. English and Portuguese; achado 053 listed the false cuts of the
/// prototype (`et al.`, `Fig.`, `Eq.`, `No.`, `vs.`, `Sr.`, `Dr.`, `p.`).
const ABBREVIATIONS: &[&str] = &[
    // English
    "al", "approx", "art", "arts", "ca", "cat", "cf", "ch", "co", "corp", "dept", "dr", "drs", "ed",
    "eds", "eq", "eqs", "est", "etc", "fig", "figs", "inc", "incl", "jr", "ltd", "max", "min",
    "mr", "mrs", "ms", "mt", "no", "nos", "op", "p", "pp", "prof", "ref", "refs", "sec", "secs",
    "sr", "st", "tab", "tabs", "univ", "viz", "vol", "vols", "vs", // Portuguese
    "av", "cap", "caps", "cit", "dra", "esp", "ex", "exmo", "exma", "ibid", "ilmo", "ilma", "ltda",
    "obs", "org", "orgs", "pág", "págs", "profa", "resp", "sra", "sras", "srs", "srta", "sta",
    "sto", "trad", "séc",
];

/// Abbreviations that only block a break when a digit follows (`Pub. 505`, `Jan. 5`,
/// `fev. 2026`, `Rev. 3-2024`): as words they can end a sentence (`Move out. Then`), so
/// before a capital letter they still break. Months, plus the IRS and bibliographic
/// forms measured in the third-party corpus (`Pub.`, `Rev.`, `Ser.`).
const DIGIT_ABBREVIATIONS: &[&str] = &[
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec",
    "fev", "abr", "mai", "ago", "set", "out", "dez", "pub", "rev", "ser", "ed", "n", "v",
];

/// Characters that may follow the terminal punctuation: `He said "go."` and `(see below.)`
/// (achado 053: the prototype's list).
const CLOSERS: &[char] = &['"', '\'', '”', '’', '»', ')', ']', '*', '_'];

/// Characters that may precede the first letter of the next sentence.
const OPENERS: &[char] = &['"', '\'', '“', '‘', '«', '(', '[', '*', '_', '¿', '¡'];

/// A bare number of at most this many digits before a period is a section or item number
/// (`Section 3. The`), not the end of a sentence; longer ones are years (`in 2019. The`).
const MAX_ITEM_NUMBER_DIGITS: usize = 2;

/// Longest word (in letters) that counts as an abbreviation from evidence: `Abs.`, `Res.`,
/// `pág.`, `Stat.`; a longer word before a number is a sentence end (`in Brazil. 14`).
const SHORT_ABBREVIATION: usize = 5;

/// Words that this document itself uses as abbreviations, in any language written with
/// cases (Latin, Cyrillic, Greek): a word with a final period followed by a lowercase
/// word (a sentence never starts in lowercase), or a short one followed by a number
/// (`Res. 14 (117th`, `Abs. 2 und`, `pág. 125 del`). Lowercase, without the period. Only ever
/// prevents a break, and not breaking is always safe (the line is just longer).
#[derive(Default)]
struct Evidence {
    abbreviations: std::collections::HashSet<String>,
}

impl Evidence {
    fn from_text(text: &str) -> Self {
        let mut ev = Evidence::default();
        let words: Vec<&str> = text.split_whitespace().collect();
        let starts_lower = |w: &str| {
            w.trim_start_matches(OPENERS)
                .chars()
                .next()
                .is_some_and(char::is_lowercase)
        };
        for (k, pair) in words.windows(2).enumerate() {
            let (w, next) = (pair[0].trim_start_matches(OPENERS), pair[1]);
            let Some(core) = w.strip_suffix('.') else {
                continue;
            };
            let n = core.chars().count();
            if n == 0 || core.contains('.') || !core.chars().all(char::is_alphabetic) {
                continue;
            }
            let Some(first) = next.trim_start_matches(OPENERS).chars().next() else {
                continue;
            };
            // Before a number, only when the sentence clearly goes on after it
            // (`Reg. 61513 et seq.`, `Abs. 2 und`, `Res. 14 (117th`), not `End. 1.5 Percent`.
            // A year opens sentences too (`End. 2019 was`), so it is no evidence.
            let digits = next.trim_start_matches(OPENERS);
            let year = digits.len() == 4
                && digits.chars().all(|c| c.is_ascii_digit())
                && (digits.starts_with("1") || digits.starts_with("20"));
            let goes_on = || {
                !year
                    && !next.ends_with(['.', '!', '?'])
                    && words.get(k + 2).is_some_and(|w| {
                        starts_lower(w)
                            || w.trim_start_matches(OPENERS)
                                .starts_with(|c: char| c.is_ascii_digit())
                    })
            };
            if first.is_lowercase()
                || (first.is_ascii_digit() && n <= SHORT_ABBREVIATION && goes_on())
            {
                ev.abbreviations.insert(core.to_lowercase());
            }
        }
        ev
    }

    fn is_abbreviation(&self, core: &str) -> bool {
        self.abbreviations.contains(&core.to_lowercase())
    }
}

/// Splits one prose text into sentence lines. Pure; the pieces joined with a single space
/// give back `text`. Text with unusual whitespace (tabs, doubled or trailing spaces:
/// hard breaks) comes back whole.
#[cfg(test)]
pub fn split_sentences(text: &str) -> Vec<String> {
    split_with(text, &Evidence::from_text(text))
}

/// [`split_sentences`] with the abbreviations learnt from the whole document.
fn split_with(text: &str, ev: &Evidence) -> Vec<String> {
    if text.contains('\t') || text.contains("  ") || text.ends_with(' ') || text.starts_with(' ') {
        return vec![text.to_string()];
    }
    let protected = protected_bytes(text);
    let mut lines = Vec::new();
    let mut start = 0; // start of the current line
    let mut word_start = 0; // start of the word before the space under test
    for (i, b) in text.bytes().enumerate() {
        if b != b' ' {
            continue;
        }
        let prev = &text[word_start..i];
        let rest = &text[i + 1..];
        let next = rest.split(' ').next().unwrap_or("");
        if !protected[i] && is_sentence_end(prev, next, ev) && !starts_block(rest) {
            lines.push(text[start..i].to_string());
            start = i + 1;
        }
        word_start = i + 1;
    }
    lines.push(text[start..].to_string());
    lines
}

/// Bytes where a break is not allowed: code spans, link text and link destinations.
fn protected_bytes(text: &str) -> Vec<bool> {
    let b = text.as_bytes();
    let mut prot = vec![false; b.len()];
    // Code spans: a run of n backticks closes at the next run of exactly n (CommonMark).
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'`' => {
                let n = run_len(b, i);
                let mut j = i + n;
                let mut close = None;
                while j < b.len() {
                    if b[j] == b'`' {
                        let m = run_len(b, j);
                        if m == n {
                            close = Some(j + m);
                            break;
                        }
                        j += m;
                    } else {
                        j += 1;
                    }
                }
                match close {
                    Some(end) => {
                        prot[i..end].fill(true);
                        i = end;
                    }
                    None => i += n,
                }
            }
            _ => i += 1,
        }
    }
    // Emphasis spans (`**Line 12b. Prior year's tax.**`): a run of `*` closes the open run
    // of the same length, else opens one. Never break inside.
    let mut stack: Vec<usize> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            _ if prot[i] => i += 1,
            b'*' => {
                let n = b[i..].iter().take_while(|&&c| c == b'*').count();
                if stack.last() == Some(&n) {
                    stack.pop();
                } else {
                    stack.push(n);
                }
                prot[i..i + n].fill(true);
                i += n;
            }
            _ => {
                if !stack.is_empty() {
                    prot[i] = true;
                }
                i += 1;
            }
        }
    }
    // Link text `[..]` (nested) and the destination `(..)` right after `](`.
    let (mut brackets, mut parens) = (0usize, 0usize);
    let mut i = 0;
    while i < b.len() {
        if prot[i] {
            i += 1;
            continue;
        }
        match b[i] {
            b'\\' => {
                // The escaped byte is skipped; inside a protected region it stays protected.
                let end = (i + 2).min(b.len());
                if brackets > 0 || parens > 0 {
                    prot[i..end].fill(true);
                }
                i = end;
                continue;
            }
            b'[' => brackets += 1,
            b']' if brackets > 0 => {
                brackets -= 1;
                if brackets == 0 && b.get(i + 1) == Some(&b'(') {
                    parens = 1;
                    prot[i..=i + 1].fill(true);
                    i += 2;
                    continue;
                }
            }
            b'(' if parens > 0 => parens += 1,
            b')' if parens > 0 => {
                parens -= 1;
                prot[i] = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        if brackets > 0 || parens > 0 {
            prot[i] = true;
        }
        i += 1;
    }
    prot
}

fn run_len(b: &[u8], at: usize) -> usize {
    b[at..].iter().take_while(|&&c| c == b'`').count()
}

/// `prev` ends a sentence and `next` starts one.
fn is_sentence_end(prev: &str, next: &str, ev: &Evidence) -> bool {
    let t = prev.trim_end_matches(CLOSERS);
    let Some(last) = t.chars().next_back() else {
        return false;
    };
    if !matches!(last, '.' | '!' | '?') {
        return false;
    }
    let after_openers = next.trim_start_matches(OPENERS);
    let Some(first) = after_openers.chars().next() else {
        return false;
    };
    if !(first.is_uppercase() || first.is_ascii_digit()) {
        return false;
    }
    if last != '.' {
        return true;
    }
    // Ellipsis (`...`): the next word may continue the sentence.
    if t.ends_with("..") {
        return false;
    }
    let core = t
        .trim_end_matches('.')
        .trim_end_matches('\\')
        .trim_end_matches(CLOSERS)
        .trim_start_matches(OPENERS);
    if core.is_empty() {
        return false;
    }
    let lower = core.to_lowercase();
    if ABBREVIATIONS.contains(&lower.as_str()) {
        return false;
    }
    if first.is_ascii_digit() && DIGIT_ABBREVIATIONS.contains(&lower.as_str()) {
        return false;
    }
    // Abbreviations learnt from this document, in any language (`Res.`, `Nr.`, `Abs.`):
    // seen before a lowercase word or a number elsewhere. Also the first of a chain
    // (`Con. Res. 14`). The lists above only add what one document cannot show.
    if ev.is_abbreviation(core) {
        return false;
    }
    let word = after_openers.split_whitespace().next().unwrap_or("");
    if let Some(w) = word.strip_suffix('.')
        && ev.is_abbreviation(w)
        && core.chars().count() <= SHORT_ABBREVIATION
    {
        return false;
    }
    // `(2015).` after a bibliographic author: the year belongs to the same reference.
    if after_openers
        .chars()
        .take(4)
        .filter(char::is_ascii_digit)
        .count()
        == 4
        && next.starts_with('(')
        && next.trim_end_matches(['.', ',', ';', ':']).ends_with(')')
    {
        return false;
    }
    // Initials and dotted abbreviations (`J.`, `H.-P.`, `e.g.`, `i.e.`, `U.S.`): every
    // segment between dots and hyphens is one letter.
    if core
        .split(['.', '-'])
        .filter(|seg| !seg.is_empty())
        .all(|seg| seg.chars().count() == 1 && seg.chars().all(char::is_alphabetic))
    {
        return false;
    }
    if core.chars().all(|c| c.is_ascii_digit()) && core.len() <= MAX_ITEM_NUMBER_DIGITS {
        return false;
    }
    // Section numbers (`3.5.1.`): digits and dots only, with at least one inner dot.
    if core.contains('.') && core.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return false;
    }
    true
}

/// A line that starts with `rest` would be read by CommonMark as the start of another
/// block (or would turn the previous line into a setext heading). The break is skipped.
fn starts_block(rest: &str) -> bool {
    let mut cs = rest.chars();
    let Some(first) = cs.next() else { return true };
    let second = cs.next();
    let blank_after = second.is_none_or(|c| c == ' ');
    let marker = match first {
        '#' | '>' | '|' | '=' | '<' | '~' => true,
        '-' | '+' | '*' if blank_after => true,
        '`' if rest.starts_with("```") => true,
        '[' => true, // `[^1]:` and `[x]:` definitions; escaped brackets start with `\`
        '1'..='9' | '0' => {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let mut after = rest[digits..].chars();
            digits <= 9
                && matches!(after.next(), Some('.' | ')'))
                && after.next().is_none_or(|c| c == ' ')
        }
        _ => false,
    };
    marker
        || rest
            .chars()
            .all(|c| matches!(c, '-' | '=' | '*' | '_' | ' '))
}

/// Prefixes of a prose line: the first line's, the continuation lines', and the text.
struct Unit<'a> {
    first: &'a str,
    cont: String,
    text: &'a str,
}

fn unit(line: &str) -> Option<Unit<'_>> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('|')
        || trimmed.starts_with("<!--")
        || trimmed.starts_with("![")
        || trimmed.starts_with("\\[image")
        || trimmed.starts_with('<')
        || is_atx_heading(trimmed)
        || (trimmed.len() >= 3 && trimmed.chars().all(|c| matches!(c, '-' | '*' | '_' | '=')))
    {
        return None;
    }
    // Footnote definition: continuation lines indented by four spaces.
    if let Some(rest) = trimmed.strip_prefix("[^")
        && line.len() == trimmed.len()
        && let Some(end) = rest.find("]:")
        && !rest[..end].contains(' ')
    {
        let cut = 2 + end + 2;
        let text = trimmed[cut..].trim_start_matches(' ');
        let first = &line[..line.len() - text.len()];
        return Some(Unit {
            first,
            cont: " ".repeat(4),
            text,
        });
    }
    // Block quote: the same `>` prefix on every line.
    if trimmed.starts_with('>') {
        let marks = trimmed
            .chars()
            .take_while(|&c| c == '>' || c == ' ')
            .count();
        let prefix_len = line.len() - trimmed.len() + marks;
        let (first, text) = line.split_at(prefix_len);
        if text.is_empty() || !first.ends_with(' ') {
            return None;
        }
        return Some(Unit {
            first,
            cont: first.to_string(),
            text,
        });
    }
    // List item: continuation lines indented by the marker's width.
    let indent = line.len() - trimmed.len();
    if let Some(width) = list_marker_width(trimmed) {
        let (first, text) = line.split_at(indent + width);
        return Some(Unit {
            first,
            cont: " ".repeat(indent + width),
            text,
        });
    }
    let (first, text) = line.split_at(indent);
    Some(Unit {
        first,
        cont: first.to_string(),
        text,
    })
}

fn is_atx_heading(s: &str) -> bool {
    let hashes = s.chars().take_while(|&c| c == '#').count();
    (1..=6).contains(&hashes) && s[hashes..].chars().next().is_none_or(|c| c == ' ')
}

/// Width of `- `, `1. ` etc. at the start of `s` (marker plus spaces), if it is a list marker.
fn list_marker_width(s: &str) -> Option<usize> {
    let marker = if s.starts_with(['-', '+', '*']) {
        1
    } else {
        let digits = s.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 || digits > 9 || !matches!(s[digits..].chars().next(), Some('.' | ')')) {
            return None;
        }
        digits + 1
    };
    let spaces = s[marker..].chars().take_while(|&c| c == ' ').count();
    (spaces > 0 && s.len() > marker + spaces).then_some(marker + spaces)
}

/// Fence delimiter at the start of `line`: its character and length (at least 3).
fn fence(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|&c| c == '`' || c == '~')?;
    let n = t.chars().take_while(|&x| x == c).count();
    (n >= 3).then_some((c, n))
}

/// Lines (by index) inside a code block or an HTML block, as CommonMark reads the whole
/// document: a list nested deep enough becomes an indented code block (PLAW-118publ5), and
/// only a real parser knows the containers. These lines are never touched.
fn frozen_lines(markdown: &str) -> Vec<bool> {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    let starts: Vec<usize> = std::iter::once(0)
        .chain(markdown.match_indices('\n').map(|(i, _)| i + 1))
        .collect();
    let mut frozen = vec![false; starts.len()];
    let opts = Options::ENABLE_TABLES | Options::ENABLE_FOOTNOTES;
    for (ev, range) in Parser::new_ext(markdown, opts).into_offset_iter() {
        if let Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock) = ev {
            let first = starts
                .partition_point(|&s| s <= range.start)
                .saturating_sub(1);
            let end = range.end.max(range.start + 1);
            let last = starts.partition_point(|&s| s < end).saturating_sub(1);
            frozen[first..=last.max(first)]
                .iter_mut()
                .for_each(|f| *f = true);
        }
    }
    frozen
}

/// Applies the sentence-per-line rule to a whole Markdown document.
pub fn sentence_per_line(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len() + markdown.len() / 64);
    let mut open_fence: Option<(char, usize)> = None;
    let mut in_comment = false;
    let frozen = frozen_lines(markdown);
    let ev = Evidence::from_text(markdown);
    for (n, line) in markdown.split('\n').enumerate() {
        if n > 0 {
            out.push('\n');
        }
        if frozen.get(n).copied().unwrap_or(false) {
            out.push_str(line);
            continue;
        }
        if let Some((c, len)) = open_fence {
            if let Some((c2, len2)) = fence(line)
                && c2 == c
                && len2 >= len
                && line.trim().chars().all(|x| x == c)
            {
                open_fence = None;
            }
            out.push_str(line);
            continue;
        }
        if in_comment {
            in_comment = !line.contains("-->");
            out.push_str(line);
            continue;
        }
        if let Some(f) = fence(line) {
            open_fence = Some(f);
            out.push_str(line);
            continue;
        }
        if line.trim_start().starts_with("<!--") {
            in_comment = !line.contains("-->");
            out.push_str(line);
            continue;
        }
        match unit(line) {
            Some(u) if !u.text.is_empty() => {
                let parts = split_with(u.text, &ev);
                out.push_str(u.first);
                out.push_str(&parts[0]);
                for p in &parts[1..] {
                    out.push('\n');
                    out.push_str(&u.cont);
                    out.push_str(p);
                }
            }
            _ => out.push_str(line),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(s: &str) -> Vec<String> {
        split_sentences(s)
    }

    #[test]
    fn abbreviations_are_learnt_from_the_document() {
        // German, French and Spanish: no list knows `Abs.`, `env.` or `pág.`, but the
        // document uses them before a number or a lowercase word.
        // `Ziff.` is learnt from its use before a lowercase word, then holds before a
        // capital too (`Ziff. Drei`); `Satz.` is a word and still ends its sentence.
        let md = "Siehe Abs. 2 und Ziff. drei. Danach Ziff. Drei gilt. Neuer Satz.\n\nVoir env. trente pages. Fin.\n\nVer pág. 125 del texto. Otra frase.\n";
        assert_eq!(
            sentence_per_line(md),
            "Siehe Abs. 2 und Ziff. drei.\nDanach Ziff. Drei gilt.\nNeuer Satz.\n\nVoir env. trente pages.\nFin.\n\nVer pág. 125 del texto.\nOtra frase.\n"
        );
    }

    #[test]
    fn legal_citations_stay_whole() {
        assert_eq!(
            split("section 3003 of S. Con. Res. 14 (117th Congress), the budget."),
            ["section 3003 of S. Con. Res. 14 (117th Congress), the budget."]
        );
        assert_eq!(
            split("on October 12, 2022 (87 Fed. Reg. 61513 et seq.); and"),
            ["on October 12, 2022 (87 Fed. Reg. 61513 et seq.); and"]
        );
        // A short word that does end a sentence still breaks before a capital.
        assert_eq!(
            split("He said yes. Then left."),
            ["He said yes.", "Then left."]
        );
    }

    #[test]
    fn code_blocks_are_never_split() {
        // After a blank line, a list item indented 4+ spaces is an indented code block.
        let md = "Text.\n\n    - (c) One sentence. Two sentence.\n\nPara one. Para two.";
        assert_eq!(
            sentence_per_line(md),
            "Text.\n\n    - (c) One sentence. Two sentence.\n\nPara one.\nPara two."
        );
    }

    #[test]
    fn splits_plain_sentences() {
        assert_eq!(
            split("First one. Second one! Third one? Fourth one."),
            ["First one.", "Second one!", "Third one?", "Fourth one."]
        );
        assert_eq!(
            split("Primeira frase. Segunda frase? Terceira."),
            ["Primeira frase.", "Segunda frase?", "Terceira."]
        );
    }

    #[test]
    fn needs_uppercase_digit_or_quote_after() {
        assert_eq!(split("It ended. then more"), ["It ended. then more"]);
        assert_eq!(
            split("It ended. \"Then\" more"),
            ["It ended.", "\"Then\" more"]
        );
        assert_eq!(split("Ended. (Then more.)"), ["Ended.", "(Then more.)"]);
        assert_eq!(
            split("In 2019. 2020 was worse."),
            ["In 2019.", "2020 was worse."]
        );
        assert_eq!(split("Ended.Then"), ["Ended.Then"]);
    }

    #[test]
    fn accented_uppercase_starts_a_sentence() {
        assert_eq!(split("Acabou. Ótimo dia."), ["Acabou.", "Ótimo dia."]);
    }

    #[test]
    fn abbreviations_do_not_end_sentences() {
        for s in [
            "See Fig. 3 for details.",
            "As Smith et al. Jones showed.",
            "Use e.g. Python or i.e. Rust.",
            "Eq. (3) and Eq. Two.",
            "Answer No. Five is wrong.",
            "A vs. B decides.",
            "O Sr. Silva e a Dra. Costa falaram.",
            "Dr. House left.",
            "See p. Seven and pp. Nine.",
            "O art. Quinto vale. ",
            "Ver cap. Três.",
            "Por ex. Isto.",
            "(Fig.) Three",
            "**Fig.** Three",
        ] {
            let s = s.trim_end();
            assert_eq!(split(s), [s], "{s}");
        }
    }

    #[test]
    fn initials_do_not_end_sentences() {
        assert_eq!(
            split("Lee, H.-P. Chen, J. K. Smith and U.S. Navy."),
            ["Lee, H.-P. Chen, J. K. Smith and U.S. Navy."]
        );
        assert_eq!(
            split("[37] Lee, H.-P. Fast methods. Next entry."),
            ["[37] Lee, H.-P. Fast methods.", "Next entry."]
        );
    }

    #[test]
    fn decimals_numbers_and_ellipsis() {
        assert_eq!(
            split("It is 3.5 Percent here."),
            ["It is 3.5 Percent here."]
        );
        assert_eq!(
            split("See Section 3. The method."),
            ["See Section 3. The method."]
        );
        assert_eq!(split("Wait... Then it left."), ["Wait... Then it left."]);
        assert_eq!(split("Wait… Then it left."), ["Wait… Then it left."]);
    }

    #[test]
    fn digit_abbreviations_and_section_numbers() {
        assert_eq!(
            split("See Pub. 505 for details."),
            ["See Pub. 505 for details."]
        );
        assert_eq!(
            split("Form W-9 (Rev. 3-2024) here."),
            ["Form W-9 (Rev. 3-2024) here."]
        );
        assert_eq!(
            split("Acesso em: 06 fev. 2026. Fim."),
            ["Acesso em: 06 fev. 2026.", "Fim."]
        );
        assert_eq!(split("Due Jan. 15 each year."), ["Due Jan. 15 each year."]);
        // As words they still end sentences before a capital letter.
        assert_eq!(split("Move out. Then stop."), ["Move out.", "Then stop."]);
        assert_eq!(split("Ver 3.5.1. Depois."), ["Ver 3.5.1. Depois."]);
        assert_eq!(
            split(r"Item 1\. Policy and more."),
            [r"Item 1\. Policy and more."]
        );
    }

    #[test]
    fn author_year_and_emphasis_spans_stay_together() {
        assert_eq!(
            split("SILVA, M. C. da. (2024). Titulo aqui. Outro."),
            ["SILVA, M. C. da. (2024).", "Titulo aqui.", "Outro."]
        );
        assert_eq!(
            split("**Line 12b. Prior year's tax.** Enter it. Done."),
            ["**Line 12b. Prior year's tax.**", "Enter it.", "Done."]
        );
        assert_eq!(split("A *bb. C* dd. E"), ["A *bb. C* dd.", "E"]);
    }

    #[test]
    fn closing_quotes_and_parentheses_after_the_period() {
        assert_eq!(
            split("He said \"go.\" Then he left."),
            ["He said \"go.\"", "Then he left."]
        );
        assert_eq!(
            split("This holds (Smith, 2009). Then more. (Really.) Yes."),
            [
                "This holds (Smith, 2009).",
                "Then more.",
                "(Really.)",
                "Yes."
            ]
        );
        assert_eq!(split("*Done.* Next."), ["*Done.*", "Next."]);
        assert_eq!(
            split("**Test sets.** We use two."),
            ["**Test sets.**", "We use two."]
        );
    }

    #[test]
    fn never_breaks_inside_code_or_links() {
        assert_eq!(
            split("Use `a. B` here. Then go."),
            ["Use `a. B` here.", "Then go."]
        );
        assert_eq!(
            split("See [the end. Really](http://x.org/a. B) now. Then go."),
            ["See [the end. Really](http://x.org/a. B) now.", "Then go."]
        );
        assert_eq!(
            split("Open ``a ` b. C`` now. Go."),
            ["Open ``a ` b. C`` now.", "Go."]
        );
        // An unclosed backtick is literal text.
        assert_eq!(split("A ` tick. Then more."), ["A ` tick.", "Then more."]);
    }

    #[test]
    fn escaped_brackets_do_not_protect() {
        assert_eq!(
            split("Done \\[1\\]. Then \\[2\\] holds. Next."),
            ["Done \\[1\\].", "Then \\[2\\] holds.", "Next."]
        );
    }

    #[test]
    fn a_new_line_never_starts_a_block() {
        for s in [
            "End. # Not a heading",
            "End. > Not a quote",
            "End. - Not a list",
            "End. + Not a list",
            "End. * Not a list",
            "End. 1. Not a list",
            "End. 12) Not a list",
            "End. | Not a table",
            "End. === not setext",
            "End. [^1]: not a note",
            "End. <b> html",
            "End. ```x",
        ] {
            assert_eq!(split(s).len(), 1, "{s}");
        }
        // Not a marker: no space after it, or a digit run that is not a list number.
        assert_eq!(split("End. 1.5 Percent"), ["End.", "1.5 Percent"]);
        assert_eq!(split("End. **Bold** x"), ["End.", "**Bold** x"]);
        assert_eq!(split("End. 2019 was"), ["End.", "2019 was"]);
    }

    #[test]
    fn odd_whitespace_stays_whole() {
        for s in ["A end.  Next", "A end. Next ", "A end.\tNext"] {
            assert_eq!(split(s), [s]);
        }
    }

    #[test]
    fn joining_the_pieces_gives_back_the_text() {
        let t =
            "Dr. A. B. Smith (2019). The U.S. Navy, e.g. in Fig. 3, said \"no.\" Then 3.5 m. Ok!";
        assert_eq!(split(t).join(" "), t);
    }

    #[test]
    fn document_paragraphs_lists_quotes_and_notes() {
        let md = "\
# Heading. With stop

One. Two.

- Item one. Item two.
  - Nested one. Nested two.
1. Number one. Number two.
10. Ten. Ten again.

> Quote one. Quote two.
>
> > Deep one. Deep two.

[^1]: Note one. Note two.

| a. B | c. D |
|---|---|
| e. F | g. H |

```
Code. Not split.
```

<!-- page: 2. Comment. Not split -->
![Fig. One. Two](x.png)
";
        let want = "\
# Heading. With stop

One.
Two.

- Item one.
  Item two.
  - Nested one.
    Nested two.
1. Number one.
   Number two.
10. Ten.
    Ten again.

> Quote one.
> Quote two.
>
> > Deep one.
> > Deep two.

[^1]: Note one.
    Note two.

| a. B | c. D |
|---|---|
| e. F | g. H |

```
Code. Not split.
```

<!-- page: 2. Comment. Not split -->
![Fig. One. Two](x.png)
";
        assert_eq!(sentence_per_line(md), want);
    }

    #[test]
    fn indented_item_paragraph_and_longer_fences() {
        let md = "- Item. Two.\n\n  Extra. Para.\n\n````\n```\nCode. Block.\n```\n````\n\nAfter. Fence.\n";
        let want = "- Item.\n  Two.\n\n  Extra.\n  Para.\n\n````\n```\nCode. Block.\n```\n````\n\nAfter.\nFence.\n";
        assert_eq!(sentence_per_line(md), want);
    }

    #[test]
    fn multi_line_comment_is_left_alone() {
        let md = "<!-- one. Two\nthree. Four -->\nAa. Bb.\n";
        assert_eq!(
            sentence_per_line(md),
            "<!-- one. Two\nthree. Four -->\nAa.\nBb.\n"
        );
    }

    #[test]
    fn is_idempotent_and_keeps_the_final_newline() {
        let md = "A. B.\n\n- C. D.\n";
        let once = sentence_per_line(md);
        assert!(once.ends_with('\n'));
        assert_eq!(sentence_per_line(&once), once);
    }

    #[test]
    fn multibyte_text_never_panics() {
        // Every prefix and every pair of fragments of text full of multibyte characters
        // around the places the splitter slices (periods, quotes, brackets, years).
        let text =
            r"Don’t. ’2015 x. “Ótimo.” (Ünï) 日本語。 Z. [é](ü) `ç.` **ñ. É** 1\. ¿Qué? ¡Sí! 3.5.";
        for (i, _) in text.char_indices() {
            let _ = split_sentences(&text[..i]);
            let _ = sentence_per_line(&format!("> - {}", &text[i..]));
            let _ = sentence_per_line(&format!("[^1]: {}", &text[i..]));
        }
        assert_eq!(split_sentences(text).join(" "), text);
    }

    #[test]
    fn short_and_degenerate_input_does_not_panic() {
        for s in [
            "", ".", " ", "a", "A. ", "`", "[", "](", "\\", "- ", ">", "> ", "[^", "1.", "é. É",
        ] {
            let _ = sentence_per_line(s);
            let _ = split_sentences(s);
        }
    }
}
