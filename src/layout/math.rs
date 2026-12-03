//! Display fractions (achado 039): a numerator line over a fraction bar (a thin
//! horizontal rule) over a denominator line, with the parts of the equation that sit on
//! the bar's axis to the left and right (`X =`, big parentheses, `× 100`). Grouping makes
//! each of them a block of its own, and the numerator and denominator one block (they
//! are 1.34 em apart), so the text came out as `num den`, then `X =`, `× 100`, `(`.
//!
//! [`linear_fractions`] rewrites such an equation as one block of one line in linear
//! form, `X = ((num) / (den)) × 100`, which reads correctly as plain text. A pure
//! function over the grouped [`Page`]; conservative: one numerator line and one
//! denominator line, each the only line over (under) the bar, both centred on it.

use super::{Block, Line, Page, Rect, Style, Word};

/// Numerator baseline at most this far above the bar's top (em of the numerator).
/// Google Docs equation: 0.25 em (8.5 pt text, 2 pt bar).
pub const NUM_ABOVE: f32 = 0.6;

/// Denominator baseline at most this far below the bar's bottom (em). Google Docs:
/// 0.86 em (the descender-free cap height plus a gap).
pub const DEN_BELOW: f32 = 1.3;

/// Numerator and denominator are centred on the bar within this (em). Google Docs:
/// both within 0.1 em of the bar's centre.
pub const CENTRE_TOL: f32 = 1.0;

/// Numerator and denominator stay within the bar's ends, give or take this (em).
/// Google Docs: 0.5–0.6 em inside each end.
pub const INSIDE_TOL: f32 = 0.5;

/// The bar is at most this much (em) wider than the wider of numerator and
/// denominator. Google Docs: 1.0 em (8.4 pt at 8.5 pt).
pub const BAR_OVERHANG: f32 = 2.0;

/// A part on the axis is at most this far (em of the part) from the next part toward the
/// bar. Google Docs: `X =` to `(` 0.30 em, `)` to `×` 0.19 em; the big parentheses
/// overlap the bar's ends.
pub const SIDE_GAP: f32 = 1.5;

/// Nothing else (no line, no other rule) within this many em left or right of the
/// bar at the height of the numerator, the denominator or the bar. A rule under a table
/// header has the next cells beside its lines, and Chrome draws such rules as one
/// segment per cell (kitchen-sink and hard-tables Chrome, achado 030).
pub const CLEAR: f32 = 3.0;

/// One line of the page: block and line index.
type At = (usize, usize);

/// Rewrites every display fraction of the page in linear form (see the module docs).
pub fn linear_fractions(page: &mut Page) {
    let rules = page.rules.clone();
    for bar in &rules {
        if let Some(eq) = find(page, bar) {
            rewrite(page, &eq);
        }
    }
}

struct Equation {
    num: At,
    den: At,
    /// Blocks on the axis, left to right, left of the bar and right of it.
    left: Vec<usize>,
    right: Vec<usize>,
}

fn line(page: &Page, (b, l): At) -> Option<&Line> {
    page.blocks.get(b)?.lines.get(l)
}

fn lines(page: &Page) -> impl Iterator<Item = (At, &Line)> {
    page.blocks.iter().enumerate().flat_map(|(b, blk)| {
        blk.lines
            .iter()
            .enumerate()
            .map(move |(l, line)| ((b, l), line))
    })
}

fn usable(l: &Line) -> bool {
    l.size.is_finite() && l.size > 0.0 && l.baseline.is_finite() && !l.words.is_empty()
}

fn find(page: &Page, bar: &Rect) -> Option<Equation> {
    if bar.width().is_nan() || bar.width() <= 0.0 {
        return None;
    }
    // Mostly over the bar: the big parentheses only touch its ends (Google Docs: 1.5 of
    // 5 pt), and their baseline lies under the bar like the denominator's.
    let over = |l: &Line| 2.0 * l.bbox.h_overlap(bar) > l.bbox.width() && usable(l);
    let above: Vec<At> = lines(page)
        .filter(|(_, l)| {
            over(l) && l.baseline <= bar.top && bar.top - l.baseline <= NUM_ABOVE * l.size
        })
        .map(|(at, _)| at)
        .collect();
    let below: Vec<At> = lines(page)
        .filter(|(_, l)| {
            over(l) && l.baseline > bar.bottom && l.baseline - bar.bottom <= DEN_BELOW * l.size
        })
        .map(|(at, _)| at)
        .collect();
    let ([num], [den]) = (above.as_slice(), below.as_slice()) else {
        return None;
    };
    let (n, d) = (line(page, *num)?, line(page, *den)?);
    let s = n.size.max(d.size);
    // Centred on the bar and within it: in a LaTeX display (arXiv 2509.23299,
    // `1/(t−r) ∫_r^t`) the integral's lower limit shares the denominator's baseline and
    // its line runs past the bar.
    let centred = |l: &Line| {
        (l.bbox.center_x() - bar.center_x()).abs() <= CENTRE_TOL * s
            && l.bbox.left >= bar.left - INSIDE_TOL * s
            && l.bbox.right <= bar.right + INSIDE_TOL * s
    };
    let wide = n.bbox.width().max(d.bbox.width());
    if (n.size - d.size).abs() > 0.05 * s
        || !centred(n)
        || !centred(d)
        || bar.width() > wide + BAR_OVERHANG * s
    {
        return None;
    }
    // Alone at its height: no other rule beside the bar, and no line beside the numerator
    // or the denominator except the parts on the axis.
    let reach = CLEAR * s;
    let axis = (bar.top + bar.bottom) / 2.0;
    let wide_bar = Rect::new(bar.left - reach, bar.top, bar.right + reach, bar.bottom);
    let beside_rule = page.rules.iter().any(|r| {
        r != bar
            && r.h_overlap(&wide_bar) > 0.0
            && r.top <= bar.bottom + 1.0
            && r.bottom >= bar.top - 1.0
    });
    let on_axis_line =
        |l: &Line| l.baseline - 0.7 * l.size <= axis && axis <= l.baseline + 0.2 * l.size;
    let band = |l: &Line, of: &Line| (l.baseline - of.baseline).abs() <= 0.5 * of.size;
    let crowded = lines(page).any(|(at, l)| {
        at != *num
            && at != *den
            && usable(l)
            && !on_axis_line(l)
            && l.bbox.h_overlap(&wide_bar) > 0.0
            && (band(l, n) || band(l, d))
    });
    if beside_rule || crowded {
        return None;
    }
    // Their blocks hold nothing else.
    let parts = [*num, *den];
    if parts
        .iter()
        .any(|&(b, _)| (0..page.blocks[b].lines.len()).any(|l| !parts.contains(&(b, l))))
    {
        return None;
    }
    // One-line blocks on the axis (their core holds the bar), chained toward the bar.
    let on_axis: Vec<(usize, &Line)> = page
        .blocks
        .iter()
        .enumerate()
        .filter(|(b, blk)| !parts.iter().any(|p| p.0 == *b) && blk.lines.len() == 1)
        .filter_map(|(b, blk)| Some((b, blk.lines.first()?)))
        .filter(|(_, l)| usable(l) && on_axis_line(l))
        .collect();
    let mut left = Vec::new();
    let mut edge = bar.left;
    loop {
        let next = on_axis
            .iter()
            .filter(|(b, l)| {
                !left.contains(b)
                    && l.bbox.center_x() < edge
                    && l.bbox.right <= edge + 0.5 * l.size
                    && edge - l.bbox.right <= SIDE_GAP * l.size
            })
            .max_by(|a, b| a.1.bbox.right.total_cmp(&b.1.bbox.right));
        let Some((b, l)) = next else { break };
        left.push(*b);
        edge = l.bbox.left;
    }
    left.reverse();
    let mut right = Vec::new();
    let mut edge = bar.right;
    loop {
        let next = on_axis
            .iter()
            .filter(|(b, l)| {
                !right.contains(b)
                    && l.bbox.center_x() > edge
                    && l.bbox.left >= edge - 0.5 * l.size
                    && l.bbox.left - edge <= SIDE_GAP * l.size
            })
            .min_by(|a, b| a.1.bbox.left.total_cmp(&b.1.bbox.left));
        let Some((b, l)) = next else { break };
        right.push(*b);
        edge = l.bbox.right;
    }
    Some(Equation {
        num: *num,
        den: *den,
        left,
        right,
    })
}

/// A word that is not on the page (no chars): a parenthesis or the slash.
fn synthetic(text: &str, at: &Line, glued: bool) -> Word {
    Word {
        text: text.into(),
        bbox: Rect::new(at.bbox.left, at.bbox.top, at.bbox.left, at.bbox.bottom),
        baseline: at.baseline,
        size: at.size,
        font: String::new(),
        style: Style::default(),
        glued,
        len: text.chars().count(),
        chars: 0..0,
        figure: None,
        flat: false,
    }
}

/// The words of `l`, moved onto the equation's line: their chars are dropped, so later
/// stages do not read the numerator, raised above the axis, as a superscript.
fn moved(l: &Line, first_glued: Option<bool>) -> Vec<Word> {
    l.words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let mut w = w.clone();
            w.chars = 0..0;
            if i == 0
                && let Some(g) = first_glued
            {
                w.glued = g;
            }
            w
        })
        .collect()
}

fn rewrite(page: &mut Page, eq: &Equation) {
    let (Some(n), Some(d)) = (line(page, eq.num).cloned(), line(page, eq.den).cloned()) else {
        return;
    };
    let side = |b: usize| page.blocks[b].lines.first().cloned();
    let lefts: Vec<Line> = eq.left.iter().filter_map(|&b| side(b)).collect();
    let rights: Vec<Line> = eq.right.iter().filter_map(|&b| side(b)).collect();
    let mut words: Vec<Word> = Vec::new();
    let mut glue_next = false;
    for l in &lefts {
        words.extend(moved(l, (!words.is_empty() && glue_next).then_some(true)));
        glue_next = l.text().ends_with(['(', '[']);
    }
    let first = words.is_empty();
    words.push(synthetic("(", &n, !first && glue_next));
    words.extend(moved(&n, Some(true)));
    words.push(synthetic(")", &n, true));
    words.push(synthetic("/", &n, false));
    words.push(synthetic("(", &d, false));
    words.extend(moved(&d, Some(true)));
    words.push(synthetic(")", &d, true));
    for l in &rights {
        let close = l.text().starts_with([')', ']']);
        words.extend(moved(l, Some(close)));
    }
    // The line's size and baseline: the axis parts with letters or digits (`X =`), not
    // the big parentheses; the fraction's own without them.
    let axis = lefts
        .iter()
        .chain(&rights)
        .filter(|l| l.text().chars().any(char::is_alphanumeric))
        .max_by(|a, b| a.size.total_cmp(&b.size));
    let (size, baseline) = axis.map_or((n.size, d.baseline), |l| (l.size, l.baseline));
    let mut bbox = n.bbox.union(&d.bbox);
    for l in lefts.iter().chain(&rights) {
        bbox = bbox.union(&l.bbox);
    }
    let merged = Line {
        words,
        bbox,
        baseline,
        size,
        style: n.style,
    };
    let mut gone: Vec<usize> = eq
        .left
        .iter()
        .chain(&eq.right)
        .copied()
        .chain([eq.num.0, eq.den.0])
        .collect();
    gone.sort_unstable();
    gone.dedup();
    let Some(&keep) = gone.first() else { return };
    let region = page.blocks[keep].region;
    page.blocks[keep] = Block {
        lines: vec![merged],
        bbox,
        size,
        style: n.style,
        region,
    };
    for &b in gone.iter().skip(1).rev() {
        page.blocks.remove(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{Region, frame::Frame};

    fn word(text: &str, x: f32, base: f32, size: f32) -> Word {
        let w = 0.5 * size * text.chars().count() as f32;
        Word {
            text: text.into(),
            bbox: Rect::new(x, base - 0.9 * size, x + w, base + 0.25 * size),
            baseline: base,
            size,
            font: "Math".into(),
            style: Style::default(),
            glued: false,
            len: text.chars().count(),
            chars: 0..0,
            figure: None,
            flat: false,
        }
    }

    /// A line of words starting at `x`, 0.25 em apart.
    fn line_of(text: &str, x: f32, base: f32, size: f32) -> Line {
        let mut ws = Vec::new();
        let mut x = x;
        for t in text.split(' ') {
            let w = word(t, x, base, size);
            x = w.bbox.right + 0.25 * size;
            ws.push(w);
        }
        let bbox = ws.iter().skip(1).fold(ws[0].bbox, |a, w| a.union(&w.bbox));
        Line {
            words: ws,
            bbox,
            baseline: base,
            size,
            style: Style::default(),
        }
    }

    fn block(lines: Vec<Line>) -> Block {
        let bbox = lines
            .iter()
            .skip(1)
            .fold(lines[0].bbox, |a, l| a.union(&l.bbox));
        Block {
            size: lines[0].size,
            lines,
            bbox,
            style: Style::default(),
            region: 0,
        }
    }

    /// The Google Docs layout of achado 039, with made-up words: `X =` and `× 100` at
    /// 12 pt on the axis, big parentheses at 22.5 pt, numerator and denominator at
    /// 8.5 pt over and under a 2 pt bar.
    fn equation_page(bar: Rect) -> Page {
        // Numerator and denominator centred on 350.
        let num = line_of("soma das partes", 350.0 - 0.5 * 8.5 * 7.5, 717.4, 8.5);
        let den = line_of(
            "total das partes todas",
            350.0 - 0.5 * 8.5 * 11.0,
            728.8,
            8.5,
        );
        Page {
            number: 1,
            width: 612.0,
            height: 792.0,
            regions: vec![Region {
                rect: Rect::new(70.0, 40.0, 560.0, 750.0),
                band: 0,
                column: 0,
                columns: 1,
            }],
            blocks: vec![
                block(vec![line_of("Antes da fórmula:", 70.0, 690.0, 12.0)]),
                block(vec![num, den]),
                block(vec![line_of("X =", 268.0, 723.8, 12.0)]),
                block(vec![line_of("× 100", 414.0, 723.8, 12.0)]),
                block(vec![line_of("(", 286.0, 726.4, 22.5)]),
                block(vec![line_of(")", 400.5, 726.4, 22.5)]),
            ],
            furniture: Vec::new(),
            chars: Vec::new(),
            rules: vec![bar],
            tag_cells: Vec::new(),
            frame: Frame::upright(612.0, 792.0),
        }
    }

    fn texts(p: &Page) -> Vec<String> {
        p.blocks
            .iter()
            .map(|b| {
                b.lines
                    .iter()
                    .map(Line::text)
                    .collect::<Vec<_>>()
                    .join(" / ")
            })
            .collect()
    }

    #[test]
    fn display_fraction_becomes_linear() {
        let mut p = equation_page(Rect::new(300.0, 719.5, 400.0, 721.5));
        linear_fractions(&mut p);
        assert_eq!(
            texts(&p),
            [
                "Antes da fórmula:",
                "X = ((soma das partes) / (total das partes todas)) × 100"
            ]
        );
        assert_eq!(p.blocks[1].size, 12.0);
    }

    #[test]
    fn without_a_bar_nothing_changes() {
        let mut p = equation_page(Rect::new(300.0, 719.5, 400.0, 721.5));
        p.rules.clear();
        let before = p.clone();
        linear_fractions(&mut p);
        assert_eq!(p, before);
    }

    #[test]
    fn a_table_rule_is_no_fraction_bar() {
        // A rule much wider than the lines around it (a table's): untouched.
        let mut p = equation_page(Rect::new(70.0, 719.5, 560.0, 721.5));
        let before = p.clone();
        linear_fractions(&mut p);
        assert_eq!(p, before);
    }

    #[test]
    fn a_header_rule_with_cells_beside_it_is_no_fraction_bar() {
        // A table: the next column's header and first cell beside the numerator and the
        // denominator, and Chrome's rule segment of that cell next to the bar.
        let mut p = equation_page(Rect::new(300.0, 719.5, 400.0, 721.5));
        p.blocks
            .push(block(vec![line_of("Coluna", 420.0, 717.4, 8.5)]));
        let before = p.clone();
        linear_fractions(&mut p);
        assert_eq!(p, before);
        let mut p = equation_page(Rect::new(300.0, 719.5, 400.0, 721.5));
        p.rules.push(Rect::new(400.0, 719.5, 480.0, 721.5));
        let before = p.clone();
        linear_fractions(&mut p);
        assert_eq!(p, before);
    }
}
