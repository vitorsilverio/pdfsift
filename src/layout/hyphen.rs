//! De-hyphenation decision for a line-final hyphen candidate (achados 003, 007, 009).
//!
//! Not wired into any output yet. It must run after reading order and header/footer
//! removal (achado 003, finding 5), over the sequence of lines of a block; until words
//! carry their chars, the candidates are built from the char stream ([`candidates`]).
//!
//! Decision order (most reliable first, achado 007 "Regra de extração proposta" and
//! achado 003 "Regra de desifenização proposta"):
//!
//! 1. Producer evidence on this hyphen:
//!    a. structure `Span` with ActualText U+00AD on the hyphen's MCID: join (LibreOffice tagged, 99/99);
//!    b. empty object with ActualText U+00AD right before the hyphen: join (Chrome, 1/1);
//!    c. the next line starts with an empty object with ActualText `-` (Typst repeats a
//!    compound hyphen): keep (Typst, 3/3);
//!    d. ActualText `-` on the hyphen itself: keep (Typst, 3/3).
//! 2. Evidence from the rest of the document about how this producer marks hyphens
//!    (inferred from one producer each; recorded as such in achado 009):
//!    a. the document puts ActualText `-` on real hyphens, and this one has none: join (Typst, 44/44);
//!    b. the document marks typesetter hyphens with U+00AD (1.a or 1.b seen), and this
//!    one has no mark: keep (LibreOffice tagged 7/7, Chrome 4/4);
//!    c. the hyphen is an object of its own after a multi-char run: join; or the document
//!    has such hyphens and this one sits inside the run: keep (LibreOffice, 106/106).
//! 3. Lexical (achado 003, rules 2 to 5): digit after, or capitals on both sides: keep;
//!    the joined word elsewhere in the document: join; only the hyphenated form: keep;
//!    Portuguese cues when the caller says the text is Portuguese; otherwise join.

// Not wired into the pipeline yet (only tests use it): see the module docs.
#![cfg_attr(not(test), allow(dead_code))]

use std::collections::BTreeSet;

use super::{Char, CharKind};

/// Join the two fragments (`hife-` + `nização` → `hifenização`) or keep the hyphen
/// (`segunda-` + `feira` → `segunda-feira`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Join,
    Keep,
}

/// Which rule decided (for debugging and the validation table).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    StructSoftHyphen,
    HiddenSoftHyphen,
    RepeatedHyphen,
    ActualTextHyphen,
    DocMarksRealHyphens,
    DocMarksSoftHyphens,
    OwnObject,
    InsideRun,
    /// Word: alone in its object like the document's mid-line hyphens.
    ObjectLikeRealHyphens,
    /// Word: inside the run, unlike the document's mid-line hyphens.
    RunUnlikeRealHyphens,
    DigitOrCapitals,
    /// A fragment already holds a hyphen (`state-of-the-` / `art`): TeX never breaks a
    /// word with an explicit hyphen elsewhere.
    HyphenInFragment,
    /// The text before the hyphen is a URL or path (`…/generative-ai-` / `embraced`):
    /// URLs are broken after their own hyphens, never hyphenated.
    UrlLike,
    /// Lowercase before, capital after (`Woon-` / `Seng`, `Centro-` / `Oeste`).
    CapitalAfter,
    /// Portuguese weekday (`segunda-` / `feira`).
    PtWeekday,
    /// English: the second fragment is a common suffix (`classifi-` / `cation`).
    EnSuffix,
    /// English: the first fragment heads a hyphenated compound elsewhere in the
    /// document (`self-` / `critic` next to `self-supervised`).
    EnCompoundHead,
    /// English: the second fragment is an adjective-compound tail (`computer-` / `based`).
    EnCompoundTail,
    SeenJoined,
    SeenHyphenated,
    PtSameVowel,
    PtH,
    PtClitic,
    Default,
}

/// Signals of one hyphen candidate, from [`crate::layout::CharSource`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HyphenSignals {
    /// ActualText of the innermost mark of the hyphen's object.
    pub actual_text: Option<String>,
    /// ActualText of the structure element of the hyphen's MCID.
    pub struct_actual_text: Option<String>,
    /// ActualText of an empty object right before the hyphen's object.
    pub hidden_before: Option<String>,
    /// ActualText of an empty object right before the next line's first object.
    pub next_hidden_before: Option<String>,
    /// `Some(true)`: the hyphen is an object of its own and the letters before it come
    /// from a multi-char object. `Some(false)`: same object as the letters before it.
    /// None: unknown, or one object per glyph (Chrome), where granularity says nothing.
    pub own_object: Option<bool>,
}

/// A line-final hyphen: the word before it (`a`, without the hyphen) and the first word
/// of the next line (`b`, trailing punctuation removed).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidate {
    pub before: String,
    pub after: String,
    pub signals: HyphenSignals,
}

/// What the rest of the document says (built once per document).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DocEvidence {
    /// Some char or empty object has ActualText `-` (Typst marks its real hyphens so).
    pub marks_real_hyphens: bool,
    /// Some candidate has rule 1.a or 1.b evidence.
    pub marks_soft_hyphens: bool,
    /// Most line-final hyphen candidates are an object of their own after a multi-char
    /// run (untagged LibreOffice). A strict majority: one stray hyphen kerned apart must
    /// not flip a document whose hyphens sit inside their runs (govinfo PLAW-118publ5:
    /// 1 of 160 was separate and turned every in-run hyphen into `InsideRun`).
    pub separates_hyphen_objects: bool,
    /// Line-final candidates with `own_object` `Some(true)` / `Some(false)`.
    pub line_end_own: usize,
    pub line_end_in_run: usize,
    /// Mid-line hyphens between two letters (`squeeze-and`), all three chars with a
    /// known object: how many are an object of their own (neither letter shares its
    /// object) and how many sit inside a letter run. Word writes every real hyphen as its
    /// own object and its typesetter hyphens inside the run (arXiv 2509.09931: 4/4 and
    /// 33/33), the opposite of untagged LibreOffice (achado 026, defect 2).
    pub midline_own: usize,
    pub midline_in_run: usize,
    /// Lowercased words of the document outside line breaks, trimmed of punctuation,
    /// U+00AD removed. Compounds keep their hyphen (`segunda-feira`).
    pub words: BTreeSet<String>,
    /// The text is Portuguese (enables rule 3's orthographic cues). The caller decides;
    /// nothing here detects the language.
    pub portuguese: bool,
    /// The text is English (enables rule 3's English cues). The caller decides.
    pub english: bool,
}

impl DocEvidence {
    /// The document's own mid-line hyphens are objects of their own (Word), so a
    /// line-final hyphen alone in its object looks like a real one. Needs a clear
    /// majority of at least [`MIN_MIDLINE`] hyphens: an odd hyphen kerned apart in a
    /// LibreOffice run must not flip the LibreOffice rule.
    fn real_hyphens_are_objects(&self) -> bool {
        self.midline_own >= MIN_MIDLINE && self.midline_own >= 4 * self.midline_in_run
    }
}

/// Fewest mid-line hyphens that establish the Word convention (arXiv 2509.09931 has
/// dozens; see [`DocEvidence::midline_own`]).
const MIN_MIDLINE: usize = 3;

const SOFT_HYPHEN: &str = "\u{AD}";

/// Decides one candidate. Pure; see the module docs for the order.
pub fn decide(c: &Candidate, doc: &DocEvidence) -> (Decision, Reason) {
    use Decision::{Join, Keep};
    let s = &c.signals;
    // 1. This hyphen's own marks.
    if s.struct_actual_text.as_deref() == Some(SOFT_HYPHEN) {
        return (Join, Reason::StructSoftHyphen);
    }
    if s.hidden_before.as_deref() == Some(SOFT_HYPHEN) {
        return (Join, Reason::HiddenSoftHyphen);
    }
    if s.next_hidden_before.as_deref() == Some("-") {
        return (Keep, Reason::RepeatedHyphen);
    }
    if s.actual_text.as_deref() == Some("-") {
        return (Keep, Reason::ActualTextHyphen);
    }
    // 2. How this document marks hyphens.
    if doc.marks_real_hyphens {
        return (Join, Reason::DocMarksRealHyphens);
    }
    if doc.marks_soft_hyphens {
        return (Keep, Reason::DocMarksSoftHyphens);
    }
    match s.own_object {
        Some(true) if doc.real_hyphens_are_objects() => {
            return (Keep, Reason::ObjectLikeRealHyphens);
        }
        Some(true) => return (Join, Reason::OwnObject),
        Some(false) if doc.separates_hyphen_objects && doc.real_hyphens_are_objects() => {
            return (Join, Reason::RunUnlikeRealHyphens);
        }
        Some(false) if doc.separates_hyphen_objects => return (Keep, Reason::InsideRun),
        _ => {}
    }
    // 3. Lexical.
    let a = c.before.as_str();
    let b = c.after.as_str();
    let (Some(a_last), Some(b_first)) = (a.chars().last(), b.chars().next()) else {
        return (Join, Reason::Default);
    };
    if b_first.is_ascii_digit() || (a_last.is_uppercase() && b_first.is_uppercase()) {
        return (Keep, Reason::DigitOrCapitals);
    }
    let (al, bl) = (a.to_lowercase(), b.to_lowercase());
    if doc.words.contains(&format!("{al}{bl}")) {
        return (Join, Reason::SeenJoined);
    }
    if doc.words.contains(&format!("{al}-{bl}")) {
        return (Keep, Reason::SeenHyphenated);
    }
    if is_url_like(a) {
        return (Keep, Reason::UrlLike);
    }
    if a.contains('-') || b.contains('-') {
        return (Keep, Reason::HyphenInFragment);
    }
    if a_last.is_lowercase() && b_first.is_uppercase() {
        return (Keep, Reason::CapitalAfter);
    }
    if doc.english {
        if EN_SUFFIXES.iter().any(|s| bl == *s) {
            return (Join, Reason::EnSuffix);
        }
        let head = format!("{al}-");
        let heads_compound = doc
            .words
            .range(head.clone()..)
            .next()
            .is_some_and(|w| w.starts_with(&head));
        if al.chars().count() >= EN_HEAD_MIN && heads_compound {
            return (Keep, Reason::EnCompoundHead);
        }
        if al.chars().count() >= EN_HEAD_MIN && EN_COMPOUND_TAILS.contains(&bl.as_str()) {
            return (Keep, Reason::EnCompoundTail);
        }
    }
    if doc.portuguese {
        let a_last = base_letter(al.chars().last().unwrap_or(' '));
        let b_first = base_letter(bl.chars().next().unwrap_or(' '));
        // `micro-ondas`, `contra-ataque`, `anti-inflamatório`: Portuguese writes a hyphen
        // between a prefix and a word starting with the same vowel.
        if a_last == b_first && "aeiou".contains(a_last) {
            return (Keep, Reason::PtSameVowel);
        }
        // `h` only occurs inside a word in ch/lh/nh, which are never split.
        if b_first == 'h' {
            return (Keep, Reason::PtH);
        }
        // `segunda-feira`: never hyphenated as `segun-da` + … would be.
        if bl == "feira" && ["segunda", "terça", "quarta", "quinta", "sexta"].contains(&al.as_str())
        {
            return (Keep, Reason::PtWeekday);
        }
        // `fazê-lo`, `tratá-los`.
        let accented = al.chars().last().is_some_and(|ch| "áéíóúâêôã".contains(ch));
        if accented && ["lo", "la", "los", "las"].contains(&bl.as_str()) {
            return (Keep, Reason::PtClitic);
        }
    }
    (Join, Reason::Default)
}

/// English suffixes a typesetter leaves on the next line (`classifi-cation`,
/// `submis-sions`, `result-ing`): with one of these the break is never a compound.
const EN_SUFFIXES: &[&str] = &[
    "tion", "tions", "sion", "sions", "cation", "cations", "ment", "ments", "ing", "ings", "ity",
    "ities", "ness", "ly", "ed", "er", "ers", "es", "able", "ible", "ance", "ence", "ances",
    "ences", "ive", "ives", "ical", "ically", "ization", "izations", "ture", "tures", "ous", "ism",
    "ist", "ists", "ial",
];

/// Second elements of English adjective compounds, written with a hyphen after a noun
/// (`computer-based`, `fine-grained`, `large-scale`; arXiv 2502.12447 and 2509.23299).
/// Closed forms a typesetter could split the same way (`data-base`) are caught earlier
/// when the joined word appears elsewhere. Left out on purpose: `wise` (`other-wise`),
/// `free`, `wide`, `time`, `like`, all common as closed compounds too.
const EN_COMPOUND_TAILS: &[&str] = &[
    "based", "driven", "oriented", "specific", "aware", "grained", "related", "level", "scale",
    "agnostic",
];

/// Shortest first fragment taken as a compound head: two-letter syllables (`re`, `co`)
/// head compounds and plain hyphenations alike.
const EN_HEAD_MIN: usize = 3;

/// A URL: a scheme, `www.`, or a `/` and a `.` inside the token (`doi.org/10.1175/`).
/// A bare `/` is not enough: `input/out-` + `put` is prose.
pub(crate) fn is_url_like(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    l.contains("://") || l.starts_with("www.") || (l.contains('/') && l.contains('.'))
}

/// Chars that only a URL continuation has inside it (`gov/crnmap`, `BAMS-D-23-0236.1`).
const URL_CHARS: &[char] = &['/', '.', '-', '_', '?', '=', '#', '%', '&', '~'];

/// The last word of a line (`prev`) is a URL cut by the line break and the next line's
/// first word (`next`) continues it, so the two are glued without a space (achado 026,
/// defect 1: `https://rconnect.usgs.` / `gov/crnmap/CRNmap.html`).
///
/// `prev` must start with a scheme or `www.`, and must not end with `,` `;` `:` `)` `]`
/// `>` (a finished URL in a sentence; `https://` itself is allowed). `next`, without
/// trailing punctuation, must still hold a URL char, so a following word (`Accessed:`,
/// `The`, `Fig.`) never glues. After a `.` (`https://waterdata.`), which could end the
/// sentence, `next` must also start with a lowercase letter or a digit.
pub(crate) fn url_continues(prev: &str, next: &str) -> bool {
    let p = prev.trim_start_matches(['(', '[', '<', '"', '\u{201C}']);
    let lp = p.to_ascii_lowercase();
    let schemed = ["http://", "https://", "ftp://", "www."]
        .iter()
        .any(|s| lp.starts_with(s));
    if !schemed || (p.ends_with([',', ';', ':', ')', ']', '>']) && !p.ends_with("://")) {
        return false;
    }
    let n = next.trim_end_matches(['.', ',', ';', ':', ')', ']', '>', '"', '\u{201D}']);
    let Some(first) = n.chars().next() else {
        return false;
    };
    if !n.contains(URL_CHARS) {
        return false;
    }
    if p.ends_with('.') && !(first.is_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    true
}

/// Lowercase letter without its accent, for the vowel test.
fn base_letter(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' => 'a',
        'é' | 'ê' => 'e',
        'í' => 'i',
        'ó' | 'ô' | 'õ' => 'o',
        'ú' | 'ü' => 'u',
        _ => c,
    }
}

fn is_break(c: &Char) -> bool {
    c.ch.is_whitespace() || c.ch.is_control() || c.generated
}

/// Lowercase, U+00AD removed, leading and trailing non-alphanumerics trimmed.
fn clean_word(w: &str) -> String {
    w.chars()
        .filter(|&c| c != '\u{AD}')
        .collect::<String>()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Line-final hyphen candidates of a char sequence in reading order. A candidate whose
/// next word is not in `chars` (a break across pages, or the end of the text) is skipped.
pub fn candidates(chars: &[Char]) -> Vec<Candidate> {
    let mut out = Vec::new();
    for (h, hy) in chars.iter().enumerate() {
        if hy.kind != CharKind::LineEndHyphen {
            continue;
        }
        let start = chars[..h].iter().rposition(is_break).map_or(0, |p| p + 1);
        let before: String = chars[start..h].iter().map(|c| c.ch).collect();
        let Some(b0) = chars[h + 1..]
            .iter()
            .position(|c| !is_break(c))
            .map(|p| p + h + 1)
        else {
            continue;
        };
        let end = chars[b0..]
            .iter()
            .position(is_break)
            .map_or(chars.len(), |p| p + b0);
        let after_raw: String = chars[b0..end].iter().map(|c| c.ch).collect();
        let after = after_raw
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .to_string();
        let own_object = (|| {
            let prev = chars[start..h].last()?;
            let (po, ho) = (prev.source.object?, hy.source.object?);
            if po == ho {
                return Some(false);
            }
            let run = chars.iter().filter(|c| c.source.object == Some(po)).count();
            (run >= 2).then_some(true)
        })();
        out.push(Candidate {
            before,
            after,
            signals: HyphenSignals {
                actual_text: hy.source.actual_text.clone(),
                struct_actual_text: hy.source.struct_actual_text.clone(),
                hidden_before: hy.source.hidden_text_before.clone(),
                next_hidden_before: chars[b0].source.hidden_text_before.clone(),
                own_object,
            },
        });
    }
    out
}

impl DocEvidence {
    /// Evidence from every page's chars (each in reading order) and their candidates.
    pub fn from_pages(pages: &[Vec<Char>], portuguese: bool) -> Self {
        let mut ev = DocEvidence {
            portuguese,
            ..Default::default()
        };
        for chars in pages {
            for w in chars.windows(3) {
                let [p, h, n] = w else { continue };
                if h.ch != '-' || h.kind != CharKind::Text {
                    continue;
                }
                if !(p.ch.is_alphabetic() && n.ch.is_alphabetic()) {
                    continue;
                }
                let (Some(po), Some(ho), Some(no)) =
                    (p.source.object, h.source.object, n.source.object)
                else {
                    continue;
                };
                if ho != po && ho != no {
                    ev.midline_own += 1;
                } else {
                    ev.midline_in_run += 1;
                }
            }
            ev.marks_real_hyphens |= chars.iter().any(|c| {
                c.source.actual_text.as_deref() == Some("-")
                    || c.source.hidden_text_before.as_deref() == Some("-")
            });
            for cand in candidates(chars) {
                let s = &cand.signals;
                ev.marks_soft_hyphens |= s.struct_actual_text.as_deref() == Some(SOFT_HYPHEN)
                    || s.hidden_before.as_deref() == Some(SOFT_HYPHEN);
                match s.own_object {
                    Some(true) => ev.line_end_own += 1,
                    Some(false) => ev.line_end_in_run += 1,
                    None => {}
                }
            }
            // Words, skipping the two fragments around each line-final hyphen.
            let mut word = String::new();
            let mut skip_next = false;
            let mut flush = |word: &mut String, hyphen: bool, skip_next: &mut bool| {
                if !word.is_empty() {
                    if !hyphen && !*skip_next {
                        let w = clean_word(word);
                        if !w.is_empty() {
                            ev.words.insert(w);
                        }
                    }
                    *skip_next = hyphen;
                }
                word.clear();
            };
            let mut hyphen = false;
            for c in chars {
                if is_break(c) {
                    flush(&mut word, hyphen, &mut skip_next);
                    hyphen = false;
                } else if c.kind == CharKind::LineEndHyphen {
                    hyphen = true;
                } else {
                    word.push(c.ch);
                }
            }
            flush(&mut word, hyphen, &mut skip_next);
        }
        ev.separates_hyphen_objects = ev.line_end_own > ev.line_end_in_run;
        ev
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CharSource, Rect, Style};

    fn cand(before: &str, after: &str) -> Candidate {
        Candidate {
            before: before.into(),
            after: after.into(),
            signals: HyphenSignals::default(),
        }
    }

    fn doc() -> DocEvidence {
        DocEvidence::default()
    }

    #[test]
    fn structural_evidence_comes_first() {
        let mut c = cand("segunda", "feira");
        c.signals.struct_actual_text = Some("\u{AD}".into());
        assert_eq!(decide(&c, &doc()).0, Decision::Join);
        let mut c = cand("hipertextografia", "mente");
        c.signals.hidden_before = Some("\u{AD}".into());
        assert_eq!(
            decide(&c, &doc()),
            (Decision::Join, Reason::HiddenSoftHyphen)
        );
        let mut c = cand("des-en-vol", "vi-men-to");
        c.signals.next_hidden_before = Some("-".into());
        assert_eq!(decide(&c, &doc()), (Decision::Keep, Reason::RepeatedHyphen));
        let mut c = cand("pas", "sa-gem");
        c.signals.actual_text = Some("-".into());
        // Even with the document rule 2.a active.
        let d = DocEvidence {
            marks_real_hyphens: true,
            ..doc()
        };
        assert_eq!(decide(&c, &d), (Decision::Keep, Reason::ActualTextHyphen));
    }

    #[test]
    fn document_conventions() {
        let typst = DocEvidence {
            marks_real_hyphens: true,
            ..doc()
        };
        assert_eq!(decide(&cand("hife", "nização"), &typst).0, Decision::Join);
        let tagged = DocEvidence {
            marks_soft_hyphens: true,
            ..doc()
        };
        assert_eq!(
            decide(&cand("beija", "flor"), &tagged),
            (Decision::Keep, Reason::DocMarksSoftHyphens)
        );
        let lo = DocEvidence {
            separates_hyphen_objects: true,
            ..doc()
        };
        let mut c = cand("beija", "flor");
        c.signals.own_object = Some(false);
        assert_eq!(decide(&c, &lo), (Decision::Keep, Reason::InsideRun));
        c.signals.own_object = Some(true);
        assert_eq!(decide(&c, &lo), (Decision::Join, Reason::OwnObject));
        // Same object as the letters, but the document never separates: no decision.
        c.signals.own_object = Some(false);
        assert_eq!(decide(&c, &doc()).1, Reason::Default);
    }

    #[test]
    fn lexical_rules() {
        let d = DocEvidence {
            words: ["hifenização", "segunda-feira"]
                .into_iter()
                .map(String::from)
                .collect(),
            portuguese: true,
            ..doc()
        };
        let r = |a: &str, b: &str| decide(&cand(a, b), &d);
        assert_eq!(r("NBR", "6023"), (Decision::Keep, Reason::DigitOrCapitals));
        // `La-` / `TeX`: a capital after a lowercase letter keeps the hyphen (`Woon-Seng`,
        // `Centro-Oeste`) unless the joined word is seen elsewhere.
        assert_eq!(r("La", "TeX"), (Decision::Keep, Reason::CapitalAfter));
        let latex = DocEvidence {
            words: ["latex".to_string()].into(),
            ..doc()
        };
        assert_eq!(decide(&cand("La", "TeX"), &latex).1, Reason::SeenJoined);
        assert_eq!(r("terça", "feira"), (Decision::Keep, Reason::PtWeekday));
        assert_eq!(r("Hife", "nização"), (Decision::Join, Reason::SeenJoined));
        assert_eq!(
            r("segunda", "feira"),
            (Decision::Keep, Reason::SeenHyphenated)
        );
        assert_eq!(r("micro", "ondas"), (Decision::Keep, Reason::PtSameVowel));
        assert_eq!(r("arco", "íris").1, Reason::Default);
        assert_eq!(r("disse", "lhe").1, Reason::Default);
        assert_eq!(r("super", "homem"), (Decision::Keep, Reason::PtH));
        assert_eq!(r("fazê", "lo"), (Decision::Keep, Reason::PtClitic));
        assert_eq!(r("compo", "sição"), (Decision::Join, Reason::Default));
        let not_pt = DocEvidence {
            portuguese: false,
            ..d
        };
        assert_eq!(decide(&cand("micro", "ondas"), &not_pt).0, Decision::Join);
        assert_eq!(decide(&cand("", ""), &not_pt).0, Decision::Join);
    }

    #[test]
    fn word_puts_real_hyphens_in_their_own_objects() {
        // arXiv 2509.09931 (Word): mid-line hyphens 35 own / 0 in a run.
        let word = DocEvidence {
            separates_hyphen_objects: true,
            midline_own: 35,
            ..doc()
        };
        let mut c = cand("classifi", "cation");
        c.signals.own_object = Some(false);
        assert_eq!(
            decide(&c, &word),
            (Decision::Join, Reason::RunUnlikeRealHyphens)
        );
        let mut c = cand("CNN", "GRU");
        c.signals.own_object = Some(true);
        assert_eq!(
            decide(&c, &word),
            (Decision::Keep, Reason::ObjectLikeRealHyphens)
        );
        // LibreOffice: mid-line hyphens inside runs (0 own / 36). A few kerned-apart
        // hyphens do not flip the rule.
        let lo = DocEvidence {
            separates_hyphen_objects: true,
            midline_own: 2,
            midline_in_run: 36,
            ..doc()
        };
        assert_eq!(decide(&c, &lo), (Decision::Join, Reason::OwnObject));
    }

    #[test]
    fn language_independent_lexical_cues() {
        let r = |a: &str, b: &str| decide(&cand(a, b), &doc());
        assert_eq!(
            r("state-of-the", "art"),
            (Decision::Keep, Reason::HyphenInFragment)
        );
        assert_eq!(
            r("pas", "sa-gem"),
            (Decision::Keep, Reason::HyphenInFragment)
        );
        assert_eq!(
            r("https://news.harvard.edu/gazette/generative", "ai"),
            (Decision::Keep, Reason::UrlLike)
        );
        assert_eq!(r("Woon", "Seng"), (Decision::Keep, Reason::CapitalAfter));
        // A plain `/` is prose.
        assert_eq!(r("input/out", "put").1, Reason::Default);
    }

    #[test]
    fn english_cues() {
        let en = DocEvidence {
            english: true,
            words: ["self-supervised".to_string()].into(),
            ..doc()
        };
        let r = |a: &str, b: &str| decide(&cand(a, b), &en);
        assert_eq!(
            r("self", "critic"),
            (Decision::Keep, Reason::EnCompoundHead)
        );
        assert_eq!(
            r("computer", "based"),
            (Decision::Keep, Reason::EnCompoundTail)
        );
        assert_eq!(r("self", "ing"), (Decision::Join, Reason::EnSuffix));
        assert_eq!(r("classifi", "cation"), (Decision::Join, Reason::EnSuffix));
        assert_eq!(r("per", "form"), (Decision::Join, Reason::Default));
        // Not English: no English cues.
        assert_eq!(
            decide(&cand("self", "critic"), &doc()),
            (Decision::Join, Reason::Default)
        );
    }

    #[test]
    fn urls_cut_at_the_line_end() {
        for (a, b) in [
            ("https://rconnect.usgs.", "gov/crnmap/CRNmap.html"),
            ("https://", "dashboard.waterdata.usgs.gov/."),
            ("https://doi.org/10.1175/", "BAMS-D-23-0236.1."),
            ("(https://www.usgs.gov/", "programs/groundwater-and"),
            ("www.example.com/a", "b_c.html"),
        ] {
            assert!(url_continues(a, b), "{a} + {b}");
        }
        for (a, b) in [
            // The next word is prose.
            ("https://ai.stanford.edu/blog/teaching/.", "Accessed:"),
            ("https://example.com/", "Fig."),
            ("https://example.com/", "The"),
            // The URL is finished.
            ("https://example.com/a,", "b.c"),
            ("(https://example.com/a)", "b.c"),
            // After a `.`, a capital starts a sentence.
            ("https://example.com.", "The.end"),
            // Not a URL.
            ("example.com/", "a.b"),
            ("and/or", "x.y"),
        ] {
            assert!(!url_continues(a, b), "{a} + {b}");
        }
    }

    fn ch(c: char, x: f32, base: f32, obj: Option<u32>) -> Char {
        Char {
            ch: c,
            bbox: Rect::new(x, base - 9.0, x + 5.0, base + 2.0),
            ink: None,
            baseline: base,
            size: 10.0,
            font: "Serif".into(),
            style: Style::default(),
            generated: c.is_whitespace(),
            kind: if c == '-' {
                CharKind::LineEndHyphen
            } else {
                CharKind::Text
            },
            source: CharSource {
                object: obj,
                ..Default::default()
            },
            direction: Default::default(),
        }
    }

    /// `"um beija" "-"` / `"\r\n"` / `"flor, e"`: objects 0, 1 and 2.
    fn line_pair(hyphen_obj: u32) -> Vec<Char> {
        let mut v = Vec::new();
        for (i, c) in "um beija".chars().enumerate() {
            v.push(ch(c, i as f32 * 5.0, 100.0, (c != ' ').then_some(0)));
        }
        v.push(ch('-', 40.0, 100.0, Some(hyphen_obj)));
        v.push(ch('\r', 45.0, 100.0, None));
        v.push(ch('\n', 45.0, 100.0, None));
        for (i, c) in "flor, e".chars().enumerate() {
            v.push(ch(c, i as f32 * 5.0, 112.0, (c != ' ').then_some(2)));
        }
        v
    }

    #[test]
    fn candidates_from_chars() {
        let c = candidates(&line_pair(1));
        assert_eq!(c.len(), 1);
        assert_eq!(
            (c[0].before.as_str(), c[0].after.as_str()),
            ("beija", "flor")
        );
        assert_eq!(c[0].signals.own_object, Some(true));
        assert_eq!(candidates(&line_pair(0))[0].signals.own_object, Some(false));
        // Nothing after the hyphen: skipped.
        let mut v = line_pair(1);
        v.truncate(9);
        assert!(candidates(&v).is_empty());
    }

    #[test]
    fn one_stray_own_object_does_not_flip_the_document() {
        // Many in-run hyphens and one kerned apart: the lexical rules must still run.
        let mut chars = line_pair(1);
        for _ in 0..5 {
            chars.extend(line_pair(0));
        }
        let ev = DocEvidence::from_pages(&[chars], false);
        assert!(ev.line_end_own >= 1 && ev.line_end_in_run > ev.line_end_own);
        assert!(!ev.separates_hyphen_objects);
        let mut c = cand("beija", "flor");
        c.signals.own_object = Some(false);
        assert_eq!(decide(&c, &ev).1, Reason::Default);
    }

    #[test]
    fn evidence_skips_break_fragments() {
        let ev = DocEvidence::from_pages(&[line_pair(1)], false);
        assert!(ev.separates_hyphen_objects && !ev.marks_real_hyphens);
        let words: Vec<&str> = ev.words.iter().map(String::as_str).collect();
        assert_eq!(words, ["e", "um"]);
    }
}

/// Validation on the generated two-column corpus against `source.md` (achado 009). Needs
/// PDFium, which this crate only loads at run time: skipped with a message without it.
/// There is no library target, so this lives here instead of `tests/`.
#[cfg(test)]
mod corpus {
    use std::path::Path;

    use super::*;
    use crate::layout::extract;
    use crate::{engine, tags};
    use pdfium_render::prelude::PdfiumLibraryBindingsAccessor;

    /// Expected decision from the source text: `a-b` in it means keep, `ab` means join.
    fn expected(src: &str, c: &Candidate) -> Option<Decision> {
        let (a, b) = (c.before.to_lowercase(), c.after.to_lowercase());
        if b.is_empty() {
            return None;
        }
        if src.contains(&format!("{a}-{b}")) {
            Some(Decision::Keep)
        } else if src.contains(&format!("{a}{b}")) {
            Some(Decision::Join)
        } else {
            None
        }
    }

    #[derive(Default)]
    struct Row {
        decided: usize,
        /// No `a-b` nor `ab` in the source: the two breaks across pages, where the next
        /// "word" is the page number (no header/footer removal yet).
        unknown: Vec<String>,
        /// Errors with every rule, Portuguese cues on.
        errors: Vec<String>,
        /// Errors without the Portuguese cues.
        errors_no_pt: usize,
        /// Errors with the lexical rules only (no marks, no document conventions):
        /// the achado 003 baseline.
        errors_lexical: usize,
        reasons: std::collections::BTreeMap<Reason, usize>,
    }

    fn evaluate(pdfium: &pdfium_render::prelude::Pdfium, producer: &str, src: &str) -> Option<Row> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/two-columns");
        let file = dir.join(format!("out/{producer}.pdf"));
        let doc = pdfium.load_pdf_from_file(&file, None).ok()?;
        let raw = tags::RawDoc::open(doc.bindings(), &file.to_string_lossy());
        let pages: Vec<Vec<Char>> = (0..doc.pages().len())
            .filter_map(|i| {
                let page = doc.pages().get(i).ok()?;
                let rp = raw.as_ref().and_then(|d| d.page(i));
                Some(extract::page_chars(&page, rp.as_ref()))
            })
            .collect();
        let ev = DocEvidence::from_pages(&pages, true);
        let ev_no_pt = DocEvidence {
            portuguese: false,
            ..ev.clone()
        };
        let ev_lexical = DocEvidence {
            marks_real_hyphens: false,
            marks_soft_hyphens: false,
            separates_hyphen_objects: false,
            ..ev.clone()
        };
        let mut row = Row::default();
        for c in pages.iter().flat_map(|p| candidates(p)) {
            let Some(want) = expected(src, &c) else {
                row.unknown.push(format!("{}-/{}", c.before, c.after));
                continue;
            };
            row.decided += 1;
            let (got, why) = decide(&c, &ev);
            *row.reasons.entry(why).or_default() += 1;
            if got != want {
                row.errors
                    .push(format!("{got:?} {}-/{} ({why:?})", c.before, c.after));
            }
            row.errors_no_pt += usize::from(decide(&c, &ev_no_pt).0 != want);
            let bare = Candidate {
                signals: HyphenSignals::default(),
                ..c.clone()
            };
            row.errors_lexical += usize::from(decide(&bare, &ev_lexical).0 != want);
        }
        Some(row)
    }

    #[test]
    fn two_columns_against_source() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus/generated/two-columns");
        let src = std::fs::read_to_string(dir.join("source.md"))
            .expect("source.md")
            .replace('\u{AD}', "")
            .to_lowercase();
        // (producer, max errors with Portuguese cues, without): measured in achado 009,
        // LaTeX 5 → 1 with the lexical cues of achado 026 (left: `ex-presidente`).
        const LIMITS: &[(&str, usize, usize)] = &[
            ("pandoc-lualatex", 1, 3),
            ("pandoc-typst", 0, 0),
            ("libreoffice", 0, 0),
            ("libreoffice-tagged", 0, 0),
            ("chrome", 0, 0),
        ];
        // PDFium can be bound only once per process.
        let Ok(pdfium) = engine::load() else {
            eprintln!("SKIPPED: PDFium not found (set PDFSIFT_PDFIUM to run this test)");
            return;
        };
        for (producer, max_pt, max) in LIMITS {
            let row = evaluate(pdfium, producer, &src).expect("corpus PDF opens");
            eprintln!(
                "{producer}: {} decided, {} errors (pt), {} (no pt), {} (lexical only); unknown {:?}; reasons {:?}",
                row.decided,
                row.errors.len(),
                row.errors_no_pt,
                row.errors_lexical,
                row.unknown,
                row.reasons
            );
            for e in &row.errors {
                eprintln!("    {e}");
            }
            assert!(
                row.errors.len() <= *max_pt && row.errors_no_pt <= *max,
                "{producer}: {:?}",
                row.errors
            );
        }
    }
}
