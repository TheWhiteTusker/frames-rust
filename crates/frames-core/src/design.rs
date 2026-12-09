//! Design frames: free-form pages of text, pictures, video and shapes, shown on a screen.
//! Positions and sizes are percentages (0 to 100) of the page; text size is in pixels of the
//! frame's own width x height, so a page looks the same on every display.

use crate::{
    contrast_ratio, contrast_text,
    touch::{Touch, TouchPin},
    Ink, Interaction, MediaId, Table, Theme, MAX_SIDE, MIN_SIDE, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    #[default]
    Rect,
    Ellipse,
    /// A straight bar along the middle of its box; turn it to stand it up.
    Line,
    /// A line with a head at its right end.
    Arrow,
}

/// How an element comes in when its page appears on a screen.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    None,
    Fade,
    Slide,
    Zoom,
}

/// How a page takes over from the one before.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    #[default]
    None,
    Fade,
    Slide,
}

fn default_true() -> bool {
    true
}

fn default_text_size() -> u32 {
    64
}

fn one() -> f32 {
    1.0
}

/// The space between lines of text, as a multiple of its size.
pub const LINE_SPACING: f32 = 1.15;

fn default_spacing() -> f32 {
    LINE_SPACING
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ElementKind {
    Text {
        #[serde(default)]
        text: String,
        /// Pixels on the frame's own surface.
        #[serde(default = "default_text_size")]
        size: u32,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        align: Align,
        /// A loose colour (designs made before brand colours could be named). `ink` wins.
        #[serde(default)]
        color: Option<String>,
        /// A colour of the brand's look. Neither this nor `color`: whatever reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ink: Option<Ink>,
        /// Use the theme's heading font instead of the body font.
        #[serde(default)]
        heading: bool,
        /// One of the bundled fonts; `None` follows the brand.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        font: Option<String>,
        #[serde(default)]
        italic: bool,
        #[serde(default = "default_spacing")]
        line_spacing: f32,
        /// Extra pixels between letters.
        #[serde(default)]
        letter_spacing: f32,
    },
    /// A picture frame: empty until a picture is put in it.
    Image {
        #[serde(default)]
        media: Option<MediaId>,
        #[serde(default)]
        radius: u32,
        /// Cut to a circle or oval.
        #[serde(default)]
        round: bool,
        /// Fill the frame, losing the picture's edges. Off: the picture is shown whole.
        #[serde(default)]
        fill_frame: bool,
    },
    Video {
        #[serde(default)]
        media: Option<MediaId>,
        #[serde(default = "default_true")]
        looped: bool,
    },
    Shape {
        #[serde(default)]
        shape: ShapeKind,
        /// A loose colour (older designs). `ink` wins. Empty with no ink: the brand accent.
        #[serde(default)]
        fill: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ink: Option<Ink>,
        /// No fill: only the border shows.
        #[serde(default)]
        hollow: bool,
        #[serde(default)]
        radius: u32,
        /// Border thickness, or a line's thickness, in pixels. 0 is no border.
        #[serde(default)]
        weight: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        border_ink: Option<Ink>,
        /// A loose border colour (imported designs). `border_ink` wins.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        border_color: String,
    },
    /// The brand's logo.
    Logo,
    /// A marker that opens a popup. Its box is the marker's own size.
    Touch(Box<Touch>),
    /// A bundled line icon, in a brand colour.
    Icon {
        #[serde(default)]
        name: String,
        /// `None`: the brand accent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ink: Option<Ink>,
    },
    Table {
        #[serde(default)]
        table: Table,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Element {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: ElementKind,
    /// Degrees clockwise, about the middle.
    #[serde(default)]
    pub rotation: f32,
    /// 1 is solid, 0 is invisible.
    #[serde(default = "one")]
    pub opacity: f32,
    /// Cannot be moved, resized or deleted until unlocked.
    #[serde(default)]
    pub locked: bool,
    /// Not drawn.
    #[serde(default)]
    pub hidden: bool,
    /// Elements with the same group are selected and moved together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Uuid>,
    #[serde(default)]
    pub enter: Motion,
}

impl Element {
    pub fn new(kind: ElementKind) -> Self {
        let (w, h) = match &kind {
            ElementKind::Text { .. } => (50.0, 15.0),
            ElementKind::Shape {
                shape: ShapeKind::Line | ShapeKind::Arrow,
                ..
            } => (30.0, 4.0),
            ElementKind::Shape { .. } => (30.0, 30.0),
            ElementKind::Logo => (14.0, 9.0),
            _ => (40.0, 40.0),
        };
        Self {
            id: Uuid::new_v4(),
            x: 10.0,
            y: 10.0,
            w,
            h,
            kind,
            rotation: 0.0,
            opacity: 1.0,
            locked: false,
            hidden: false,
            group: None,
            enter: Motion::None,
        }
    }

    /// A short name for lists.
    pub fn label(&self) -> String {
        match &self.kind {
            ElementKind::Text { text, .. } => {
                let t = text.trim();
                if t.is_empty() {
                    "Text".to_string()
                } else {
                    t.chars().take(24).collect()
                }
            }
            ElementKind::Image { .. } => "Picture".to_string(),
            ElementKind::Video { .. } => "Video".to_string(),
            ElementKind::Shape { shape, .. } => match shape {
                ShapeKind::Rect => "Rectangle".to_string(),
                ShapeKind::Ellipse => "Circle".to_string(),
                ShapeKind::Line => "Line".to_string(),
                ShapeKind::Arrow => "Arrow".to_string(),
            },
            ElementKind::Logo => "Logo".to_string(),
            ElementKind::Touch(t) if t.label.trim().is_empty() => "Touchpoint".to_string(),
            ElementKind::Touch(t) => format!("Touchpoint: {}", t.label.trim()),
            ElementKind::Icon { name, .. } => format!("Icon: {name}"),
            ElementKind::Table { .. } => "Table".to_string(),
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            ElementKind::Text { .. } => "text",
            ElementKind::Image { .. } => "image",
            ElementKind::Video { .. } => "video",
            ElementKind::Shape { .. } => "shape",
            ElementKind::Logo => "logo",
            ElementKind::Touch(_) => "touch",
            ElementKind::Icon { .. } => "icon",
            ElementKind::Table { .. } => "table",
        }
    }

    /// The shape's fill colour; `None` when it is hollow or not a shape.
    pub fn fill_colour(&self, theme: &Theme) -> Option<String> {
        let ElementKind::Shape {
            shape,
            fill,
            ink,
            hollow,
            ..
        } = &self.kind
        else {
            return None;
        };
        // A line is nothing but its fill.
        if *hollow && !matches!(shape, ShapeKind::Line | ShapeKind::Arrow) {
            return None;
        }
        let named = ink.and_then(|i| theme.ink(i)).map(str::to_string);
        Some(named.unwrap_or_else(|| match fill.is_empty() {
            true => theme.accent.clone(),
            false => fill.clone(),
        }))
    }

    /// The colour of this text over `behind`: the chosen one when it reads there (4.5:1), else
    /// white, near-black or black. `None` for `behind` is a picture, where nothing can be checked.
    pub fn text_colour(&self, theme: &Theme, behind: Option<&str>) -> String {
        let (ink, color) = match &self.kind {
            ElementKind::Text { ink, color, .. } => (*ink, color.as_deref()),
            _ => (None, None),
        };
        let chosen = ink.and_then(|i| theme.ink(i)).or(color);
        match (chosen, behind) {
            (Some(c), Some(b)) if contrast_ratio(c, b).is_none_or(|r| r >= 4.5) => c.to_string(),
            (Some(c), None) => c.to_string(),
            (_, Some(b)) => contrast_text(b),
            (None, None) => theme.text.clone(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Page {
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    /// A loose colour (older designs); `None` uses the theme's background. `background_ink` wins.
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_ink: Option<Ink>,
    /// Drawn first, behind the elements.
    #[serde(default)]
    pub background_media: Option<MediaId>,
    #[serde(default)]
    pub transition: Transition,
    /// Seconds on screen in Auto-play; `None` follows the frame's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secs: Option<u32>,
    /// Later elements are drawn on top of earlier ones.
    #[serde(default)]
    pub elements: Vec<Element>,
}

impl Page {
    /// The colour behind `elements[at]`: the topmost filled shape under its middle, else the
    /// page's. `None` when a picture or video is what is behind it.
    pub fn colour_behind(&self, at: usize, theme: &Theme) -> Option<String> {
        let Some(e) = self.elements.get(at) else {
            return Some(self.colour(theme));
        };
        let (cx, cy) = (e.x + e.w / 2.0, e.y + e.h / 2.0);
        for under in self.elements[..at].iter().rev().filter(|u| !u.hidden) {
            let over = (under.x..=under.x + under.w).contains(&cx)
                && (under.y..=under.y + under.h).contains(&cy);
            if !over {
                continue;
            }
            match &under.kind {
                ElementKind::Image { media: Some(_), .. }
                | ElementKind::Video { media: Some(_), .. } => return None,
                ElementKind::Shape {
                    shape: ShapeKind::Rect | ShapeKind::Ellipse,
                    ..
                } => {
                    if let Some(c) = under.fill_colour(theme) {
                        return Some(c);
                    }
                }
                _ => {}
            }
        }
        match self.background_media {
            Some(_) => None,
            None => Some(self.colour(theme)),
        }
    }

    /// Where a point of element `e` (0 to 1 across and down) is on the page, in the frame's
    /// pixels, turned with the element.
    fn point_of(e: &Element, x: f32, y: f32, (w, h): (u32, u32)) -> (f32, f32) {
        let (pw, ph) = (w as f32 / 100.0, h as f32 / 100.0);
        let (dx, dy) = ((x - 0.5) * e.w * pw, (y - 0.5) * e.h * ph);
        let (sin, cos) = e.rotation.to_radians().sin_cos();
        (
            (e.x + e.w / 2.0) * pw + dx * cos - dy * sin,
            (e.y + e.h / 2.0) * ph + dx * sin + dy * cos,
        )
    }

    /// Pins touchpoint `id` to the topmost element under its middle, or to the page.
    pub fn pin_touch(&mut self, id: Uuid, size: (u32, u32)) {
        let Some(at) = self.elements.iter().position(|e| e.id == id) else {
            return;
        };
        let me = &self.elements[at];
        let (cx, cy) = (me.x + me.w / 2.0, me.y + me.h / 2.0);
        let (pw, ph) = (size.0 as f32 / 100.0, size.1 as f32 / 100.0);
        let pin = self
            .elements
            .iter()
            .rev()
            .filter(|e| !e.hidden && !matches!(e.kind, ElementKind::Touch(_)))
            .find_map(|e| {
                let (mx, my) = ((e.x + e.w / 2.0) * pw, (e.y + e.h / 2.0) * ph);
                let (dx, dy) = (cx * pw - mx, cy * ph - my);
                let (sin, cos) = e.rotation.to_radians().sin_cos();
                let x = (dx * cos + dy * sin) / (e.w * pw) + 0.5;
                let y = (-dx * sin + dy * cos) / (e.h * ph) + 0.5;
                ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then(|| TouchPin {
                    to: e.id.to_string(),
                    x,
                    y,
                })
            });
        if let ElementKind::Touch(t) = &mut self.elements[at].kind {
            t.pin = pin;
        }
    }

    /// Puts every pinned touchpoint back on its element, and keeps each at its size. A touchpoint
    /// whose element is gone stays where it was, on the page.
    pub fn follow_pins(&mut self, size: (u32, u32)) {
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let unit = w.min(h) / 1080.0;
        for at in 0..self.elements.len() {
            let ElementKind::Touch(t) = &self.elements[at].kind else {
                continue;
            };
            let side = t.px() as f32 * unit;
            let found = t.pin.as_ref().and_then(|p| {
                let target = self
                    .elements
                    .iter()
                    .find(|e| e.id.to_string() == p.to && !matches!(e.kind, ElementKind::Touch(_)));
                target.map(|e| Self::point_of(e, p.x, p.y, size))
            });
            let me = &mut self.elements[at];
            let (mx, my) = found.map_or((me.x + me.w / 2.0, me.y + me.h / 2.0), |(x, y)| {
                (x / w * 100.0, y / h * 100.0)
            });
            (me.w, me.h) = (side / w * 100.0, side / h * 100.0);
            (me.x, me.y) = (mx - me.w / 2.0, my - me.h / 2.0);
            me.rotation = 0.0;
            if found.is_none() {
                if let ElementKind::Touch(t) = &mut me.kind {
                    t.pin = None;
                }
            }
        }
    }

    /// The page's own background colour.
    pub fn colour(&self, theme: &Theme) -> String {
        self.background_ink
            .and_then(|i| theme.ink(i))
            .map(str::to_string)
            .or_else(|| self.background.clone())
            .unwrap_or_else(|| theme.background.clone())
    }

    pub fn new(name: &str) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.to_string(),
            background: None,
            background_ink: None,
            background_media: None,
            transition: Transition::None,
            secs: None,
            elements: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DesignFrame {
    #[serde(default = "version")]
    pub schema_version: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub interaction: Interaction,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub pages: Vec<Page>,
    /// How long each page stays up in Auto-play. Touch and Remote wait for the viewer.
    #[serde(default = "default_secs")]
    pub page_secs: u32,
}

fn version() -> u32 {
    SCHEMA_VERSION
}

fn default_secs() -> u32 {
    8
}

impl DesignFrame {
    pub fn new(width: u32, height: u32, theme: Theme) -> Self {
        let mut frame = Self {
            schema_version: SCHEMA_VERSION,
            width,
            height,
            interaction: Interaction::default(),
            theme,
            pages: vec![Page::new("Page 1")],
            page_secs: default_secs(),
        };
        frame.validate();
        frame
    }

    /// How long page `at` stays up in Auto-play.
    pub fn secs_for(&self, at: usize) -> u32 {
        self.pages
            .get(at)
            .and_then(|p| p.secs)
            .unwrap_or(self.page_secs)
    }

    /// Clamp values into their valid ranges. Always leaves at least one page.
    pub fn validate(&mut self) {
        self.schema_version = SCHEMA_VERSION;
        self.width = self.width.clamp(MIN_SIDE, MAX_SIDE);
        self.height = self.height.clamp(MIN_SIDE, MAX_SIDE);
        self.page_secs = self.page_secs.clamp(1, 600);
        if self.pages.is_empty() {
            self.pages.push(Page::new("Page 1"));
        }
        for page in &mut self.pages {
            page.secs = page.secs.map(|s| s.clamp(1, 600));
            for e in &mut page.elements {
                // An element may hang off the page, but never so far that it cannot be got back.
                e.w = e.w.clamp(1.0, 500.0);
                e.h = e.h.clamp(1.0, 500.0);
                e.x = e.x.clamp(1.0 - e.w, 99.0);
                e.y = e.y.clamp(1.0 - e.h, 99.0);
                e.rotation = e.rotation.rem_euclid(360.0);
                e.opacity = e.opacity.clamp(0.05, 1.0);
                match &mut e.kind {
                    ElementKind::Text {
                        size, line_spacing, ..
                    } => {
                        *size = (*size).clamp(8, 600);
                        *line_spacing = line_spacing.clamp(0.8, 3.0);
                    }
                    ElementKind::Shape { weight, .. } => *weight = (*weight).min(200),
                    ElementKind::Table { table } => table.validate(),
                    ElementKind::Touch(t) => t.clamp(),
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_touchpoint_moves_and_scales_with_its_element() {
        let size = (1000, 1000);
        let mut page = Page::new("P");
        let mut under = Element::new(ElementKind::Logo);
        (under.x, under.y, under.w, under.h) = (10.0, 10.0, 40.0, 20.0);
        let mut dot = Element::new(ElementKind::Touch(Box::default()));
        (dot.x, dot.y, dot.w, dot.h) = (19.0, 24.0, 2.0, 2.0);
        let id = dot.id;
        page.elements = vec![under, dot];
        page.pin_touch(id, size);
        (page.elements[0].x, page.elements[0].w) = (50.0, 20.0);
        page.follow_pins(size);
        let d = &page.elements[1];
        let (cx, cy) = (d.x + d.w / 2.0, d.y + d.h / 2.0);
        assert!(
            (cx - 55.0).abs() < 0.01 && (cy - 25.0).abs() < 0.01,
            "{cx} {cy}"
        );
        // Its element gone, it stays where it was, on the page.
        page.elements.remove(0);
        page.follow_pins(size);
        let ElementKind::Touch(t) = &page.elements[0].kind else {
            panic!()
        };
        assert!(t.pin.is_none());
    }

    #[test]
    fn pages_keep_their_own_seconds_and_old_ones_follow_the_frame() {
        let old = r#"{"width":1920,"height":1080,"page_secs":12,"pages":[
            {"id":"6a1f2c34-0000-4000-8000-000000000001","elements":[
              {"id":"6a1f2c34-0000-4000-8000-000000000002","x":1,"y":1,"w":10,"h":10,
               "kind":{"kind":"logo"}}]}]}"#;
        let mut f: DesignFrame = serde_json::from_str(old).unwrap();
        assert_eq!(f.secs_for(0), 12);
        assert_eq!(f.pages[0].transition, Transition::None);
        assert_eq!(f.pages[0].elements[0].enter, Motion::None);
        f.pages[0].secs = Some(9000);
        f.validate();
        assert_eq!(f.secs_for(0), 600);
    }

    #[test]
    fn new_frame_has_a_page_and_elements_may_hang_off_it_but_not_leave() {
        let mut f = DesignFrame::new(1920, 1080, Theme::default());
        assert_eq!(f.pages.len(), 1);
        let mut e = Element::new(ElementKind::Shape {
            shape: ShapeKind::Rect,
            fill: "#fff".into(),
            ink: None,
            hollow: false,
            radius: 0,
            weight: 0,
            border_ink: None,
            border_color: String::new(),
        });
        e.x = 90.0;
        e.w = 40.0;
        f.pages[0].elements.push(e);
        f.pages.push(Page::new("x"));
        f.validate();
        let e = &f.pages[0].elements[0];
        assert_eq!((e.x, e.w), (90.0, 40.0));
        f.pages[0].elements[0].x = 300.0;
        f.validate();
        assert_eq!(f.pages[0].elements[0].x, 99.0);
        f.pages.clear();
        f.validate();
        assert_eq!(f.pages.len(), 1);
    }

    #[test]
    fn text_takes_what_is_behind_it() {
        let theme = Theme {
            background: "#ffffff".into(),
            accent: "#e31d3e".into(),
            ..Theme::default()
        };
        let mut page = Page::new("p");
        let shape = |fill: &str| {
            Element::new(ElementKind::Shape {
                shape: ShapeKind::Rect,
                fill: fill.into(),
                ink: None,
                hollow: false,
                radius: 0,
                weight: 0,
                border_ink: None,
                border_color: String::new(),
            })
        };
        let mut text: Element = Element::new(ElementKind::Text {
            text: "Hi".into(),
            size: 60,
            bold: false,
            align: Default::default(),
            color: None,
            ink: Some(Ink::Accent),
            heading: true,
            font: None,
            italic: false,
            line_spacing: LINE_SPACING,
            letter_spacing: 0.0,
        });
        (text.w, text.h) = (30.0, 30.0);
        page.elements = vec![text.clone()];
        // The red reads on white, so it is kept.
        assert_eq!(
            text.text_colour(&theme, page.colour_behind(0, &theme).as_deref()),
            "#e31d3e"
        );
        // On a dark shape it does not.
        page.elements = vec![shape("#222222"), text.clone()];
        let behind = page.colour_behind(1, &theme);
        assert_eq!(behind.as_deref(), Some("#222222"));
        assert_eq!(
            text.text_colour(&theme, behind.as_deref()),
            contrast_text("#222222")
        );
        // Over a picture nothing can be checked.
        page.elements.remove(0);
        page.background_media = Some(Uuid::nil());
        assert_eq!(page.colour_behind(0, &theme), None);
    }

    #[test]
    fn round_trips_through_json_with_defaults() {
        let json = serde_json::json!({
            "width": 1080, "height": 1920,
            "pages": [{ "id": Uuid::nil(), "elements": [
                { "id": Uuid::nil(), "x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0,
                  "kind": { "kind": "text", "text": "Hi" } }
            ]}]
        });
        let f: DesignFrame = serde_json::from_value(json).unwrap();
        match &f.pages[0].elements[0].kind {
            ElementKind::Text { size, text, .. } => assert_eq!((*size, text.as_str()), (64, "Hi")),
            _ => panic!("expected text"),
        }
        assert_eq!(f.page_secs, 8);
        let e = &f.pages[0].elements[0];
        assert_eq!(
            (e.rotation, e.opacity, e.locked, e.hidden),
            (0.0, 1.0, false, false)
        );
    }
}
