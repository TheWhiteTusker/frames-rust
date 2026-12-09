//! Editing a media slider's items, and touchpoints: on those items, and on a picture, video or
//! map placed on a slide. A touchpoint's place is a share (0 to 1) of what it is on.

use crate::{
    LayerItem, LayerKind, MediaId, MediaRef, Slide, SlideElement, SlideKind, SliderItem, Touch,
    TouchPin,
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
            radius: 0,
            transparency: 0,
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

    /// A quarter turn clockwise; the touchpoints go round with the picture.
    pub fn turn(&mut self) {
        self.media.rotate = (self.media.rotate + 90) % 360;
        turn_touches(&mut self.touches);
    }

    /// What its touchpoints are pinned to.
    pub fn pin_name(&self) -> String {
        format!("pic:{}", self.media.id)
    }
}

/// A new touchpoint on `to` at `x`, `y`.
pub fn add_touch(touches: &mut Vec<LayerItem>, to: String, x: f32, y: f32) -> Uuid {
    let touch = Touch {
        order: touches.len() as u32,
        ..Touch::default()
    };
    let mut item = LayerItem::new(LayerKind::Touch(Box::new(touch)));
    let id = item.id;
    place(&mut item, TouchPin { to, x, y });
    touches.push(item);
    id
}

pub fn move_touch(touches: &mut [LayerItem], id: Uuid, x: f32, y: f32) {
    if let Some(item) = touches.iter_mut().find(|t| t.id == id) {
        if let LayerKind::Touch(t) = &item.kind {
            let to = t.pin.as_ref().map(|p| p.to.clone()).unwrap_or_default();
            place(item, TouchPin { to, x, y });
        }
    }
}

fn turn_touches(touches: &mut [LayerItem]) {
    for item in touches {
        if let LayerKind::Touch(t) = &item.kind {
            if let Some(pin) = t.pin.clone() {
                place(
                    item,
                    TouchPin {
                        x: 1.0 - pin.y,
                        y: pin.x,
                        ..pin
                    },
                );
            }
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

impl SlideElement {
    /// A picture, video or map can carry touchpoints; nothing else on a slide can.
    pub fn takes_touches(&self) -> bool {
        matches!(self.kind, SlideKind::Image { media: Some(_) })
    }

    pub fn pin_name(&self) -> String {
        format!("pic:{}", self.id)
    }

    /// Its touchpoints as drawn: pinned to it, whatever it was copied from.
    pub fn pinned_touches(&self) -> Vec<LayerItem> {
        let mut touches = self.touches.clone();
        for item in &mut touches {
            if let LayerKind::Touch(t) = &mut item.kind {
                if let Some(pin) = &mut t.pin {
                    pin.to = self.pin_name();
                }
            }
        }
        touches
    }

    pub fn turn(&mut self) {
        self.rotate = (self.rotate + 90) % 360;
        turn_touches(&mut self.touches);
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

    fn pin(item: &SliderItem) -> TouchPin {
        match &item.touches[0].kind {
            LayerKind::Touch(t) => t.pin.clone().unwrap(),
            _ => panic!("not a touchpoint"),
        }
    }

    #[test]
    fn a_copied_pictures_touchpoints_are_on_the_copy() {
        let at = [10.0, 10.0, 30.0, 30.0];
        let kind = SlideKind::Image {
            media: Some(Uuid::from_u128(1)),
        };
        let mut element = SlideElement::new(Uuid::from_u128(5), at, kind);
        assert!(element.takes_touches());
        let to = element.pin_name();
        add_touch(&mut element.touches, to, 0.1, 0.2);
        element.id = Uuid::from_u128(6);
        let LayerKind::Touch(t) = &element.pinned_touches()[0].kind else {
            panic!("not a touchpoint");
        };
        assert_eq!(t.pin.as_ref().unwrap().to, element.pin_name());
    }

    #[test]
    fn old_slider_items_load_unchanged() {
        let id = Uuid::from_u128(1);
        let old = format!(r#"{{"id":"{id}","rotate":90,"caption":"x"}}"#);
        let item: SliderItem = serde_json::from_str(&old).unwrap();
        // The old turn (in degrees) is the new Rotation; nothing else appears.
        assert_eq!(
            (item.media.rotate, item.radius, item.transparency),
            (90, 0, 0)
        );
        let again = serde_json::to_string(&item).unwrap();
        assert!(!again.contains("radius") && !again.contains("transparency"));
    }

    #[test]
    fn a_turned_picture_keeps_its_corners() {
        let mut item = SliderItem::new(Uuid::from_u128(1));
        item.media.rotate = 30;
        item.radius = 24;
        item.transparency = 40;
        let back: SliderItem =
            serde_json::from_str(&serde_json::to_string(&item).unwrap()).unwrap();
        assert_eq!(
            (back.media.rotate, back.radius, back.transparency),
            (30, 24, 40)
        );
        let mut e = SlideElement::new(
            Uuid::from_u128(2),
            [0.0, 0.0, 10.0, 10.0],
            SlideKind::Image {
                media: Some(Uuid::from_u128(1)),
            },
        );
        e.rotate = 30;
        e.corners = crate::PictureCorners::Rounded;
        e.radius = Some(24);
        let e: SlideElement = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!((e.rotate, e.radius), (30, Some(24)));
        assert!(!e.corners.is_square());
    }

    #[test]
    fn touchpoints_stay_with_their_picture() {
        let (a, b, c) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let mut first = SliderItem::new(a);
        let to = first.pin_name();
        let touch = add_touch(&mut first.touches, to, 0.25, 1.4);
        assert_eq!(pin(&first).y, 1.0);
        move_touch(&mut first.touches, touch, 0.25, 0.5);
        // A quarter turn clockwise takes the left of the picture to its top.
        first.turn();
        assert_eq!((pin(&first).x, pin(&first).y), (0.5, 0.25));
        let id = Uuid::from_u128(9);
        let mut slide = Slide {
            transition: Default::default(),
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
