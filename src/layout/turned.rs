//! Turned text on an upright page (achado 037): glyphs whose baseline is not horizontal on
//! the displayed page. Grouping works on horizontal lines, so each run of turned glyphs is
//! laid back flat where it stands, and runs outside the page's upright text (the arXiv side
//! stamp, a "Preprint" label in the right margin) or at an odd angle (diagonal watermarks)
//! are marked so the caller puts them with the page furniture, out of the reading order.
//!
//! A run inside the text keeps its place: a `\rotatebox{90}` table header becomes a word at
//! the foot of its column, on the header row's baseline, so the table keeps its header.
//!
//! Pure, over [`Char`]; unit-tested with synthetic chars.

use super::frame::Direction;
use super::{Char, Rect};

/// Largest distance across the reading direction, in em of the run, between the centre of
/// a glyph and the run's previous glyph for both to be on one turned line. Glyph boxes of
/// one line share their across-extent exactly (arXiv 2502.12447 stamp: every loose box at
/// x = 14.18, 22.12 wide); lines of a turned paragraph would be a leading (≥ 1 em) apart,
/// none in the corpus.
pub const ACROSS_TOL: f32 = 0.3;

/// Largest gap along the reading direction, in em, inside one run. Word spaces in the
/// corpus are 0.17–0.6 em (achado 002); the arXiv stamp's double spaces leave 0.25 em
/// between the space glyph and the next one (5.0 pt at 20 pt). The turned headers of
/// handmade p. 8 are 50 pt (5 em) apart across, so they never join.
pub const ALONG_GAP: f32 = 1.5;

/// A run of turned glyphs that reads as one line. Indices into the page's chars, in
/// extraction (content-stream) order, which is the run's reading order.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub chars: Vec<usize>,
    pub direction: Direction,
    pub bbox: Rect,
    pub size: f32,
    /// Outside the horizontal extent of the page's upright text, or at an odd angle:
    /// furniture, not body text.
    pub margin: bool,
}

fn turned(c: &Char) -> bool {
    c.direction != Direction::Upright
        && !c.ch.is_whitespace()
        && c.size > 0.0
        && c.bbox.left.is_finite()
}

/// (along, across) coordinates of a box's centre and its extent along the reading
/// direction, for a turned direction.
fn axes(d: Direction, r: &Rect) -> (f32, f32, f32, f32) {
    let cx = r.center_x();
    let cy = (r.top + r.bottom) / 2.0;
    match d {
        // Reads bottom to top: along = -y.
        Direction::Up => (-r.bottom, -r.top, cx, cy),
        Direction::Down => (r.top, r.bottom, cx, cy),
        Direction::UpsideDown => (-r.right, -r.left, cy, cx),
        _ => (r.left, r.right, cy, cx),
    }
}

/// Groups the page's turned glyphs into runs (whitespace between two glyphs of a run
/// belongs to it) and decides which are margin text.
pub fn runs(chars: &[Char]) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    // Pending whitespace after the last turned glyph, joined to the run only if the run
    // goes on.
    let mut ws: Vec<usize> = Vec::new();
    let mut open = false;
    for (i, c) in chars.iter().enumerate() {
        if !turned(c) {
            if open && c.ch.is_whitespace() {
                ws.push(i);
            } else {
                open = false;
                ws.clear();
            }
            continue;
        }
        let joins = open
            && out.last().is_some_and(|r| {
                let Some(&last) = r.chars.last() else {
                    return false;
                };
                let p = &chars[last];
                if r.direction != c.direction {
                    return false;
                }
                let size = p.size.min(c.size);
                let (_, p_end, p_across, _) = axes(r.direction, &p.bbox);
                let (c_start, _, c_across, _) = axes(r.direction, &c.bbox);
                (c_across - p_across).abs() <= ACROSS_TOL * size
                    && c_start - p_end <= ALONG_GAP * size
                    // Backwards by more than a glyph: a new line or a new label.
                    && c_start - p_end >= -size
            });
        if joins {
            let r = out.last_mut().expect("joins implies a run");
            r.chars.append(&mut ws);
            r.chars.push(i);
            r.bbox = r.bbox.union(&c.bbox);
        } else {
            ws.clear();
            out.push(Run {
                chars: vec![i],
                direction: c.direction,
                bbox: c.bbox,
                size: 0.0,
                margin: false,
            });
        }
        open = true;
    }
    // Horizontal extent of the upright text: what is wholly left or right of it is in a
    // margin. No upright text (a page of turned labels only): nothing is margin.
    let upright = chars
        .iter()
        .filter(|c| c.direction == Direction::Upright && !c.ch.is_whitespace() && c.size > 0.0)
        .map(|c| (c.bbox.left, c.bbox.right))
        .filter(|(l, r)| l.is_finite() && r.is_finite())
        .fold(None, |acc: Option<(f32, f32)>, (l, r)| {
            Some(acc.map_or((l, r), |(a, b)| (a.min(l), b.max(r))))
        });
    for r in &mut out {
        let mut sizes: Vec<f32> = r
            .chars
            .iter()
            .map(|&i| chars[i].size)
            .filter(|s| *s > 0.0)
            .collect();
        sizes.sort_by(f32::total_cmp);
        r.size = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
        let outside = upright.is_some_and(|(l, rt)| r.bbox.right <= l || r.bbox.left >= rt);
        r.margin = r.direction == Direction::Other || outside;
    }
    out
}

/// Lays every run flat where it stands: its glyphs, in reading order, share the run's
/// box along x and sit on its bottom edge as baseline (a turned header ends, or starts, on
/// its row's baseline). The chars become upright, so grouping reads them like any other
/// text. Returns the runs; the caller sets the margin ones apart.
pub fn lay_flat(chars: &mut [Char]) -> Vec<Run> {
    let runs = runs(chars);
    for r in &runs {
        let n = r.chars.len().max(1) as f32;
        let w = r.bbox.width();
        let size = if r.size > 0.0 { r.size } else { 1.0 };
        for (k, &i) in r.chars.iter().enumerate() {
            let Some(c) = chars.get_mut(i) else { continue };
            let left = r.bbox.left + w * k as f32 / n;
            let right = r.bbox.left + w * (k + 1) as f32 / n;
            c.bbox = Rect::new(left, r.bbox.bottom - size, right, r.bbox.bottom);
            c.baseline = r.bbox.bottom;
            c.ink = None;
            c.direction = Direction::Upright;
            if c.ch.is_whitespace() {
                // A separator only: no width, so it cannot push glyphs apart.
                c.bbox.right = c.bbox.left;
            }
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{CharKind, CharSource, Style};

    fn ch(ch: char, bbox: Rect, direction: Direction) -> Char {
        Char {
            ch,
            bbox,
            ink: None,
            baseline: bbox.bottom,
            size: 10.0,
            font: "Helvetica".into(),
            style: Style::default(),
            generated: false,
            kind: CharKind::Text,
            source: CharSource::default(),
            direction,
        }
    }

    /// `text` reading up from (x, bottom): each glyph 6 pt along, 10 pt across.
    fn up(text: &str, x: f32, bottom: f32) -> Vec<Char> {
        text.chars()
            .enumerate()
            .map(|(k, c)| {
                let b = bottom - 6.0 * k as f32;
                ch(c, Rect::new(x - 8.0, b - 6.0, x + 2.0, b), Direction::Up)
            })
            .collect()
    }

    fn flat(text: &str, left: f32, baseline: f32) -> Vec<Char> {
        text.chars()
            .enumerate()
            .map(|(k, c)| {
                let l = left + 6.0 * k as f32;
                ch(
                    c,
                    Rect::new(l, baseline - 10.0, l + 6.0, baseline),
                    Direction::Upright,
                )
            })
            .collect()
    }

    #[test]
    fn a_side_stamp_is_one_margin_run() {
        let mut chars = flat("corpo do texto", 72.0, 100.0);
        chars.extend(up("arXiv 1 Dec", 30.0, 600.0));
        let runs = runs(&chars);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].chars.len(), 11, "the spaces belong to the run");
        assert!(runs[0].margin);
        assert_eq!(runs[0].direction, Direction::Up);
    }

    #[test]
    fn turned_headers_stay_in_the_text_and_lie_on_their_row() {
        let mut chars = flat("Metodo", 72.0, 230.0);
        chars.extend(up("Prec", 232.0, 230.0));
        chars.extend(up("Rev", 282.0, 230.0));
        chars.extend(flat("0,71", 222.0, 248.0));
        chars.extend(flat("0,65", 272.0, 248.0));
        let runs = lay_flat(&mut chars);
        assert_eq!(runs.len(), 2, "50 pt apart across: two labels");
        assert!(runs.iter().all(|r| !r.margin));
        let prec: Vec<&Char> = chars[6..10].iter().collect();
        assert!(prec.iter().all(|c| c.direction == Direction::Upright));
        assert!(prec.iter().all(|c| c.baseline == 230.0));
        // Reading order left to right, inside the label's own box.
        assert!(
            prec.windows(2)
                .all(|w| w[0].bbox.right <= w[1].bbox.left + 1e-3)
        );
        assert!(prec[0].bbox.left >= 224.0 - 1e-3 && prec[3].bbox.right <= 234.0 + 1e-3);
        let words: Vec<String> = crate::layout::group::words(&chars)
            .into_iter()
            .map(|w| w.text)
            .collect();
        assert!(words.contains(&"Prec".to_string()), "{words:?}");
    }

    #[test]
    fn odd_angles_are_margin_and_no_turned_text_means_no_runs() {
        let mut chars = flat("texto", 72.0, 100.0);
        assert!(runs(&chars).is_empty());
        chars.push(ch(
            'D',
            Rect::new(200.0, 300.0, 260.0, 360.0),
            Direction::Other,
        ));
        let r = runs(&chars);
        assert_eq!(r.len(), 1);
        assert!(r[0].margin);
    }

    #[test]
    fn a_page_of_turned_labels_only_is_not_margin() {
        let chars = up("rotulo", 100.0, 300.0);
        let r = runs(&chars);
        assert_eq!(r.len(), 1);
        assert!(!r[0].margin);
    }
}
