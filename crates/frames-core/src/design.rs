//! Design frames: free-form pages of text, pictures, video and shapes, shown on a screen.
//! Positions and sizes are percentages (0 to 100) of the page; text size is in pixels of the
//! frame's own width x height, so a page looks the same on every display.

use crate::{Interaction, MediaId, Theme, MAX_SIDE, MIN_SIDE, SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    #[default]
    Rect,
    Ellipse,
}

fn default_true() -> bool {
    true
}

fn default_text_size() -> u32 {
    64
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
        /// `None` uses the theme's text colour.
        #[serde(default)]
        color: Option<String>,
        /// Use the theme's heading font instead of the body font.
        #[serde(default)]
        heading: bool,
    },
    Image {
        #[serde(default)]
        media: Option<MediaId>,
        #[serde(default)]
        radius: u32,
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
        #[serde(default)]
        fill: String,
        #[serde(default)]
        radius: u32,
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
}

impl Element {
    pub fn new(kind: ElementKind) -> Self {
        let (w, h) = match &kind {
            ElementKind::Text { .. } => (50.0, 15.0),
            ElementKind::Shape { .. } => (30.0, 30.0),
            _ => (40.0, 40.0),
        };
        Self {
            id: Uuid::new_v4(),
            x: 10.0,
            y: 10.0,
            w,
            h,
            kind,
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
            },
        }
    }

    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            ElementKind::Text { .. } => "text",
            ElementKind::Image { .. } => "image",
            ElementKind::Video { .. } => "video",
            ElementKind::Shape { .. } => "shape",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Page {
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    /// `None` uses the theme's background.
    #[serde(default)]
    pub background: Option<String>,
    /// Drawn first, behind the elements.
    #[serde(default)]
    pub background_media: Option<MediaId>,
    /// Later elements are drawn on top of earlier ones.
    #[serde(default)]
    pub elements: Vec<Element>,
}

impl Page {
    pub fn new(name: &str) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.to_string(),
            background: None,
            background_media: None,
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
            for e in &mut page.elements {
                e.w = e.w.clamp(1.0, 100.0);
                e.h = e.h.clamp(1.0, 100.0);
                e.x = e.x.clamp(0.0, 100.0 - e.w);
                e.y = e.y.clamp(0.0, 100.0 - e.h);
                if let ElementKind::Text { size, .. } = &mut e.kind {
                    *size = (*size).clamp(8, 600);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_frame_has_a_page_and_validate_keeps_elements_on_the_page() {
        let mut f = DesignFrame::new(1920, 1080, Theme::default());
        assert_eq!(f.pages.len(), 1);
        let mut e = Element::new(ElementKind::Shape {
            shape: ShapeKind::Rect,
            fill: "#fff".into(),
            radius: 0,
        });
        e.x = 90.0;
        e.w = 40.0;
        f.pages[0].elements.push(e);
        f.pages.push(Page::new("x"));
        f.validate();
        let e = &f.pages[0].elements[0];
        assert!(e.x + e.w <= 100.0 + f32::EPSILON);
        f.pages.clear();
        f.validate();
        assert_eq!(f.pages.len(), 1);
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
    }
}
