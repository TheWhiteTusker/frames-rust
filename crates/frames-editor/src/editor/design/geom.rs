//! The canvas arithmetic: boxes, turning, resizing, snapping, aligning. Everything is in the
//! frame's own pixels; nothing here knows about the page it is drawn on.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn centre(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn moved(&self, dx: f64, dy: f64) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn touches(&self, other: &Rect) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The upright box that holds this one once turned `degrees` about its middle.
    pub fn turned(&self, degrees: f64) -> Rect {
        let (s, c) = degrees.to_radians().sin_cos();
        let w = self.w * c.abs() + self.h * s.abs();
        let h = self.w * s.abs() + self.h * c.abs();
        let (cx, cy) = self.centre();
        Rect::new(cx - w / 2.0, cy - h / 2.0, w, h)
    }
}

/// The box around all of them.
pub fn around(rects: &[Rect]) -> Option<Rect> {
    let first = *rects.first()?;
    Some(rects.iter().skip(1).fold(first, |a, b| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Rect::new(
            x,
            y,
            a.right().max(b.right()) - x,
            a.bottom().max(b.bottom()) - y,
        )
    }))
}

fn rotate((x, y): (f64, f64), degrees: f64) -> (f64, f64) {
    let (s, c) = degrees.to_radians().sin_cos();
    (x * c - y * s, x * s + y * c)
}

/// The smallest side an element can be dragged to.
pub const MIN: f64 = 12.0;

/// A box resized by one of its handles. `handle` is where it is, each part -1, 0 or 1 (left or
/// top, middle, right or bottom); `by` is how far the pointer went on the page. The opposite
/// corner or side stays where it is, also when the box is turned. A corner can keep the shape.
pub fn resize(
    rect: Rect,
    degrees: f64,
    handle: (i8, i8),
    by: (f64, f64),
    keep_shape: bool,
) -> Rect {
    let (hx, hy) = (f64::from(handle.0), f64::from(handle.1));
    // The pointer's travel along the box's own sides.
    let (dx, dy) = rotate(by, -degrees);
    let mut w = (rect.w + dx * hx).max(MIN);
    let mut h = (rect.h + dy * hy).max(MIN);
    if keep_shape && handle.0 != 0 && handle.1 != 0 {
        // Follow whichever side was pulled further, in proportion.
        let (sx, sy) = (w / rect.w, h / rect.h);
        let s = if (sx - 1.0).abs() > (sy - 1.0).abs() {
            sx
        } else {
            sy
        };
        let s = s.max(MIN / rect.w).max(MIN / rect.h);
        (w, h) = (rect.w * s, rect.h * s);
    }
    // The point that stays: opposite the handle, from the middle.
    let before = rotate((-hx * rect.w / 2.0, -hy * rect.h / 2.0), degrees);
    let after = rotate((-hx * w / 2.0, -hy * h / 2.0), degrees);
    let (cx, cy) = rect.centre();
    let (nx, ny) = (cx + before.0 - after.0, cy + before.1 - after.1);
    Rect::new(nx - w / 2.0, ny - h / 2.0, w, h)
}

/// The angle (degrees clockwise from straight up) of `to` seen from `from`.
pub fn angle(from: (f64, f64), to: (f64, f64)) -> f64 {
    (to.0 - from.0)
        .atan2(from.1 - to.1)
        .to_degrees()
        .rem_euclid(360.0)
}

/// An angle held to steps of 15 degrees (`stepped`), or else kept whole, catching on the quarters.
pub fn settle_angle(degrees: f64, stepped: bool) -> f64 {
    let d = degrees.rem_euclid(360.0);
    let to = |step: f64| (d / step).round() * step;
    let settled = if stepped {
        to(15.0)
    } else if (d - to(90.0)).abs() < 3.0 {
        to(90.0)
    } else {
        d.round()
    };
    settled.rem_euclid(360.0)
}

/// A line shown while something is snapped to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Guide {
    /// An upright line at `x = at`; otherwise a level one at `y = at`.
    pub upright: bool,
    pub at: f64,
}

/// The lines things can snap to: the page's edges and middle, and every other box's.
pub struct Lines {
    xs: Vec<f64>,
    ys: Vec<f64>,
}

impl Lines {
    pub fn new(page: (f64, f64), others: &[Rect]) -> Self {
        let mut xs = vec![0.0, page.0 / 2.0, page.0];
        let mut ys = vec![0.0, page.1 / 2.0, page.1];
        for r in others {
            xs.extend([r.x, r.centre().0, r.right()]);
            ys.extend([r.y, r.centre().1, r.bottom()]);
        }
        Self { xs, ys }
    }
}

/// The smallest shift that puts one of `points` on one of `lines`, if any is within `near`.
fn pull(points: &[f64], lines: &[f64], near: f64) -> Option<(f64, f64)> {
    points
        .iter()
        .flat_map(|p| lines.iter().map(move |l| (l - p, *l)))
        .filter(|(shift, _)| shift.abs() <= near)
        .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
}

/// Where a box being moved snaps to: the extra shift, and the lines to show.
pub fn snap_move(moving: Rect, lines: &Lines, near: f64) -> ((f64, f64), Vec<Guide>) {
    let x = pull(
        &[moving.x, moving.centre().0, moving.right()],
        &lines.xs,
        near,
    );
    let y = pull(
        &[moving.y, moving.centre().1, moving.bottom()],
        &lines.ys,
        near,
    );
    let guides = x
        .iter()
        .map(|(_, at)| Guide {
            upright: true,
            at: *at,
        })
        .chain(y.iter().map(|(_, at)| Guide {
            upright: false,
            at: *at,
        }))
        .collect();
    ((x.map_or(0.0, |s| s.0), y.map_or(0.0, |s| s.0)), guides)
}

/// Snaps the sides a resize is moving (an upright box only): the corrected travel and the lines.
pub fn snap_resize(
    rect: Rect,
    handle: (i8, i8),
    by: (f64, f64),
    lines: &Lines,
    near: f64,
) -> ((f64, f64), Vec<Guide>) {
    let mut out = by;
    let mut guides = Vec::new();
    if handle.0 != 0 {
        let side = if handle.0 < 0 { rect.x } else { rect.right() };
        if let Some((shift, at)) = pull(&[side + by.0], &lines.xs, near) {
            out.0 += shift;
            guides.push(Guide { upright: true, at });
        }
    }
    if handle.1 != 0 {
        let side = if handle.1 < 0 { rect.y } else { rect.bottom() };
        if let Some((shift, at)) = pull(&[side + by.1], &lines.ys, near) {
            out.1 += shift;
            guides.push(Guide { upright: false, at });
        }
    }
    (out, guides)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
}

/// How far each box has to move to line up on that edge of all of them together.
pub fn align(rects: &[Rect], edge: Edge) -> Vec<(f64, f64)> {
    let Some(all) = around(rects) else {
        return Vec::new();
    };
    rects
        .iter()
        .map(|r| match edge {
            Edge::Left => (all.x - r.x, 0.0),
            Edge::Centre => (all.centre().0 - r.centre().0, 0.0),
            Edge::Right => (all.right() - r.right(), 0.0),
            Edge::Top => (0.0, all.y - r.y),
            Edge::Middle => (0.0, all.centre().1 - r.centre().1),
            Edge::Bottom => (0.0, all.bottom() - r.bottom()),
        })
        .collect()
}

/// How far each box has to move so the gaps between them are equal. The outer two stay.
pub fn distribute(rects: &[Rect], across: bool) -> Vec<(f64, f64)> {
    let mut out = vec![(0.0, 0.0); rects.len()];
    if rects.len() < 3 {
        return out;
    }
    let start = |r: &Rect| if across { r.x } else { r.y };
    let size = |r: &Rect| if across { r.w } else { r.h };
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by(|a, b| start(&rects[*a]).total_cmp(&start(&rects[*b])));
    let first = &rects[order[0]];
    let last = &rects[order[order.len() - 1]];
    let span = start(last) + size(last) - start(first);
    let filled: f64 = rects.iter().map(size).sum();
    let gap = (span - filled) / (rects.len() - 1) as f64;
    let mut at = start(first);
    for i in order {
        let shift = at - start(&rects[i]);
        out[i] = if across { (shift, 0.0) } else { (0.0, shift) };
        at += size(&rects[i]) + gap;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn a_corner_keeps_the_shape_and_a_side_stretches() {
        let r = Rect::new(100.0, 100.0, 200.0, 100.0);
        let corner = resize(r, 0.0, (1, 1), (100.0, 10.0), true);
        assert_eq!(corner, Rect::new(100.0, 100.0, 300.0, 150.0));
        let side = resize(r, 0.0, (1, 0), (100.0, 40.0), true);
        assert_eq!(side, Rect::new(100.0, 100.0, 300.0, 100.0));
        // From the top left, the bottom right stays put.
        let top = resize(r, 0.0, (-1, -1), (-200.0, -100.0), true);
        assert_eq!((top.right(), top.bottom()), (300.0, 200.0));
        assert_eq!(resize(r, 0.0, (1, 0), (-900.0, 0.0), false).w, MIN);
    }

    #[test]
    fn a_turned_box_keeps_its_opposite_side_where_it_is() {
        let r = Rect::new(0.0, 0.0, 200.0, 100.0);
        // Turned a quarter, its "right" side points down: pulling down widens it.
        let wider = resize(r, 90.0, (1, 0), (0.0, 50.0), false);
        assert!(close(wider.w, 250.0) && close(wider.h, 100.0));
        // The top of the page-space box (the old left side) has not moved.
        assert!(close(wider.turned(90.0).y, r.turned(90.0).y));
        assert!(close(r.turned(90.0).w, 100.0) && close(r.turned(90.0).h, 200.0));
    }

    #[test]
    fn turning_steps_by_fifteen_with_shift() {
        assert!(close(angle((0.0, 0.0), (10.0, 0.0)), 90.0));
        assert!(close(angle((0.0, 0.0), (0.0, -10.0)), 0.0));
        assert_eq!(settle_angle(38.0, true), 45.0);
        assert_eq!(settle_angle(37.0, true), 30.0);
        assert_eq!(settle_angle(91.4, false), 90.0);
        assert_eq!(settle_angle(-10.2, false), 350.0);
        assert_eq!(settle_angle(359.0, true), 0.0);
    }

    #[test]
    fn boxes_snap_to_the_page_and_each_other() {
        let other = Rect::new(100.0, 100.0, 100.0, 100.0);
        let lines = Lines::new((1000.0, 600.0), &[other]);
        // Near the other box's left edge and the page's middle height.
        let (shift, guides) = snap_move(Rect::new(104.0, 277.0, 50.0, 40.0), &lines, 8.0);
        assert_eq!(shift, (-4.0, 3.0));
        assert_eq!(
            guides,
            vec![
                Guide {
                    upright: true,
                    at: 100.0
                },
                Guide {
                    upright: false,
                    at: 300.0
                }
            ]
        );
        assert!(snap_move(Rect::new(333.0, 421.0, 20.0, 20.0), &lines, 8.0)
            .1
            .is_empty());
        let (by, guides) = snap_resize(other, (1, 0), (297.0, 5.0), &lines, 8.0);
        assert_eq!(by, (300.0, 5.0));
        assert_eq!(guides.len(), 1);
    }

    #[test]
    fn several_line_up_and_spread_out() {
        let rects = [
            Rect::new(0.0, 0.0, 10.0, 10.0),
            Rect::new(80.0, 40.0, 20.0, 30.0),
            Rect::new(20.0, 10.0, 10.0, 10.0),
        ];
        assert_eq!(align(&rects, Edge::Left)[1], (-80.0, 0.0));
        assert_eq!(align(&rects, Edge::Bottom)[0], (0.0, 60.0));
        // 100 across, 40 of it filled: two gaps of 30.
        let spread = distribute(&rects, true);
        assert_eq!(spread[0], (0.0, 0.0));
        assert_eq!(spread[1], (0.0, 0.0));
        assert_eq!(spread[2], (20.0, 0.0));
    }
}
