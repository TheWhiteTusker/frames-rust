//! Timeline layouts. Each style is a pure function from the frame size and item count to a
//! `LayoutPlan`: where every marker and text block goes, which side the text sits on, and the SVG
//! path data for lines, roads, stems and links. All numbers are in the frame's design pixels.
//!
//! Every item sits on ONE track. A frame shows as many items as before; with more, the track just
//! gets longer and is dragged along (see `pan`). Nothing is paged.
//!
//! Styles are written along an abstract (along, across) axis pair. On a landscape frame that is
//! (x, y). On a portrait frame every style turns vertical (y, x), and the line styles also do on a
//! square one. Nothing is ever squashed to fit.
//!
//! To add a style: one function here, one arm in `build`, and one `TimelineLayout` variant.

use frames_core::TimelineLayout;
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f64 {
        self.y + self.h / 2.0
    }
    pub fn intersects(&self, o: &Rect) -> bool {
        const EPS: f64 = 0.5;
        self.x < o.x + o.w - EPS
            && o.x < self.x + self.w - EPS
            && self.y < o.y + o.h - EPS
            && o.y < self.y + self.h - EPS
    }
    pub fn inside(&self, w: f64, h: f64) -> bool {
        self.x >= -0.5 && self.y >= -0.5 && self.x + self.w <= w + 0.5 && self.y + self.h <= h + 0.5
    }
}

/// The outline a marker is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Circle,
    Hex,
    /// A map pin, tip at the bottom centre of its box.
    Pin,
    /// The year tab at the top of a card.
    Tab,
}

/// Which side of its marker an item's text sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    /// A plain connecting line.
    Line,
    Dotted,
    /// A thick road surface (stroked, or filled when it is a closed shape).
    Road,
    RoadCentre,
    /// A short line from a marker to the line or dot it hangs from.
    Stem,
    /// A chain link between two beads.
    Link,
    /// A small filled dot on the line.
    Dot,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PathSpec {
    pub d: String,
    pub kind: PathKind,
    /// The item this path belongs to, when it should enter with that item.
    pub item: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub shape: Shape,
    pub marker: Rect,
    pub text: Rect,
    pub side: Side,
    /// A coloured backing card behind the marker and text (tab cards).
    pub card: Option<Rect>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutPlan {
    /// The size of the whole track: the frame, made longer along the line when it needs to be.
    pub width: f64,
    pub height: f64,
    /// Its length along the line (`width`, or `height` when vertical).
    pub track_length: f64,
    /// The height of the frame itself (`height` is longer on a scrolling portrait track).
    pub screen_height: f64,
    /// Design pixels per "1080 short-side unit"; fonts and strokes scale with it.
    pub unit: f64,
    pub vertical: bool,
    pub slots: Vec<Slot>,
    pub paths: Vec<PathSpec>,
    /// Where the "+" for inserting after item `i` sits.
    pub adds: Vec<(f64, f64)>,
}

// ---------------------------------------------------------------------------------------------
// Geometry helpers

#[derive(Clone, Copy)]
struct Area {
    x0: f64,
    y0: f64,
    /// Extent along the timeline and across it.
    len: f64,
    thick: f64,
    vertical: bool,
    /// How much of `len` is in view at once.
    view: f64,
}

struct Pen<'a> {
    area: &'a Area,
    d: String,
}

impl Area {
    fn pt(&self, a: f64, c: f64) -> (f64, f64) {
        if self.vertical {
            (self.x0 + c, self.y0 + a)
        } else {
            (self.x0 + a, self.y0 + c)
        }
    }
    /// A box spanning `la` along and `lc` across, starting at (a, c).
    fn rect(&self, a: f64, c: f64, la: f64, lc: f64) -> Rect {
        let (x, y) = self.pt(a, c);
        if self.vertical {
            Rect { x, y, w: lc, h: la }
        } else {
            Rect { x, y, w: la, h: lc }
        }
    }
    fn centred(&self, a: f64, c: f64, sa: f64, sc: f64) -> Rect {
        self.rect(a - sa / 2.0, c - sc / 2.0, sa, sc)
    }
    /// The side of the line for "before" (`neg`: above or left) or "after".
    fn side(&self, neg: bool) -> Side {
        match (self.vertical, neg) {
            (false, true) => Side::Above,
            (false, false) => Side::Below,
            (true, true) => Side::Left,
            (true, false) => Side::Right,
        }
    }
    fn pen(&self) -> Pen<'_> {
        Pen {
            area: self,
            d: String::new(),
        }
    }
    fn dot(&self, a: f64, c: f64, r: f64) -> String {
        let (x, y) = self.pt(a, c);
        format!(
            "M{:.1} {:.1}a{r:.1} {r:.1} 0 1 0 {:.1} 0a{r:.1} {r:.1} 0 1 0 {:.1} 0z",
            x - r,
            y,
            2.0 * r,
            -2.0 * r
        )
    }
}

impl Pen<'_> {
    fn p(&self, a: f64, c: f64) -> String {
        let (x, y) = self.area.pt(a, c);
        format!("{x:.1} {y:.1}")
    }
    fn m(mut self, a: f64, c: f64) -> Self {
        let _ = write!(self.d, "M{}", self.p(a, c));
        self
    }
    fn l(mut self, a: f64, c: f64) -> Self {
        let _ = write!(self.d, "L{}", self.p(a, c));
        self
    }
    fn cubic(mut self, c1: (f64, f64), c2: (f64, f64), to: (f64, f64)) -> Self {
        let _ = write!(
            self.d,
            "C{} {} {}",
            self.p(c1.0, c1.1),
            self.p(c2.0, c2.1),
            self.p(to.0, to.1)
        );
        self
    }
    fn close(mut self) -> Self {
        self.d.push('Z');
        self
    }
    fn done(self, kind: PathKind, item: Option<usize>) -> PathSpec {
        PathSpec {
            d: self.d,
            kind,
            item,
        }
    }
}

/// One slot's width along the line, and the centre of each of `n` items. Fewer than three items
/// are centred with the spacing of three.
fn spots(len: f64, n: usize) -> (f64, Vec<f64>) {
    let slot = len / n.max(3) as f64;
    let start = (len - slot * n as f64) / 2.0;
    (
        slot,
        (0..n).map(|i| start + slot * (i as f64 + 0.5)).collect(),
    )
}

/// Left edge for a box of width `w` centred on `a`, kept inside `0..len`.
fn clamp_box(a: f64, w: f64, len: f64) -> f64 {
    (a - w / 2.0).clamp(0.0, (len - w).max(0.0))
}

#[derive(Default)]
struct Part {
    slots: Vec<Slot>,
    paths: Vec<PathSpec>,
}

fn marker_text_slot(shape: Shape, marker: Rect, text: Rect, side: Side) -> Slot {
    Slot {
        shape,
        marker,
        text,
        side,
        card: None,
    }
}

// ---------------------------------------------------------------------------------------------
// The styles

/// Chain: linked circles in a row, text alternating above and below.
fn chain(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let mid = area.thick / 2.0;
    let d = (slot * 0.6).min(150.0 * u);
    let tw = (slot * 1.5).min(420.0 * u);
    let lc = mid - d / 2.0 - 16.0 * u;
    let mut part = Part::default();
    for (i, &a) in at.iter().enumerate() {
        if i > 0 {
            let (p, h) = (at[i - 1] + d / 2.0 - 14.0 * u, 9.0 * u);
            let q = a - d / 2.0 + 14.0 * u;
            part.paths.push(
                area.pen()
                    .m(p, mid - h)
                    .l(q, mid - h)
                    .l(q, mid + h)
                    .l(p, mid + h)
                    .close()
                    .done(PathKind::Link, Some(i)),
            );
        }
        let neg = i.is_multiple_of(2);
        let c = if neg { 0.0 } else { mid + d / 2.0 + 16.0 * u };
        part.slots.push(marker_text_slot(
            Shape::Circle,
            area.centred(a, mid, d, d),
            area.rect(clamp_box(a, tw, area.len), c, tw, lc),
            area.side(neg),
        ));
    }
    part
}

/// How many tab cards a landscape frame shows: four and a half on 16:9, so the cut-off card
/// says there is more.
fn tab_cards_visible(len: f64, u: f64) -> f64 {
    (len / (400.0 * u)).floor().max(2.0) + 0.5
}

/// Tab cards: coloured cards, all the same height, each with a picture on top and a year tab,
/// pointing to a dot on a dotted line.
fn tab_cards(area: &Area, n: usize, u: f64) -> Part {
    if area.vertical {
        return tab_cards_down(area, n, u);
    }
    // `area.len` is the room for every card at this spacing, or the view when they all fit.
    let view = area.view;
    let slot = view / tab_cards_visible(view, u);
    let start = (area.len - slot * n as f64) / 2.0;
    let base = 24.0 * u;
    let top = base + 50.0 * u;
    let cw = slot * 0.9;
    let pad = 14.0 * u;
    let (tab_h, text_h) = (40.0 * u, 170.0 * u);
    // Everything in the card but the picture.
    let fixed = pad + 12.0 * u + tab_h + 10.0 * u + text_h + pad;
    let pic_h = ((cw - 2.0 * pad) * 0.625).min(area.thick - top - 8.0 * u - fixed);
    let ch = fixed + pic_h;
    let mut part = Part::default();
    part.paths.push(
        area.pen()
            .m(0.0, base)
            .l(area.len, base)
            .done(PathKind::Dotted, None),
    );
    for i in 0..n {
        let a = start + slot * (i as f64 + 0.5);
        part.paths.push(PathSpec {
            d: area.dot(a, base, 7.0 * u),
            kind: PathKind::Dot,
            item: Some(i),
        });
        part.paths.push(
            area.pen()
                .m(a, base)
                .l(a, top)
                .done(PathKind::Stem, Some(i)),
        );
        let card = area.rect(a - cw / 2.0, top, cw, ch);
        let tab_top = top + pad + pic_h + 12.0 * u;
        let tab_w = (cw * 0.62).min(150.0 * u);
        part.slots.push(Slot {
            shape: Shape::Tab,
            marker: area.centred(a, tab_top + tab_h / 2.0, tab_w, tab_h),
            text: area.rect(
                a - cw / 2.0 + pad,
                tab_top + tab_h + 10.0 * u,
                cw - 2.0 * pad,
                text_h,
            ),
            side: area.side(false),
            card: Some(card),
        });
    }
    part
}

/// Tab cards down a portrait frame: the dotted line on the left, upright cards beside it.
fn tab_cards_down(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let base = 24.0 * u;
    let left = base + 50.0 * u;
    let cw = (area.thick - left - 8.0 * u).min(640.0 * u);
    let ch = (slot * 0.92).min(340.0 * u);
    let tab_h = 52.0 * u;
    let mut part = Part::default();
    part.paths.push(
        area.pen()
            .m(0.0, base)
            .l(area.len, base)
            .done(PathKind::Dotted, None),
    );
    for (i, &a) in at.iter().enumerate() {
        // The dot is level with the year tab, so it still belongs to a card that has shrunk.
        let level = a - ch / 2.0 + 8.0 * u + (tab_h - 8.0 * u) / 2.0;
        part.paths.push(PathSpec {
            d: area.dot(level, base, 7.0 * u),
            kind: PathKind::Dot,
            item: Some(i),
        });
        part.paths.push(
            area.pen()
                .m(level, base)
                .l(level, left)
                .done(PathKind::Stem, Some(i)),
        );
        let card = Rect {
            x: area.x0 + left,
            y: area.y0 + a - ch / 2.0,
            w: cw,
            h: ch,
        };
        part.slots.push(Slot {
            shape: Shape::Tab,
            marker: Rect {
                x: card.cx() - 75.0 * u,
                y: card.y + 8.0 * u,
                w: 150.0 * u,
                h: tab_h - 8.0 * u,
            },
            text: Rect {
                x: card.x + 14.0 * u,
                y: card.y + tab_h + 18.0 * u,
                w: cw - 28.0 * u,
                h: ch - tab_h - 32.0 * u,
            },
            side: Side::Right,
            card: Some(card),
        });
    }
    part
}

/// A sine-like line through alternating crests and troughs, one item per extreme. Shared by Road
/// (a thick road with badges on it) and Wave (a thin line with circles on stems).
struct Sine {
    amp: f64,
    /// Distance from the line to the marker centre.
    reach: f64,
    marker: f64,
    /// Space between the marker edge and its text.
    gap: f64,
    road: bool,
}

fn sine(area: &Area, n: usize, u: f64, s: &Sine) -> Part {
    let (slot, at) = spots(area.len, n);
    let mid = area.thick / 2.0;
    let tw = (slot * 1.5).min(420.0 * u);
    let extreme = |i: usize| mid + if i.is_multiple_of(2) { -s.amp } else { s.amp };
    let mut pen = area.pen().m(at[0] - slot / 2.0, mid);
    pen = pen.cubic(
        (at[0] - slot / 2.0 + slot * 0.3, mid),
        (at[0] - slot * 0.3, extreme(0)),
        (at[0], extreme(0)),
    );
    for i in 1..n {
        pen = pen.cubic(
            (at[i - 1] + slot / 2.0, extreme(i - 1)),
            (at[i] - slot / 2.0, extreme(i)),
            (at[i], extreme(i)),
        );
    }
    let last = at[n - 1];
    let end_c = extreme(n - 1);
    pen = pen.cubic(
        (last + slot * 0.3, end_c),
        (last + slot / 2.0 - slot * 0.3, mid),
        (last + slot / 2.0, mid),
    );
    let d = pen.d;
    let mut part = Part::default();
    if s.road {
        part.paths.push(PathSpec {
            d: d.clone(),
            kind: PathKind::Road,
            item: None,
        });
        part.paths.push(PathSpec {
            d,
            kind: PathKind::RoadCentre,
            item: None,
        });
    } else {
        part.paths.push(PathSpec {
            d,
            kind: PathKind::Line,
            item: None,
        });
    }
    for (i, &a) in at.iter().enumerate() {
        let neg = i.is_multiple_of(2);
        let sign = if neg { -1.0 } else { 1.0 };
        let ext = extreme(i);
        let centre = ext + sign * s.reach;
        if !s.road {
            part.paths.push(
                area.pen()
                    .m(a, ext)
                    .l(a, centre - sign * s.marker / 2.0)
                    .done(PathKind::Stem, Some(i)),
            );
        }
        let edge = centre + sign * (s.marker / 2.0 + s.gap);
        let (c, lc) = if neg {
            (0.0, edge)
        } else {
            (edge, area.thick - edge)
        };
        part.slots.push(marker_text_slot(
            Shape::Circle,
            area.centred(a, centre, s.marker, s.marker),
            area.rect(clamp_box(a, tw, area.len), c, tw, lc),
            area.side(neg),
        ));
    }
    part
}

fn road(area: &Area, n: usize, u: f64) -> Part {
    let t = area.thick;
    let amp = (t * 0.15).min(190.0 * u);
    sine(
        area,
        n,
        u,
        &Sine {
            amp,
            reach: 0.0,
            marker: 64.0 * u,
            gap: 4.0 * u,
            road: true,
        },
    )
}

fn wave(area: &Area, n: usize, u: f64) -> Part {
    let amp = (area.thick * 0.07).min(70.0 * u);
    sine(
        area,
        n,
        u,
        &Sine {
            amp,
            reach: 28.0 * u + 40.0 * u,
            marker: 80.0 * u,
            gap: 14.0 * u,
            road: false,
        },
    )
}

/// Pins: map pins above a dotted line, a stem to a dot, label and text below. On a vertical line
/// the pins become circles to the left of it (a pin would point sideways).
fn pins(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let base = if area.vertical {
        area.thick * 0.32
    } else {
        area.thick * 0.42
    };
    let tw = (slot * 0.92).min(360.0 * u);
    let stem = 36.0 * u;
    let mut part = Part::default();
    part.paths.push(
        area.pen()
            .m(0.0, base)
            .l(area.len, base)
            .done(PathKind::Dotted, None),
    );
    for (i, &a) in at.iter().enumerate() {
        let (shape, marker) = if area.vertical {
            (
                Shape::Circle,
                area.centred(a, base - stem - 38.0 * u, 76.0 * u, 76.0 * u),
            )
        } else {
            (
                Shape::Pin,
                area.rect(a - 38.0 * u, base - stem - 96.0 * u, 76.0 * u, 96.0 * u),
            )
        };
        part.paths.push(PathSpec {
            d: area.dot(a, base, 8.0 * u),
            kind: PathKind::Dot,
            item: Some(i),
        });
        part.paths.push(
            area.pen()
                .m(a, base)
                .l(a, base - stem)
                .done(PathKind::Stem, Some(i)),
        );
        let c = base + 24.0 * u;
        part.slots.push(marker_text_slot(
            shape,
            marker,
            area.rect(a - tw / 2.0, c, tw, (area.thick - c).min(300.0 * u)),
            area.side(false),
        ));
    }
    part
}

/// Journey: a road in perspective, narrow and high in the distance and wide and low near the
/// viewer, with pins that grow along it. The newest item is the nearest.
fn journey(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let t = area.thick;
    let (far, near) = (t * 0.38, t * 0.78);
    let pin_max = (110.0 * u).min(t * 0.14);
    let tw = (slot * 0.92).min(360.0 * u);
    let curve = |a: f64| {
        let k = (a / area.len).clamp(0.0, 1.0);
        far + (near - far) * (k * k * (3.0 - 2.0 * k) * 0.5 + k * 0.5)
    };
    let half = |a: f64| (4.0 + 26.0 * (a / area.len).clamp(0.0, 1.0)) * u;
    let steps = (n * 6).max(24);
    let xs: Vec<f64> = (0..=steps)
        .map(|k| area.len * k as f64 / steps as f64)
        .collect();
    let mut pen = area.pen().m(xs[0], curve(xs[0]) - half(xs[0]));
    for &a in &xs[1..] {
        pen = pen.l(a, curve(a) - half(a));
    }
    for &a in xs.iter().rev() {
        pen = pen.l(a, curve(a) + half(a));
    }
    let mut centre = area.pen().m(xs[0], curve(xs[0]));
    for &a in &xs[1..] {
        centre = centre.l(a, curve(a));
    }
    let mut part = Part::default();
    part.paths.push(pen.close().done(PathKind::Road, None));
    part.paths.push(centre.done(PathKind::RoadCentre, None));
    for (i, &a) in at.iter().enumerate() {
        let grow = if n > 1 {
            i as f64 / (n - 1) as f64
        } else {
            1.0
        };
        let ph = pin_max * (0.55 + 0.45 * grow);
        let tip = curve(a);
        let (shape, marker) = if area.vertical {
            (
                Shape::Circle,
                area.rect(a - ph * 0.4, tip - ph, ph * 0.8, ph * 0.8),
            )
        } else {
            (Shape::Pin, area.rect(a - ph * 0.4, tip - ph, ph * 0.8, ph))
        };
        let bottom = tip - ph - 12.0 * u;
        let lc = bottom.min(200.0 * u);
        part.slots.push(marker_text_slot(
            shape,
            marker,
            area.rect(a - tw / 2.0, bottom - lc, tw, lc),
            area.side(true),
        ));
    }
    part
}

/// Honeycomb: hexagons in a zig-zag, text alternating above and below.
fn honeycomb(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let mid = area.thick / 2.0;
    let r = (slot / 3f64.sqrt() * 0.96)
        .min(104.0 * u)
        .min(area.thick * 0.11);
    let tw = (slot * 1.5).min(420.0 * u);
    let mut part = Part::default();
    let centre = |i: usize| {
        mid + if i.is_multiple_of(2) {
            -0.75 * r
        } else {
            0.75 * r
        }
    };
    for i in 1..n {
        part.paths.push(
            area.pen()
                .m(at[i - 1], centre(i - 1))
                .l(at[i], centre(i))
                .done(PathKind::Line, Some(i)),
        );
    }
    for (i, &a) in at.iter().enumerate() {
        let neg = i.is_multiple_of(2);
        let c = centre(i);
        let edge = c + if neg { -r } else { r };
        let gap = 14.0 * u;
        let (top, lc) = if neg {
            (0.0, edge - gap)
        } else {
            (edge + gap, area.thick - edge - gap)
        };
        part.slots.push(marker_text_slot(
            Shape::Hex,
            area.centred(a, c, 3f64.sqrt() * r, 2.0 * r),
            area.rect(clamp_box(a, tw, area.len), top, tw, lc),
            area.side(neg),
        ));
    }
    part
}

/// Branches: a line with elbow connectors out to circles, alternating sides.
fn branches(area: &Area, n: usize, u: f64) -> Part {
    let (slot, at) = spots(area.len, n);
    let mid = area.thick / 2.0;
    let (reach, r) = (130.0 * u, 46.0 * u);
    let e = (slot * 0.2).min(40.0 * u);
    let tw = (slot * 1.5).min(420.0 * u);
    let mut part = Part::default();
    part.paths.push(
        area.pen()
            .m(0.0, mid)
            .l(area.len, mid)
            .done(PathKind::Line, None),
    );
    for (i, &a) in at.iter().enumerate() {
        let neg = i.is_multiple_of(2);
        let sign = if neg { -1.0 } else { 1.0 };
        let (from, to) = (a - e, a);
        part.paths.push(
            area.pen()
                .m(from, mid)
                .l(from, mid + sign * reach / 2.0)
                .l(to, mid + sign * reach / 2.0)
                .l(to, mid + sign * (reach - r))
                .done(PathKind::Stem, Some(i)),
        );
        part.paths.push(PathSpec {
            d: area.dot(from, mid, 7.0 * u),
            kind: PathKind::Dot,
            item: Some(i),
        });
        let edge = mid + sign * (reach + r + 14.0 * u);
        let (c, lc) = if neg {
            (0.0, edge)
        } else {
            (edge, area.thick - edge)
        };
        part.slots.push(marker_text_slot(
            Shape::Circle,
            area.centred(a, mid + sign * reach, 2.0 * r, 2.0 * r),
            area.rect(clamp_box(a, tw, area.len), c, tw, lc),
            area.side(neg),
        ));
    }
    part
}

fn build(kind: TimelineLayout, area: &Area, n: usize, u: f64) -> Part {
    match kind {
        // Cards has its own measurements: see `cards_layout`.
        TimelineLayout::Cards => Part::default(),
        TimelineLayout::Chain => chain(area, n, u),
        TimelineLayout::TabCards => tab_cards(area, n, u),
        TimelineLayout::Road => road(area, n, u),
        TimelineLayout::Pins => pins(area, n, u),
        TimelineLayout::Journey => journey(area, n, u),
        TimelineLayout::Honeycomb => honeycomb(area, n, u),
        TimelineLayout::Branches => branches(area, n, u),
        TimelineLayout::Wave => wave(area, n, u),
    }
}

/// Cards: a line across the middle of the space below the heading (down it on a portrait frame)
/// with cards alternating on either side. A slot's `marker` is the dot on the line and its `text` is
/// the room for the card, which is drawn from the line outwards. Unlike the other styles the cards
/// start at the beginning of the line rather than being centred.
fn cards_layout(width: u32, height: u32, n: usize) -> LayoutPlan {
    let lay = crate::timeline::layout(width, height);
    let (w, h) = (f64::from(width), f64::from(height));
    let (s, head) = (lay.scale, lay.head);
    // The track below the heading, and how much of it can be seen.
    let view = if lay.portrait { h - head } else { w };
    let along = lay.track_len(n, if lay.portrait { h } else { w });
    let track_length = if lay.portrait { head + along } else { along };
    let mid = if lay.portrait {
        w / 2.0
    } else {
        head + (h - head) / 2.0
    };
    let dot = 22.0;
    // A point `a` along the track and `c` across it, in frame coordinates.
    let at = |a: f64, c: f64| {
        if lay.portrait {
            (c, head + a)
        } else {
            (a, c)
        }
    };
    let slots = (0..n)
        .map(|i| {
            let a = lay.centre(i);
            let first = i.is_multiple_of(2);
            let (x, y) = at(a, mid);
            let marker = Rect {
                x: x - dot / 2.0,
                y: y - dot / 2.0,
                w: dot,
                h: dot,
            };
            let text = if lay.portrait {
                let tall = lay.card_h().min(2.0 * lay.slot - 8.0 * s);
                let left = if first {
                    mid - lay.conn - lay.card_w
                } else {
                    mid + lay.conn
                };
                Rect {
                    x: left,
                    y: (y - tall / 2.0).max(head),
                    w: lay.card_w,
                    h: tall,
                }
            } else {
                let room = (h - head) / 2.0 - lay.conn;
                Rect {
                    x: a - lay.card_w / 2.0,
                    y: if first { head } else { mid + lay.conn },
                    w: lay.card_w,
                    h: room,
                }
            };
            let side = match (lay.portrait, first) {
                (false, true) => Side::Above,
                (false, false) => Side::Below,
                (true, true) => Side::Left,
                (true, false) => Side::Right,
            };
            marker_text_slot(Shape::Circle, marker, text, side)
        })
        .collect();
    let (from, to) = (at(0.0, mid), at(along.max(view), mid));
    LayoutPlan {
        width: if lay.portrait { w } else { track_length },
        height: if lay.portrait { track_length.max(h) } else { h },
        track_length,
        screen_height: h,
        unit: s,
        vertical: lay.portrait,
        slots,
        paths: vec![PathSpec {
            d: format!("M{:.1} {:.1}L{:.1} {:.1}", from.0, from.1, to.0, to.1),
            kind: PathKind::Line,
            item: None,
        }],
        // On the line, after each card.
        adds: (0..n)
            .map(|i| at(lay.centre(i) + lay.slot / 2.0, mid))
            .collect(),
    }
}

/// The plan for `n` items along one track, on a `width` × `height` frame. A frame shows
/// `max_per_view` of them; spacing is the same however long the track gets.
pub fn layout(kind: TimelineLayout, width: u32, height: u32, n: usize) -> LayoutPlan {
    if kind == TimelineLayout::Cards {
        return cards_layout(width, height, n);
    }
    let (w, h) = (f64::from(width), f64::from(height));
    let u = w.min(h) / 1080.0;
    let (x0, y0) = (56.0 * u, 110.0 * u);
    let (cw, ch) = (w - 2.0 * x0, h - y0 - 64.0 * u);
    let line_style = matches!(
        kind,
        TimelineLayout::Cards
            | TimelineLayout::Pins
            | TimelineLayout::Branches
            | TimelineLayout::Wave
    );
    let vertical = h > w || (w / h < 1.2 && line_style);
    let view = if vertical { ch } else { cw };
    let per = kind.max_per_view(width, height).max(3);
    let len = if kind == TimelineLayout::TabCards && !vertical {
        (view / tab_cards_visible(view, u) * n as f64).max(view)
    } else if n <= per {
        view
    } else {
        view / per as f64 * n as f64
    };
    let track_length = if vertical { h } else { w } + (len - view);
    let mut plan = LayoutPlan {
        width: if vertical { w } else { track_length },
        height: if vertical { track_length } else { h },
        track_length,
        screen_height: h,
        unit: u,
        vertical,
        slots: Vec::new(),
        paths: Vec::new(),
        adds: Vec::new(),
    };
    if n == 0 {
        return plan;
    }
    let area = Area {
        x0,
        y0,
        len,
        thick: if vertical { cw } else { ch },
        vertical,
        view,
    };
    let part = build(kind, &area, n, u);
    plan.slots = part.slots;
    plan.paths = part.paths;
    plan.adds = (0..n)
        .map(|i| {
            let m = plan.slots[i].marker;
            if i + 1 < n {
                let o = plan.slots[i + 1].marker;
                return ((m.cx() + o.cx()) / 2.0, (m.cy() + o.cy()) / 2.0);
            }
            let (dx, dy) = if plan.vertical {
                (0.0, m.h / 2.0 + 28.0 * u)
            } else {
                (m.w / 2.0 + 28.0 * u, 0.0)
            };
            (
                (m.cx() + dx).min(plan.width - 20.0 * u),
                (m.cy() + dy).min(plan.height - 20.0 * u),
            )
        })
        .collect();
    plan
}

/// About how tall a tab card is when it has only text (a portrait track).
const TEXT_CARD: f64 = 156.0;
/// About how tall the text beside a Road or Wave marker is.
const SIDE_TEXT: f64 = 150.0;

impl LayoutPlan {
    /// Landscape tab cards with no picture on any of them: close up the room for it.
    pub fn without_pictures(&mut self) {
        if self.vertical {
            return;
        }
        let u = self.unit;
        for s in &mut self.slots {
            let Some(card) = s.card.as_mut() else {
                continue;
            };
            let gone = s.marker.y - card.y - 14.0 * u;
            card.h -= gone;
            s.marker.y -= gone;
            s.text.y -= gone;
        }
    }
}

impl LayoutPlan {
    /// Gives every tab card `need` px for its words. A landscape card grows downwards as far as
    /// the screen allows, then its picture gives way. False if that is still not enough.
    pub fn fit_text(&mut self, need: f64) -> bool {
        let u = self.unit;
        // The heading, the dotted line above the cards and a margin.
        let tallest = self.screen_height - 217.0 * u;
        let mut fits = true;
        for s in &mut self.slots {
            let Some(card) = s.card.as_mut() else {
                continue;
            };
            let short = need - s.text.h;
            if short <= 0.0 {
                continue;
            }
            if self.vertical {
                // Upright cards are a fixed size; only the picture inside can shrink, by itself.
                fits = false;
                continue;
            }
            let grow = short.min((tallest - card.h).max(0.0));
            card.h += grow;
            let picture = s.marker.y - card.y - 26.0 * u;
            let take = (short - grow).min((picture - 90.0 * u).max(0.0));
            s.marker.y -= take;
            s.text.y -= take;
            s.text.h += grow + take;
            fits &= short - grow - take <= 0.5;
        }
        fits
    }
}

/// Where the heading and the track go so that, as one group, they sit in the middle of the
/// frame: (how far down the heading moves, how far down the track is drawn). Only the styles
/// that would otherwise leave an empty band move; others get `(0, 0)`.
pub fn group_shift(kind: TimelineLayout, plan: &LayoutPlan, text_only: bool) -> (f64, f64) {
    let u = plan.unit;
    if plan.slots.is_empty() {
        return (0.0, 0.0);
    }
    if plan.vertical {
        return (0.0, tab_cards_drop(kind, plan, text_only));
    }
    let (top, bottom) = match kind {
        TimelineLayout::TabCards => {
            let cards = plan.slots.iter().filter_map(|s| s.card);
            cards.fold((f64::MAX, 0.0f64), |(t, b), c| {
                // The dotted line and its dots are above the cards.
                (t.min(c.y - 57.0 * u), b.max(c.y + c.h))
            })
        }
        TimelineLayout::Road | TimelineLayout::Wave => {
            plan.slots.iter().fold((f64::MAX, 0.0f64), |(t, b), s| {
                let (from, to) = match s.side {
                    Side::Above => (s.text.y + s.text.h - SIDE_TEXT * u, s.marker.y + s.marker.h),
                    _ => (s.marker.y, s.text.y + SIDE_TEXT * u),
                };
                (t.min(from), b.max(to))
            })
        }
        _ => return (0.0, 0.0),
    };
    let (head, gap) = (120.0 * u, 32.0 * u);
    let shift = ((plan.screen_height - head - gap - (bottom - top)) / 2.0).max(0.0);
    (shift, shift + head + gap - top)
}

/// Portrait tab cards that do not scroll move down into the middle of the space below the
/// heading. `text_only`: no card has a picture, so they are all short.
fn tab_cards_drop(kind: TimelineLayout, plan: &LayoutPlan, text_only: bool) -> f64 {
    let u = plan.unit;
    let scrolls = plan.track_length > plan.screen_height + 0.5;
    let cards: Vec<Rect> = plan.slots.iter().filter_map(|s| s.card).collect();
    let (Some(first), false, TimelineLayout::TabCards) = (cards.first(), scrolls, kind) else {
        return 0.0;
    };
    let tall = |c: &Rect| {
        if text_only {
            c.h.min(TEXT_CARD * u)
        } else {
            c.h
        }
    };
    let bottom = cards.iter().map(|c| c.y + tall(c)).fold(0.0, f64::max);
    let head = 120.0 * u;
    ((head + plan.screen_height) / 2.0 - (first.y + bottom) / 2.0).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(u32, u32); 4] = [(1920, 1080), (1080, 1920), (3840, 1080), (1080, 1080)];

    #[test]
    fn every_style_fits_without_overlaps() {
        for kind in TimelineLayout::ALL {
            for (w, h) in SIZES {
                let cap = kind.max_per_view(w, h);
                for n in (1..=cap).chain([cap + 1, cap * 3]) {
                    let plan = layout(kind, w, h, n);
                    let name = format!("{kind:?} {w}x{h} n={n}");
                    assert_eq!(plan.slots.len(), n, "{name}");
                    assert_eq!(plan.adds.len(), n, "{name}");
                    let u = plan.unit;
                    let mut rects = Vec::new();
                    for (i, s) in plan.slots.iter().enumerate() {
                        for (what, r) in [("marker", s.marker), ("text", s.text)] {
                            assert!(
                                r.inside(plan.width, plan.height),
                                "{name}: {what} {i} outside {r:?}"
                            );
                        }
                        if let Some(card) = s.card {
                            assert!(
                                card.inside(plan.width, plan.height),
                                "{name}: card {i} outside"
                            );
                        }
                        assert!(
                            s.text.w >= 120.0 * u,
                            "{name}: text {i} too narrow {:?}",
                            s.text
                        );
                        assert!(
                            s.text.h >= 90.0 * u,
                            "{name}: text {i} too short {:?}",
                            s.text
                        );
                        assert!(
                            !s.marker.intersects(&s.text),
                            "{name}: marker/text {i} overlap"
                        );
                        rects.push((i, "marker", s.marker));
                        rects.push((i, "text", s.text));
                    }
                    for (x, (i, a, ra)) in rects.iter().enumerate() {
                        for (j, b, rb) in &rects[x + 1..] {
                            assert!(!ra.intersects(rb), "{name}: {a} {i} overlaps {b} {j}");
                        }
                    }
                    let cards: Vec<_> = plan.slots.iter().filter_map(|s| s.card).collect();
                    for (x, a) in cards.iter().enumerate() {
                        for b in &cards[x + 1..] {
                            assert!(!a.intersects(b), "{name}: cards overlap");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn portrait_turns_every_style_vertical() {
        for kind in TimelineLayout::ALL {
            let plan = layout(kind, 1080, 1920, 12);
            assert!(plan.vertical, "{kind:?}");
            assert!(plan.height > 1920.0, "{kind:?} scrolls down");
            assert_eq!(plan.width, 1080.0, "{kind:?}");
            assert!(
                plan.slots
                    .windows(2)
                    .all(|p| p[0].marker.cy() < p[1].marker.cy()),
                "{kind:?}"
            );
        }
        assert!(layout(TimelineLayout::Wave, 1080, 1080, 5).vertical);
        assert!(!layout(TimelineLayout::Chain, 1080, 1080, 5).vertical);
    }

    #[test]
    fn short_timelines_fit_and_long_ones_keep_the_same_spacing() {
        for kind in TimelineLayout::ALL {
            let per = if kind == TimelineLayout::TabCards {
                4
            } else if kind == TimelineLayout::Cards {
                crate::timeline::layout(1920, 1080).visible
            } else {
                kind.max_per_view(1920, 1080)
            };
            let full = layout(kind, 1920, 1080, per);
            assert_eq!(full.track_length, 1920.0, "{kind:?} fits");
            let long = layout(kind, 1920, 1080, per * 3);
            assert!(long.track_length > 1920.0 * 2.5, "{kind:?} one long track");
            let gap = |p: &LayoutPlan| p.slots[1].marker.cx() - p.slots[0].marker.cx();
            assert!((gap(&full) - gap(&long)).abs() < 0.01, "{kind:?} density");
            // One line from one end to the other, not one per page.
            let lines = |p: &LayoutPlan| p.paths.iter().filter(|p| p.item.is_none()).count();
            assert_eq!(lines(&full), lines(&long), "{kind:?}");
        }
    }

    #[test]
    fn heading_and_track_are_centred_as_one_group() {
        let h = 1080.0;
        for kind in [
            TimelineLayout::TabCards,
            TimelineLayout::Road,
            TimelineLayout::Wave,
        ] {
            let plan = layout(kind, 1920, 1080, 4);
            let (shift, drop) = group_shift(kind, &plan, false);
            let bottom = plan
                .slots
                .iter()
                .map(|s| match (s.card, s.side) {
                    (Some(c), _) => c.y + c.h,
                    (None, Side::Above) => s.marker.y + s.marker.h,
                    (None, _) => s.text.y + 150.0,
                })
                .fold(0.0, f64::max);
            let below = h - (bottom + drop);
            assert!((shift - below).abs() < 1.0, "{kind:?}: {shift} vs {below}");
        }
        let chain = layout(TimelineLayout::Chain, 1920, 1080, 4);
        assert_eq!(
            group_shift(TimelineLayout::Chain, &chain, false),
            (0.0, 0.0)
        );
    }

    #[test]
    fn tab_cards_grow_for_long_text_but_stay_on_screen() {
        let mut plan = layout(TimelineLayout::TabCards, 1920, 1080, 4);
        let before = plan.slots[0].card.unwrap().h;
        let need = plan.slots[0].text.h + 80.0;
        assert!(plan.fit_text(need));
        let s = &plan.slots[0];
        assert!(s.card.unwrap().h >= before && s.text.h >= need - 0.5);
        assert!(s.card.unwrap().h <= 1080.0 - 217.0);
        assert!(!plan.fit_text(2000.0));
    }

    #[test]
    fn tab_cards_are_one_size_and_four_and_a_half_show() {
        let card = |n| {
            layout(TimelineLayout::TabCards, 1920, 1080, n).slots[0]
                .card
                .unwrap()
        };
        assert_eq!((card(2).w, card(2).h), (card(12).w, card(12).h));
        let long = layout(TimelineLayout::TabCards, 1920, 1080, 12);
        let seen = long
            .slots
            .iter()
            .filter(|s| s.card.unwrap().x < 1920.0)
            .count();
        assert_eq!(seen, 5);
        let fifth = long.slots[4].card.unwrap();
        assert!(fifth.x + fifth.w > 1920.0, "the fifth card is cut off");
    }
}
