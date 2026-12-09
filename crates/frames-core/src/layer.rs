//! Things placed freely on a screen of an interactive frame: text, pictures, the logo and shapes.
//! Positions and sizes are percentages (0 to 100) of the screen. They stay where they are while the
//! content underneath scrolls. Colours are named places in the brand's look, never loose values, so
//! a brand update reaches them.

use crate::{contrast_ratio, contrast_text, touch::Touch, Align, ListStyle, MediaId, Theme};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Small, medium or large, in the frame's type scale.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextSize {
    S,
    #[default]
    M,
    L,
}

impl TextSize {
    /// How much a field's usual size is changed by.
    pub fn factor(self) -> f64 {
        match self {
            TextSize::S => 0.8,
            TextSize::M => 1.0,
            TextSize::L => 1.25,
        }
    }
}

/// One of the brand's two fonts; `Auto` keeps the one the text has by itself.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FontRole {
    #[default]
    Auto,
    Heading,
    Body,
}

/// The room between letters.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Spacing {
    Tight,
    #[default]
    Normal,
    Wide,
    Wider,
}

impl Spacing {
    /// In ems; `None` keeps what the text has by itself.
    pub fn em(self) -> Option<f64> {
        match self {
            Spacing::Tight => Some(-0.02),
            Spacing::Normal => None,
            Spacing::Wide => Some(0.06),
            Spacing::Wider => Some(0.14),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct TextStyle {
    pub size: TextSize,
    /// `None` keeps the weight the text has by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    pub italic: bool,
    pub font: FontRole,
    pub spacing: Spacing,
    /// For typed fields. Free-hand text keeps its colour and alignment beside its words.
    pub ink: Ink,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<Align>,
    /// A size in the frame's own pixels. `None` keeps the old three-step `size`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub px: Option<u16>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
    /// How the lines are marked (a paragraph may have its own).
    #[serde(skip_serializing_if = "ListStyle::is_none")]
    pub list: ListStyle,
}

impl TextStyle {
    /// Nothing set: the text looks as it does by itself.
    pub fn is_plain(&self) -> bool {
        *self == TextStyle::default()
    }
}

/// A colour of the brand's look.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Ink {
    /// Whatever reads well for text; the accent for a shape.
    #[default]
    Auto,
    Accent,
    Text,
    Surface,
    Background,
    /// A colour of the brand's palette, by its place.
    Palette(u8),
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayerShape {
    #[default]
    Rect,
    Circle,
    Line,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LayerKind {
    Text {
        #[serde(default)]
        text: String,
        #[serde(default)]
        style: TextStyle,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        ink: Ink,
    },
    Image {
        #[serde(default)]
        media: Option<MediaId>,
    },
    /// The brand's logo.
    Logo,
    /// A marker that opens a popup. Its `x` and `y` are its middle.
    Touch(Box<Touch>),
    Shape {
        #[serde(default)]
        shape: LayerShape,
        #[serde(default)]
        ink: Ink,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LayerItem {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: LayerKind,
    /// How far a picture or logo is turned, in degrees clockwise.
    #[serde(default)]
    pub rotate: u16,
    /// How see-through a picture or logo is, in percent.
    #[serde(default)]
    pub transparency: u8,
    /// A shape's border: 0 none, 1 thin, 2 medium, 3 thick.
    #[serde(default)]
    pub border: u8,
    #[serde(default)]
    pub border_ink: Ink,
    /// A rectangle's corner radius; the brand's when not set.
    #[serde(default)]
    pub radius: Option<u16>,
    /// A shape drawn with its border only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_fill: bool,
    /// A line's weight: 0 medium, 1 thin, 2 thick.
    #[serde(default)]
    pub weight: u8,
    #[serde(default)]
    pub dashed: bool,
    /// A line's arrow ends: bit 1 at its start, bit 2 at its end.
    #[serde(default)]
    pub arrows: u8,
    /// Cannot be moved, resized or deleted until unlocked.
    #[serde(default)]
    pub locked: bool,
}

impl LayerItem {
    /// A new one in the middle of the screen.
    pub fn new(kind: LayerKind) -> Self {
        let (w, h) = match &kind {
            LayerKind::Text { .. } => (30.0, 8.0),
            LayerKind::Image { .. } => (24.0, 28.0),
            LayerKind::Logo => (14.0, 9.0),
            LayerKind::Touch(_) => (0.0, 0.0),
            LayerKind::Shape {
                shape: LayerShape::Line,
                ..
            } => (30.0, 3.0),
            LayerKind::Shape { .. } => (20.0, 20.0),
        };
        Self {
            id: Uuid::new_v4(),
            x: (100.0 - w) / 2.0,
            y: (100.0 - h) / 2.0,
            w,
            h,
            kind,
            rotate: 0,
            transparency: 0,
            border: 0,
            border_ink: Ink::default(),
            radius: None,
            no_fill: false,
            weight: 0,
            dashed: false,
            arrows: 0,
            locked: false,
        }
    }

    /// Kept on the screen, and never too small to take hold of.
    pub fn clamp(&mut self) {
        if let LayerKind::Touch(t) = &mut self.kind {
            t.clamp();
            (self.w, self.h) = (0.0, 0.0);
            self.x = self.x.clamp(0.0, 100.0);
            self.y = self.y.clamp(0.0, 100.0);
            return;
        }
        self.w = self.w.clamp(1.0, 100.0);
        self.h = self.h.clamp(1.0, 100.0);
        self.x = self.x.clamp(0.0, 100.0 - self.w);
        self.y = self.y.clamp(0.0, 100.0 - self.h);
    }
}

impl Theme {
    /// The colour an ink stands for; `None` for `Auto`.
    pub fn ink(&self, ink: Ink) -> Option<&str> {
        match ink {
            Ink::Auto => None,
            Ink::Accent => Some(&self.accent),
            Ink::Text => Some(&self.text),
            Ink::Surface => Some(&self.surface),
            Ink::Background => Some(&self.background),
            Ink::Palette(i) => self.palette.get(usize::from(i)).map(String::as_str),
        }
    }

    /// The inks to offer: the roles first, then palette colours that are not already among them.
    pub fn inks(&self) -> Vec<(Ink, String)> {
        let roles = [Ink::Accent, Ink::Text, Ink::Surface, Ink::Background];
        let palette = (0..self.palette.len().min(255)).map(|i| Ink::Palette(i as u8));
        let mut out: Vec<(Ink, String)> = Vec::new();
        for ink in roles.into_iter().chain(palette) {
            if let Some(hex) = self.ink(ink) {
                if !out.iter().any(|(_, h)| h.eq_ignore_ascii_case(hex)) {
                    out.push((ink, hex.to_string()));
                }
            }
        }
        out
    }

    /// The colour of a slide's text: any chosen one, readable or not; left to itself, one that
    /// reads on `behind`.
    pub fn picked_ink(&self, ink: Ink, behind: &str) -> String {
        self.ink(ink)
            .map_or_else(|| contrast_text(behind), str::to_string)
    }

    /// The colour of text on `behind`: a chosen one when it can be read there (4.5:1), else
    /// white, near-black or black, whichever the background needs.
    pub fn text_ink(&self, ink: Ink, behind: &str) -> String {
        self.ink(ink)
            .filter(|c| contrast_ratio(c, behind).is_some_and(|r| r >= 4.5))
            .map_or_else(|| contrast_text(behind), str::to_string)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_stay_on_the_screen() {
        let mut i = LayerItem::new(LayerKind::Logo);
        (i.x, i.y, i.w, i.h) = (95.0, -3.0, 20.0, 0.0);
        i.clamp();
        assert_eq!((i.x, i.y, i.w, i.h), (80.0, 0.0, 20.0, 1.0));
    }

    #[test]
    fn text_is_always_readable() {
        let t = Theme {
            palette: vec!["#ffffff".into(), "#4a5565".into()],
            ..Theme::default()
        };
        for behind in [
            "#000000",
            "#ffffff",
            "#4a5565",
            "#777777",
            &t.accent.clone(),
        ] {
            for ink in [Ink::Auto, Ink::Accent, Ink::Palette(0), Ink::Palette(1)] {
                let c = t.text_ink(ink, behind);
                assert!(
                    contrast_ratio(&c, behind).unwrap() >= 4.5,
                    "{c} on {behind}"
                );
            }
        }
        // Left to itself, the words take no brand colour, only what the background needs.
        assert_eq!(t.text_ink(Ink::Auto, "#ffffff"), contrast_text("#ffffff"));
        // A slide's text keeps any choice.
        assert_eq!(t.picked_ink(Ink::Palette(0), "#ffffff"), "#ffffff");
        assert_eq!(t.picked_ink(Ink::Auto, "#ffffff"), contrast_text("#ffffff"));
        // A readable choice is kept.
        assert_eq!(t.text_ink(Ink::Palette(0), "#000000"), "#ffffff");
        // Palette colours that repeat a role are offered once.
        assert!(t.inks().len() <= 6);
    }

    #[test]
    fn loads_with_only_a_position_and_a_kind() {
        let item: LayerItem = serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0,
            "kind": { "kind": "text" }
        }))
        .unwrap();
        assert!(matches!(item.kind, LayerKind::Text { ink: Ink::Auto, .. }));
    }
}
