//! Editing a media slider: its items, and the touchpoints on its pictures.

use crate::{
    LayerItem, LayerKind, MediaId, MediaRef, Slide, SlideKind, SliderItem, Touch, TouchPin,
};
use uuid::Uuid;

/// The longest title and description of a slider item.
pub const ITEM_TITLE_MAX: usize = 60;
pub const ITEM_CAPTION_MAX: usize = 140;

impl SliderItem {
    pub fn new(id: MediaId) -> Self {
        Self {
            media: MediaRef {
                id,
                title: String::new(),
                rotate: 0,
                headline: String::new(),
                caption: String::new(),
                voice_over: None,
                map: None,
            },
            touches: Vec::new(),
        }
    }

    /// Another picture in its place; the words and touchpoints stay.
    pub fn replace(&mut self, id: MediaId) {
        self.media.id = id;
        self.media.rotate = 0;
        self.media.map = None;
        self.repin();
    }

    /// Touchpoints name the picture they are on.
    pub fn repin(&mut self) {
        let to = format!("pic:{}", self.media.id);
        for item in &mut self.touches {
            if let LayerKind::Touch(t) = &mut item.kind {
                if let Some(pin) = &mut t.pin {
                    pin.to = to.clone();
                }
            }
        }
    }

    /// A touchpoint at `x`, `y` (0 to 1 across and down the picture).
    pub fn add_touch(&mut self, x: f32, y: f32) -> Uuid {
        let touch = Touch {
            order: self.touches.len() as u32,
            ..Touch::default()
        };
        let mut item = LayerItem::new(LayerKind::Touch(Box::new(touch)));
        let id = item.id;
        let to = format!("pic:{}", self.media.id);
        place(&mut item, TouchPin { to, x, y });
        self.touches.push(item);
        id
    }

    pub fn move_touch(&mut self, id: Uuid, x: f32, y: f32) {
        let to = format!("pic:{}", self.media.id);
        if let Some(item) = self.touches.iter_mut().find(|t| t.id == id) {
            place(item, TouchPin { to, x, y });
        }
    }
}

fn place(item: &mut LayerItem, mut pin: TouchPin) {
    pin.x = pin.x.clamp(0.0, 1.0);
    pin.y = pin.y.clamp(0.0, 1.0);
    (item.x, item.y) = (pin.x * 100.0, pin.y * 100.0);
    if let LayerKind::Touch(t) = &mut item.kind {
        t.pin = Some(pin);
    }
}

impl Slide {
    pub fn slider(&self, id: Uuid) -> Option<&Vec<SliderItem>> {
        match &self.element(id)?.kind {
            SlideKind::Slider { media } => Some(media),
            _ => None,
        }
    }

    pub fn slider_mut(&mut self, id: Uuid) -> Option<&mut Vec<SliderItem>> {
        match &mut self.element_mut(id)?.kind {
            SlideKind::Slider { media } => Some(media),
            _ => None,
        }
    }

    /// Takes a touchpoint to the same place on another picture of the slider.
    pub fn touch_to_picture(&mut self, slider: Uuid, touch: Uuid, picture: MediaId) {
        let Some(items) = self.slider_mut(slider) else {
            return;
        };
        let Some(to) = items.iter().position(|i| i.media.id == picture) else {
            return;
        };
        let Some((from, at)) = items
            .iter()
            .enumerate()
            .find_map(|(n, i)| Some((n, i.touches.iter().position(|t| t.id == touch)?)))
        else {
            return;
        };
        let moved = items[from].touches.remove(at);
        items[to].touches.push(moved);
        items[to].repin();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SlideElement;

    fn pin(item: &SliderItem) -> TouchPin {
        match &item.touches[0].kind {
            LayerKind::Touch(t) => t.pin.clone().unwrap(),
            _ => panic!("not a touchpoint"),
        }
    }

    #[test]
    fn touchpoints_stay_with_their_picture() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let mut first = SliderItem::new(a);
        let touch = first.add_touch(0.25, 1.4);
        assert_eq!(pin(&first).y, 1.0);
        let id = Uuid::from_u128(9);
        let mut slide = Slide {
            id: Uuid::nil(),
            name: String::new(),
            welcome_loop: false,
            background: None,
            elements: vec![SlideElement::new(
                id,
                [0.0, 0.0, 50.0, 50.0],
                SlideKind::Slider {
                    media: vec![first, SliderItem::new(b)],
                },
            )],
        };
        slide.touch_to_picture(id, touch, b);
        let items = slide.slider_mut(id).unwrap();
        assert!(items[0].touches.is_empty());
        assert_eq!(pin(&items[1]).to, format!("pic:{b}"));
        items[1].replace(c);
        assert_eq!(pin(&items[1]).to, format!("pic:{c}"));
    }
}
