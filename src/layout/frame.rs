//! The page as the reader sees it (achado 037): PDFium reports every position in PDF user
//! space (origin at the bottom-left of the MediaBox's coordinate system, before `/Rotate`).
//! Layout works in the **display frame**: origin at the top-left of the visible page box
//! (CropBox ∩ MediaBox), after the page's `/Rotate`, y growing downwards. A page displayed
//! as landscape is laid out as landscape, and a CropBox or MediaBox away from (0, 0) starts
//! at 0.
//!
//! Pure: built from numbers read by [`super::extract::page_frame`], unit-tested here.

use super::Rect;

/// The visible page box in user space and the page rotation (clockwise, as `/Rotate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// User-space page box: CropBox clipped to the MediaBox (PDFium's page bounding box).
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
    pub top: f32,
    /// 0, 90, 180 or 270 (any other value is normalised by [`Frame::new`]).
    pub rotation: u16,
}

impl Frame {
    /// `rotation` in degrees clockwise; values that are not a multiple of 90 count as 0
    /// (ISO 32000-1, 7.7.3.3: `/Rotate` shall be a multiple of 90). Non-finite boxes
    /// become an empty box at the origin, so mapping never produces NaN from the frame.
    pub fn new(left: f32, bottom: f32, right: f32, top: f32, rotation: i32) -> Self {
        let ok = [left, bottom, right, top].iter().all(|v| v.is_finite());
        let (l, b, r, t) = if ok {
            (
                left.min(right),
                bottom.min(top),
                left.max(right),
                bottom.max(top),
            )
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        let rot = rotation.rem_euclid(360);
        let rotation = if rot % 90 == 0 { rot as u16 } else { 0 };
        Frame {
            left: l,
            bottom: b,
            right: r,
            top: t,
            rotation,
        }
    }

    /// An unrotated page of `width` × `height` with its box at the origin (the frame every
    /// page had before achado 037; synthetic tests use it).
    pub fn upright(width: f32, height: f32) -> Self {
        Frame::new(0.0, 0.0, width, height, 0)
    }

    fn quarter(&self) -> bool {
        self.rotation == 90 || self.rotation == 270
    }

    /// Display width (the box's height when the page is turned a quarter).
    pub fn width(&self) -> f32 {
        if self.quarter() {
            self.top - self.bottom
        } else {
            self.right - self.left
        }
    }

    /// Display height.
    pub fn height(&self) -> f32 {
        if self.quarter() {
            self.right - self.left
        } else {
            self.top - self.bottom
        }
    }

    /// User-space point → display point (top-origin). `/Rotate` turns the page clockwise
    /// for display, so with 90 the box's top-left corner ends up at the top-right.
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        match self.rotation {
            90 => (y - self.bottom, x - self.left),
            180 => (self.right - x, y - self.bottom),
            270 => (self.top - y, self.right - x),
            _ => (x - self.left, self.top - y),
        }
    }

    /// User-space vector → display vector (y down): the linear part of [`Frame::point`].
    pub fn vector(&self, dx: f32, dy: f32) -> (f32, f32) {
        match self.rotation {
            90 => (dy, dx),
            180 => (-dx, dy),
            270 => (-dy, -dx),
            _ => (dx, -dy),
        }
    }

    /// User-space box (left, bottom, right, top) → display rectangle.
    pub fn rect(&self, left: f32, bottom: f32, right: f32, top: f32) -> Rect {
        let (x0, y0) = self.point(left, bottom);
        let (x1, y1) = self.point(right, top);
        Rect::new(x0, y0, x1, y1)
    }

    /// The same page read turned a further `extra` degrees clockwise.
    pub fn turned(&self, extra: u16) -> Frame {
        Frame {
            rotation: (self.rotation + extra) % 360,
            ..*self
        }
    }

    /// Whether a display point lies on the visible page (with `slack` points around it).
    pub fn contains(&self, x: f32, y: f32, slack: f32) -> bool {
        (-slack..=self.width() + slack).contains(&x)
            && (-slack..=self.height() + slack).contains(&y)
    }
}

/// Scale of a text matrix `[a b c d]` across the baseline: the parallelogram's area over
/// its baseline length. The glyph size is the font size times this. It equals `d` for
/// upright text, shear (synthetic italics) included; PDFium's own scaled size uses `d`
/// alone, which is 0 for quarter-turned text and negative upside down (achado 037).
pub fn across_scale(a: f32, b: f32, c: f32, d: f32) -> f32 {
    let base = a.hypot(b);
    if base > f32::EPSILON && base.is_finite() {
        (a * d - b * c).abs() / base
    } else {
        0.0
    }
}

/// Direction a glyph reads in, on the displayed page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    /// Left to right, upright: what every later stage expects.
    #[default]
    Upright,
    /// Turned 90° counter-clockwise: reads bottom to top (the arXiv side stamp,
    /// `\rotatebox{90}` table headers, y-axis labels).
    Up,
    /// Upside down.
    UpsideDown,
    /// Turned 90° clockwise: reads top to bottom.
    Down,
    /// Any other angle (diagonal watermarks), or a degenerate matrix.
    Other,
}

/// Largest angle, in degrees, between a glyph's baseline and one of the four directions
/// for it still to count as that direction. Text set on a slant (italic is a shear, not a
/// rotation: its baseline stays horizontal) never comes near; 10° keeps slightly skewed
/// scans and hand-rotated stamps in their quarter.
pub const DIRECTION_TOL_DEG: f32 = 10.0;

/// Direction of a glyph whose text matrix maps the x axis to `(a, b)` in user space,
/// on a page displayed through `frame`.
pub fn direction(frame: &Frame, a: f32, b: f32) -> Direction {
    if !(a.is_finite() && b.is_finite()) || a.hypot(b) <= f32::EPSILON {
        return Direction::Other;
    }
    let (dx, dy) = frame.vector(a, b);
    // Display y grows downwards: an angle of -90° is "up".
    let deg = dy.atan2(dx).to_degrees();
    let near = |t: f32| {
        let d = (deg - t).rem_euclid(360.0);
        d.min(360.0 - d) <= DIRECTION_TOL_DEG
    };
    if near(0.0) {
        Direction::Upright
    } else if near(-90.0) {
        Direction::Up
    } else if near(180.0) {
        Direction::UpsideDown
    } else if near(90.0) {
        Direction::Down
    } else {
        Direction::Other
    }
}

/// Every [`Direction`], in a fixed order (index of the counts given to [`page_turn`]).
pub const DIRECTIONS: [Direction; 5] = [
    Direction::Upright,
    Direction::Up,
    Direction::UpsideDown,
    Direction::Down,
    Direction::Other,
];

/// Share of a page's visible chars that must read in one turned direction for the whole
/// page to be read in that direction. Measured (achado 037): pages drawn sideways have
/// 100 % of their text turned; the most turned text on an upright page is a table with
/// turned headers (handmade p. 8: 29 of 140 chars, 21 %) and the arXiv stamp (38 of
/// ~2 500, under 2 %). A majority keeps a page with turned figure labels upright.
pub const TURN_SHARE: f32 = 0.5;

/// Extra clockwise turn that makes the page's dominant direction upright: 0 unless one
/// turned direction holds more than [`TURN_SHARE`] of `counts` (indexed as
/// [`DIRECTIONS`]). Text reading up needs the page turned 90° clockwise.
pub fn page_turn(counts: &[usize; 5]) -> u16 {
    let total: usize = counts.iter().sum();
    if total == 0 {
        return 0;
    }
    let share = |n: usize| n as f32 / total as f32;
    [(1, 90), (2, 180), (3, 270)]
        .into_iter()
        .find(|&(k, _)| share(counts[k]) > TURN_SHARE)
        .map_or(0, |(_, turn)| turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The box of `make-handmade.py` page 9: MediaBox [30 40 625 882], CropBox
    /// [50 60 605 862], /Rotate 270.
    fn p9() -> Frame {
        Frame::new(50.0, 60.0, 605.0, 862.0, 270)
    }

    #[test]
    fn display_size_swaps_on_quarter_turns() {
        let a4 = Frame::new(0.0, 0.0, 595.0, 842.0, 90);
        assert_eq!((a4.width(), a4.height()), (842.0, 595.0));
        let f = Frame::new(0.0, 0.0, 595.0, 842.0, 180);
        assert_eq!((f.width(), f.height()), (595.0, 842.0));
        assert_eq!((p9().width(), p9().height()), (802.0, 555.0));
    }

    #[test]
    fn corners_follow_a_clockwise_turn() {
        // The box's top-left corner (left, top) in user space:
        let cases = [
            (0, (0.0, 0.0)),
            (90, (842.0, 0.0)),    // goes to the top-right
            (180, (595.0, 842.0)), // bottom-right
            (270, (0.0, 595.0)),   // bottom-left
        ];
        for (rot, want) in cases {
            let f = Frame::new(0.0, 0.0, 595.0, 842.0, rot);
            assert_eq!(f.point(0.0, 842.0), want, "rotate {rot}");
        }
    }

    #[test]
    fn an_offset_box_starts_at_zero() {
        let f = Frame::new(100.0, 50.0, 695.0, 892.0, 0);
        assert_eq!(f.point(100.0, 892.0), (0.0, 0.0));
        assert_eq!(
            f.rect(172.0, 700.0, 200.0, 711.0),
            Rect::new(72.0, 181.0, 100.0, 192.0)
        );
        // CropBox and rotation together: the display origin is the box corner that the
        // turn brings to the top-left, (right, top) for 270.
        assert_eq!(p9().point(605.0, 862.0), (0.0, 0.0));
        assert!(p9().contains(10.0, 10.0, 0.0));
        assert!(!p9().contains(10.0, -30.0, 1.0));
    }

    #[test]
    fn odd_rotations_and_bad_boxes_do_not_poison_the_frame() {
        let f = Frame::new(0.0, 0.0, 100.0, 200.0, 45);
        assert_eq!(f.rotation, 0);
        assert_eq!(Frame::new(0.0, 0.0, 100.0, 200.0, -90).rotation, 270);
        let bad = Frame::new(f32::NAN, 0.0, 100.0, 200.0, 0);
        assert_eq!((bad.width(), bad.height()), (0.0, 0.0));
    }

    #[test]
    fn a_page_is_turned_only_when_most_text_reads_turned() {
        assert_eq!(page_turn(&[0; 5]), 0);
        // arXiv stamp beside a page of text; turned table headers.
        assert_eq!(page_turn(&[2500, 38, 0, 0, 0]), 0);
        assert_eq!(page_turn(&[111, 29, 0, 0, 0]), 0);
        // A viewer-rotated page (handmade p. 5) and the other quarters.
        assert_eq!(page_turn(&[0, 0, 0, 240, 0]), 270);
        assert_eq!(page_turn(&[10, 300, 0, 0, 0]), 90);
        assert_eq!(page_turn(&[0, 0, 50, 0, 0]), 180);
        // Diagonal watermark over little text: no turn can make it upright.
        assert_eq!(page_turn(&[10, 0, 0, 0, 90]), 0);
        // Turning composes with /Rotate.
        let f = Frame::new(0.0, 0.0, 595.0, 842.0, 90).turned(270);
        assert_eq!(f.rotation, 0);
        assert_eq!(direction(&f, 1.0, 0.0), Direction::Upright);
    }

    #[test]
    fn glyph_size_does_not_depend_on_the_turn() {
        assert_eq!(across_scale(1.0, 0.0, 0.0, 1.0), 1.0);
        assert_eq!(across_scale(0.0, 1.0, -1.0, 0.0), 1.0);
        assert_eq!(across_scale(-1.0, 0.0, 0.0, -1.0), 1.0);
        assert_eq!(
            across_scale(2.0, 0.0, 0.4, 2.0),
            2.0,
            "shear keeps the size"
        );
        assert_eq!(across_scale(0.0, 0.0, 0.0, 1.0), 0.0);
        assert_eq!(across_scale(f32::NAN, 0.0, 0.0, 1.0), 0.0);
    }

    #[test]
    fn glyph_directions_on_the_displayed_page() {
        let up = Frame::upright(595.0, 842.0);
        assert_eq!(direction(&up, 1.0, 0.0), Direction::Upright);
        // Tm 0 1 -1 0: the arXiv stamp, reading bottom to top.
        assert_eq!(direction(&up, 0.0, 1.0), Direction::Up);
        assert_eq!(direction(&up, 0.0, -1.0), Direction::Down);
        assert_eq!(direction(&up, -1.0, 0.0), Direction::UpsideDown);
        assert_eq!(direction(&up, 1.0, 1.0), Direction::Other);
        assert_eq!(direction(&up, 0.0, 0.0), Direction::Other);
        // Content drawn turned so the page reads upright once /Rotate is applied.
        for (rot, a, b) in [(90, 0.0, 1.0), (180, -1.0, 0.0), (270, 0.0, -1.0)] {
            let f = Frame::new(0.0, 0.0, 595.0, 842.0, rot);
            assert_eq!(direction(&f, a, b), Direction::Upright, "rotate {rot}");
        }
        // Ordinary content on a page turned by a viewer reads sideways.
        let f = Frame::new(0.0, 0.0, 595.0, 842.0, 90);
        assert_eq!(direction(&f, 1.0, 0.0), Direction::Down);
    }
}
