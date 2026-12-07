//! Touchpoints: markers placed anywhere on a screen that open a popup.

use crate::{Ink, LayerItem, LayerKind, MapView, MediaId};
use serde::{Deserialize, Serialize};

pub const LABEL_MAX: usize = 30;
pub const BODY_MAX: usize = 300;
pub const CAPTION_MAX: usize = 120;
pub const MEDIA_MAX: usize = 10;
/// The smallest and largest marker, in pixels on a screen 1080 px on its short side.
pub const TOUCH_PX: (u16, u16) = (16, 96);

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TouchStyle {
    #[default]
    Dot,
    Pulse,
    Ring,
    Numbered,
    Pin,
    Icon,
}

/// Across the marker, at 1080 px on the screen's short side.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TouchSize {
    Xs,
    #[default]
    S,
    M,
    L,
}

/// One slide of the popup: a picture or video, or a map (whose saved picture `id` then is).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TouchMedia {
    pub id: MediaId,
    #[serde(default)]
    pub caption: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<MapView>,
}

/// The element a touchpoint stays on, and where on it: 0 to 1 across and down its box.
///
/// `to` names the element: `layer:{id}` a free item, `item:{id}` a section's card, `pic:{id}` a
/// section's picture, or on a DIY page the element's id.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TouchPin {
    pub to: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Touch {
    /// Also the popup's title.
    pub label: String,
    pub show_label: bool,
    pub style: TouchStyle,
    /// A bundled icon, for the Icon style.
    pub icon: String,
    pub marker: TouchSize,
    /// A size in pixels chosen on the slider; it is used instead of `marker`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub across: Option<u16>,
    pub ink: Ink,
    /// Its place in the order the screen's touchpoints were added.
    pub order: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<TouchPin>,
    /// The popup's words.
    pub body: String,
    /// The popup's slides. Touchpoints made with pictures only call them "pictures".
    #[serde(alias = "pictures")]
    pub media: Vec<TouchMedia>,
}

impl Touch {
    /// Across, in pixels on a screen 1080 px on its short side.
    pub fn px(&self) -> f64 {
        if let Some(across) = self.across {
            return f64::from(across);
        }
        match self.marker {
            TouchSize::Xs => 20.0,
            TouchSize::S => 28.0,
            TouchSize::M => 36.0,
            TouchSize::L => 48.0,
        }
    }

    /// Nothing to show yet: screens leave it out.
    pub fn is_empty(&self) -> bool {
        self.body.trim().is_empty() && self.media.is_empty()
    }

    /// Words and lists kept within their limits.
    pub fn clamp(&mut self) {
        let cut = |s: &mut String, max: usize| {
            if let Some((at, _)) = s.char_indices().nth(max) {
                s.truncate(at);
            }
        };
        self.across = self.across.map(|a| a.clamp(TOUCH_PX.0, TOUCH_PX.1));
        cut(&mut self.label, LABEL_MAX);
        cut(&mut self.body, BODY_MAX);
        self.media.truncate(MEDIA_MAX);
        for m in &mut self.media {
            cut(&mut m.caption, CAPTION_MAX);
            if let Some(map) = &mut m.map {
                map.clamp();
            }
        }
    }
}

/// The number a Numbered touchpoint shows: its place among the screen's numbered ones.
pub fn number_among<'a>(all: impl Iterator<Item = &'a Touch>, of: &Touch) -> usize {
    1 + all
        .filter(|t| t.style == TouchStyle::Numbered && t.order < of.order)
        .count()
}

/// The touchpoints among a screen's free items.
pub fn touches(items: &[LayerItem]) -> impl Iterator<Item = &Touch> {
    items.iter().filter_map(|i| match &i.kind {
        LayerKind::Touch(t) => Some(t.as_ref()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touchpoints_saved_with_one_kind_of_content_keep_it() {
        let words: Touch = serde_json::from_value(
            serde_json::json!({"action": "text", "body": "Way in", "size": "m"}),
        )
        .unwrap();
        assert_eq!((words.body.as_str(), words.px()), ("Way in", 28.0));
        let id = "00000000-0000-0000-0000-000000000009";
        let pictures: Touch = serde_json::from_value(serde_json::json!(
            {"action": "image", "pictures": [{"id": id, "caption": "Door"}]}
        ))
        .unwrap();
        assert_eq!(pictures.media[0].caption, "Door");
        assert!(!pictures.is_empty());
    }

    #[test]
    fn numbers_follow_the_order_added_and_close_up() {
        let numbered = |order| Touch {
            style: TouchStyle::Numbered,
            order,
            ..Touch::default()
        };
        let mut all = vec![numbered(3), numbered(1), numbered(2)];
        assert_eq!(number_among(all.iter(), &all[0]), 3);
        all.remove(2);
        assert_eq!(number_among(all.iter(), &all[0]), 2);
    }
}
