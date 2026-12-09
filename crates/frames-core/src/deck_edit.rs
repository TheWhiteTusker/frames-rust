//! Editing what is on a slide. Elements later in the list are in front.

use crate::{Deck, LayerShape, Link, Slide, SlideElement, SlideKind, Theme};
use uuid::Uuid;

/// What sits over a slide's background picture is on something dark.
pub const OVER_PICTURE: &str = "#101114";
/// How close, in percent, an edge must be to snap to a line.
const SNAP: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Forward,
    Front,
    Backward,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlignTo {
    Left,
    Centre,
    Right,
    Top,
    Middle,
    Bottom,
}

impl SlideElement {
    pub fn bounds(&self) -> [f32; 4] {
        [self.x, self.y, self.w, self.h]
    }

    /// Moved or resized, never so far or so small that it cannot be taken hold of.
    pub fn set_bounds(&mut self, [x, y, w, h]: [f32; 4]) {
        self.w = w.clamp(1.0, 100.0);
        self.h = h.clamp(1.0, 100.0);
        self.x = x.clamp(2.0 - self.w, 98.0);
        self.y = y.clamp(2.0 - self.h, 98.0);
    }

    /// Whether tapping it can lead somewhere. A smart block (its cards can) and a slider cannot.
    pub fn can_link(&self) -> bool {
        !matches!(
            self.kind,
            SlideKind::Block(_) | SlideKind::Slider { .. } | SlideKind::Qr { .. }
        )
    }

    /// The longest text it takes.
    pub fn text_limit(&self) -> Option<usize> {
        use crate::TextRole;
        match &self.kind {
            SlideKind::Text { role, .. } => Some(match role {
                TextRole::Heading | TextRole::Title => 60,
                TextRole::Subtitle => 100,
                TextRole::Label => 40,
                TextRole::Body => 1200,
                TextRole::Plain => 400,
            }),
            SlideKind::Button { .. } => Some(24),
            _ => None,
        }
    }
}

impl Deck {
    /// The number a slide is known by: welcome slides are not counted while they are hidden.
    pub fn number(&self, at: usize) -> usize {
        let hidden = if crate::SHOW_WELCOME_LOOP {
            0
        } else {
            self.start()
        };
        (at + 1).saturating_sub(hidden)
    }

    /// Where a link leads, in words.
    pub fn link_name(&self, link: Link) -> String {
        match link {
            Link::Slide(id) => self.slides.iter().position(|s| s.id == id).map_or_else(
                || "A slide that is gone".to_string(),
                |i| format!("Slide {} · {}", self.number(i), self.slides[i].name),
            ),
            Link::Previous => "Previous slide".into(),
            Link::Next => "Next slide".into(),
            Link::Back => "Back".into(),
        }
    }
}

/// The box around several boxes.
fn around(boxes: impl Iterator<Item = [f32; 4]>) -> Option<[f32; 4]> {
    boxes
        .map(|[x, y, w, h]| [x, y, x + w, y + h])
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
        .map(|[l, t, r, b]| [l, t, r - l, b - t])
}

/// How far to shift a box being moved so that an edge or its middle meets one of the slide's or of
/// another element's, and where to draw the guides: (shift across, shift down, line across, line
/// down).
pub fn snap(moving: [f32; 4], others: &[[f32; 4]]) -> (f32, f32, Option<f32>, Option<f32>) {
    let along = |at: usize, len: usize| {
        let mine = [
            moving[at],
            moving[at] + moving[len] / 2.0,
            moving[at] + moving[len],
        ];
        let lines = [0.0, 50.0, 100.0].into_iter().chain(
            others
                .iter()
                .flat_map(|o| [o[at], o[at] + o[len] / 2.0, o[at] + o[len]]),
        );
        lines
            .flat_map(|line| mine.map(|m| (line - m, line)))
            .filter(|(shift, _)| shift.abs() <= SNAP)
            .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    };
    let (across, down) = (along(0, 2), along(1, 3));
    (
        across.map_or(0.0, |a| a.0),
        down.map_or(0.0, |d| d.0),
        across.map(|a| a.1),
        down.map(|d| d.1),
    )
}

impl Slide {
    pub fn element(&self, id: Uuid) -> Option<&SlideElement> {
        self.elements.iter().find(|e| e.id == id)
    }

    pub fn element_mut(&mut self, id: Uuid) -> Option<&mut SlideElement> {
        self.elements.iter_mut().find(|e| e.id == id)
    }

    /// The ids with everything grouped with them, in the slide's order.
    pub fn with_groups(&self, ids: &[Uuid]) -> Vec<Uuid> {
        let groups: Vec<Uuid> = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .filter_map(|e| e.group)
            .collect();
        self.elements
            .iter()
            .filter(|e| ids.contains(&e.id) || e.group.is_some_and(|g| groups.contains(&g)))
            .map(|e| e.id)
            .collect()
    }

    /// Removes them; locked ones stay.
    pub fn remove(&mut self, ids: &[Uuid]) {
        self.elements.retain(|e| e.locked || !ids.contains(&e.id));
    }

    pub fn copies(&self, ids: &[Uuid]) -> Vec<SlideElement> {
        self.elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .cloned()
            .collect()
    }

    /// Adds copies in front, with ids and groups of their own, a little down and right when the
    /// place is taken. Returns their ids.
    pub fn paste(&mut self, items: &[SlideElement]) -> Vec<Uuid> {
        let mut groups: Vec<(Uuid, Uuid)> = Vec::new();
        let mut ids = Vec::new();
        for item in items {
            let mut copy = fresh_copy(item, &mut groups);
            while self
                .elements
                .iter()
                .any(|e| e.bounds() == copy.bounds() && copy.x < 90.0)
            {
                copy.x += 2.0;
                copy.y += 2.0;
            }
            ids.push(copy.id);
            self.elements.push(copy);
        }
        ids
    }

    /// Adds copies in front, all moved by (`dx`, `dy`) percent of the slide, so a pasted group keeps
    /// its shape. The move is held back where it would carry the copies off the slide. A smart
    /// block is left out when the slide already has one. Returns the new ids.
    pub fn paste_by(&mut self, items: &[SlideElement], dx: f32, dy: f32) -> Vec<Uuid> {
        let has_block = self.block().is_some();
        let items: Vec<&SlideElement> = items
            .iter()
            .filter(|e| !(has_block && matches!(e.kind, SlideKind::Block(_))))
            .collect();
        let edge = |lo: f32, hi: f32, d: f32| {
            // Only held back by an edge the copies are not already past.
            if d > 0.0 {
                d.min((100.0 - hi).max(0.0))
            } else {
                d.max(-lo.max(0.0))
            }
        };
        let left = items.iter().map(|e| e.x).fold(f32::MAX, f32::min);
        let right = items.iter().map(|e| e.x + e.w).fold(f32::MIN, f32::max);
        let top = items.iter().map(|e| e.y).fold(f32::MAX, f32::min);
        let bottom = items.iter().map(|e| e.y + e.h).fold(f32::MIN, f32::max);
        if items.is_empty() {
            return Vec::new();
        }
        let (dx, dy) = (edge(left, right, dx), edge(top, bottom, dy));
        let mut groups: Vec<(Uuid, Uuid)> = Vec::new();
        let mut ids = Vec::new();
        for item in items {
            let mut copy = fresh_copy(item, &mut groups);
            copy.x += dx;
            copy.y += dy;
            ids.push(copy.id);
            self.elements.push(copy);
        }
        ids
    }

    pub fn arrange(&mut self, ids: &[Uuid], order: Order) {
        let picked = |e: &SlideElement| ids.contains(&e.id);
        match order {
            Order::Front => self.elements.sort_by_key(picked),
            Order::Back => self.elements.sort_by_key(|e| !picked(e)),
            Order::Forward => {
                for i in (0..self.elements.len().saturating_sub(1)).rev() {
                    if picked(&self.elements[i]) && !picked(&self.elements[i + 1]) {
                        self.elements.swap(i, i + 1);
                    }
                }
            }
            Order::Backward => {
                for i in 1..self.elements.len() {
                    if picked(&self.elements[i]) && !picked(&self.elements[i - 1]) {
                        self.elements.swap(i, i - 1);
                    }
                }
            }
        }
        // A smart block fills the slide, so it stays behind everything.
        self.elements
            .sort_by_key(|e| !matches!(e.kind, SlideKind::Block(_)));
    }

    /// One element lines up with the slide; several with the box around them.
    pub fn align(&mut self, ids: &[Uuid], to: AlignTo) {
        let within = if ids.len() > 1 {
            around(self.copies(ids).iter().map(SlideElement::bounds))
        } else {
            None
        };
        let [x, y, w, h] = within.unwrap_or([0.0, 0.0, 100.0, 100.0]);
        for e in &mut self.elements {
            if e.locked || !ids.contains(&e.id) {
                continue;
            }
            match to {
                AlignTo::Left => e.x = x,
                AlignTo::Centre => e.x = x + (w - e.w) / 2.0,
                AlignTo::Right => e.x = x + w - e.w,
                AlignTo::Top => e.y = y,
                AlignTo::Middle => e.y = y + (h - e.h) / 2.0,
                AlignTo::Bottom => e.y = y + h - e.h,
            }
        }
    }

    pub fn group(&mut self, ids: &[Uuid], on: bool) {
        let group = (on && ids.len() > 1).then(Uuid::new_v4);
        for e in &mut self.elements {
            if ids.contains(&e.id) {
                // A group that led somewhere stops leading there when it is taken apart.
                if group.is_none() && e.group.is_some() {
                    e.link = None;
                    e.section = None;
                }
                e.group = group;
            }
        }
    }

    /// The colour words in the element `id` are over: a shape under their middle, else the slide.
    pub fn behind(&self, id: Uuid, theme: &Theme) -> String {
        let Some(at) = self.elements.iter().position(|e| e.id == id) else {
            return theme.background.clone();
        };
        let (cx, cy) = {
            let e = &self.elements[at];
            (e.x + e.w / 2.0, e.y + e.h / 2.0)
        };
        let under = self.elements[..at]
            .iter()
            .rev()
            .find_map(|e| match &e.kind {
                SlideKind::Shape { shape, ink }
                    if *shape != LayerShape::Line
                        && !e.no_fill
                        && e.transparency < 50
                        && (e.x..=e.x + e.w).contains(&cx)
                        && (e.y..=e.y + e.h).contains(&cy) =>
                {
                    Some(theme.ink(*ink).unwrap_or(&theme.accent).to_string())
                }
                _ => None,
            });
        under.unwrap_or_else(|| {
            if self.background.is_some() {
                OVER_PICTURE.to_string()
            } else {
                theme.background.clone()
            }
        })
    }
}

/// A copy with ids of its own (and its cards'), its group matched to the others pasted with it.
fn fresh_copy(item: &SlideElement, groups: &mut Vec<(Uuid, Uuid)>) -> SlideElement {
    let mut copy = item.clone();
    copy.id = Uuid::new_v4();
    copy.locked = false;
    copy.group = item.group.map(|old| {
        if let Some((_, new)) = groups.iter().find(|g| g.0 == old) {
            *new
        } else {
            let new = Uuid::new_v4();
            groups.push((old, new));
            new
        }
    });
    if let SlideKind::Block(block) = &mut copy.kind {
        for card in &mut block.cards {
            card.id = Uuid::new_v4();
        }
    }
    copy
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{contrast_ratio, Ink};

    fn shape(x: f32, y: f32) -> SlideElement {
        SlideElement::new(
            Uuid::new_v4(),
            [x, y, 10.0, 10.0],
            SlideKind::Shape {
                shape: LayerShape::Rect,
                ink: Ink::Auto,
            },
        )
    }

    #[test]
    fn elements_are_grouped_arranged_aligned_and_pasted() {
        let mut slide = Slide {
            transition: Default::default(),
            id: Uuid::new_v4(),
            name: String::new(),
            welcome_loop: false,
            background: None,
            elements: vec![shape(10.0, 10.0), shape(30.0, 40.0), shape(60.0, 70.0)],
        };
        let ids: Vec<Uuid> = slide.elements.iter().map(|e| e.id).collect();
        slide.group(&ids[..2], true);
        assert_eq!(slide.with_groups(&ids[..1]), ids[..2]);
        slide.align(&ids[..2], AlignTo::Left);
        assert_eq!(slide.elements[1].x, 10.0);
        slide.arrange(&ids[..1], Order::Forward);
        assert_eq!(slide.elements[1].id, ids[0]);
        slide.arrange(&ids[..1], Order::Back);
        assert_eq!(slide.elements[0].id, ids[0]);
        let copies = slide.copies(&ids[..2]);
        let new = slide.paste(&copies);
        assert_eq!(slide.elements.len(), 5);
        let group = slide.element(new[0]).unwrap().group;
        assert!(group.is_some() && group == slide.element(new[1]).unwrap().group);
        assert_ne!(group, slide.element(ids[0]).unwrap().group);
        slide.element_mut(ids[0]).unwrap().locked = true;
        slide.remove(&ids);
        assert!(slide.element(ids[0]).is_some() && slide.element(ids[1]).is_none());
    }

    #[test]
    fn a_moved_box_snaps_to_the_middle_and_to_neighbours() {
        let (dx, dy, across, down) = snap([44.7, 20.3, 10.0, 10.0], &[[0.0, 20.0, 5.0, 5.0]]);
        assert!((dx - 0.3).abs() < 0.001 && (dy + 0.3).abs() < 0.001);
        assert_eq!((across, down), (Some(50.0), Some(20.0)));
        assert_eq!(snap([13.0, 33.0, 4.0, 4.0], &[]), (0.0, 0.0, None, None));
    }

    #[test]
    fn a_picked_text_colour_stays_and_auto_stays_readable() {
        let theme = Theme::default();
        let text = SlideElement::new(
            Uuid::new_v4(),
            [10.0, 10.0, 20.0, 10.0],
            SlideKind::Text {
                text: "Hi".into(),
                style: crate::TextStyle {
                    ink: Ink::Text,
                    ..Default::default()
                },
                role: crate::TextRole::Plain,
                rich: Vec::new(),
                fixed: false,
            },
        );
        let id = text.id;
        let mut slide = Slide {
            id: Uuid::new_v4(),
            name: String::new(),
            welcome_loop: false,
            background: None,
            transition: Default::default(),
            elements: vec![text],
        };
        // A shape in the text's own colour goes behind it: the picked colour is kept.
        let under = SlideElement::new(
            Uuid::new_v4(),
            [0.0, 0.0, 100.0, 100.0],
            SlideKind::Shape {
                shape: LayerShape::Rect,
                ink: Ink::Text,
            },
        );
        slide.elements.insert(0, under);
        let SlideKind::Text { style, .. } = &slide.element(id).unwrap().kind else {
            panic!()
        };
        assert_eq!(style.ink, Ink::Text);
        // Auto still picks a colour that reads on what is behind.
        let behind = slide.behind(id, &theme);
        let auto = theme.picked_ink(Ink::Auto, &behind);
        assert!(contrast_ratio(&auto, &behind).unwrap() >= 4.5);
    }

    fn blank() -> Slide {
        Slide {
            transition: Default::default(),
            id: Uuid::new_v4(),
            name: String::new(),
            welcome_loop: false,
            background: None,
            elements: Vec::new(),
        }
    }

    #[test]
    fn copy_then_paste_moves_a_shape_and_keeps_a_group_together() {
        let mut slide = blank();
        slide.elements = vec![shape(10.0, 10.0), shape(30.0, 40.0)];
        let ids: Vec<Uuid> = slide.elements.iter().map(|e| e.id).collect();
        slide.group(&ids, true);
        slide.set_link(&ids, Some(Link::Next));
        let copies = slide.copies(&ids[..1]);
        let one = slide.paste_by(&copies, 1.0, 2.0);
        let moved = slide.element(one[0]).unwrap();
        assert_eq!((moved.x, moved.y), (11.0, 12.0));
        assert_ne!(moved.id, ids[0]);
        // The group: new ids, the link, one group of its own, the same arrangement.
        let copies = slide.copies(&ids);
        let both = slide.paste_by(&copies, 5.0, 5.0);
        let (a, b) = (
            slide.element(both[0]).unwrap(),
            slide.element(both[1]).unwrap(),
        );
        assert!(a.group.is_some() && a.group == b.group);
        assert_ne!(a.group, slide.element(ids[0]).unwrap().group);
        assert_eq!(a.link, Some(Link::Next));
        assert_eq!((b.x - a.x, b.y - a.y), (20.0, 30.0));
        // Repeated pastes keep moving; one near the edge is held on the slide.
        let held = slide.copies(&ids);
        let edge = slide.paste_by(&held, 90.0, 0.0);
        assert!(slide.element(edge[1]).unwrap().x + 10.0 <= 100.0);
    }

    #[test]
    fn a_copy_pastes_onto_another_slide() {
        let mut from = blank();
        from.elements = vec![shape(20.0, 20.0)];
        let ids: Vec<Uuid> = from.elements.iter().map(|e| e.id).collect();
        let held = from.copies(&ids);
        let mut to = blank();
        let new = to.paste_by(&held, 1.0, 1.0);
        assert_eq!(to.elements.len(), 1);
        assert_eq!(to.element(new[0]).unwrap().x, 21.0);
        assert_eq!(from.elements.len(), 1);
    }
}
