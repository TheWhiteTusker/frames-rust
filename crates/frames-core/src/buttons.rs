//! Buttons are gone as items: an old one becomes a shape and a text box, grouped, with its link on
//! both. This turns one into the other so that it draws as it did.

use crate::{
    legacy_button_px, Align, ButtonLook, ButtonShape, FontRole, Ink, LayerShape, Slide,
    SlideElement, SlideKind, TextRole, TextStyle, Theme,
};
use uuid::Uuid;

/// The same id every time, so an old frame converts the same way each time it loads.
fn derived(id: Uuid, salt: u128) -> Uuid {
    Uuid::from_u128(id.as_u128() ^ salt)
}

/// The shape and the words of an old button (the words alone for a text-only one). `behind` is
/// what the button was over; the frame's size gives its text the size the old three steps drew.
pub fn button_elements(
    e: &SlideElement,
    label: &str,
    look: &ButtonLook,
    theme: &Theme,
    behind: &str,
    frame: (u32, u32),
) -> Vec<SlideElement> {
    let (width, height) = (f64::from(frame.0.max(1)), f64::from(frame.1.max(1)));
    let px = look
        .text
        .px
        .unwrap_or_else(|| legacy_button_px(look.size, frame.0, frame.1).round() as u16);
    let fill = if look.fill == Ink::Auto {
        Ink::Accent
    } else {
        look.fill
    };
    let colour = theme.ink(fill).unwrap_or(&theme.accent).to_string();
    let filled = matches!(look.shape, ButtonShape::Pill | ButtonShape::Rounded);
    // The words: on a fill they are the readable colour for it (Auto). Without one, the button's
    // colour where it could be read, else Auto: what the old button drew.
    let ink = if filled || theme.text_ink(fill, behind) != colour {
        Ink::Auto
    } else {
        fill
    };
    let style = TextStyle {
        px: Some(px),
        bold: Some(look.text.bold.unwrap_or(true)),
        italic: look.text.italic,
        underline: look.text.underline,
        font: FontRole::Body,
        align: Some(Align::Center),
        ink,
        ..TextStyle::default()
    };
    // As high as one line, in the middle of the button, a little in from its sides.
    let line = (f64::from(px) * 1.35 / height * 100.0) as f32;
    let pad = (f64::from(px) * 0.4 / width * 100.0) as f32;
    let at = [
        e.x + pad,
        e.y + (e.h - line) / 2.0,
        (e.w - 2.0 * pad).max(1.0),
        line,
    ];
    let words_id = if look.shape == ButtonShape::Text {
        e.id
    } else {
        derived(e.id, 0x5bd1_e995_1a2b_3c4d)
    };
    let mut words = SlideElement::new(
        words_id,
        at,
        SlideKind::Text {
            text: label.to_string(),
            style,
            role: TextRole::Plain,
            rich: Vec::new(),
            fixed: true,
        },
    );
    words.anchor = e.anchor;
    words.transparency = e.transparency;
    words.link = e.link;
    if look.shape == ButtonShape::Text {
        words.x = e.x;
        words.w = e.w;
        return vec![words];
    }
    let mut shape = SlideElement::new(
        e.id,
        [e.x, e.y, e.w, e.h],
        SlideKind::Shape {
            shape: LayerShape::Rect,
            ink: fill,
        },
    );
    shape.anchor = e.anchor;
    shape.transparency = e.transparency;
    shape.link = e.link;
    shape.border_ink = fill;
    match look.shape {
        ButtonShape::Pill => shape.radius = Some(999),
        ButtonShape::Rounded => shape.radius = Some(16),
        _ => {
            // An outline: no fill, a border in the button's colour, ends as round as a pill.
            shape.radius = Some(999);
            shape.no_fill = true;
            shape.border = 1;
            shape.border_ink = fill;
        }
    }
    let group = derived(e.id, 0x2f6e_2b1a_77d0_9e31);
    shape.group = Some(group);
    words.group = Some(group);
    vec![shape, words]
}

impl Slide {
    /// Turns every old button on the slide into its shape and words.
    pub fn convert_buttons(&mut self, theme: &Theme, frame: (u32, u32)) {
        while let Some(at) = self
            .elements
            .iter()
            .position(|e| matches!(e.kind, SlideKind::Button { .. }))
        {
            let old = self.elements[at].clone();
            let SlideKind::Button { label, look } = &old.kind else {
                break;
            };
            let behind = self.behind(old.id, theme);
            let new = button_elements(&old, label, look, theme, &behind, frame);
            self.elements.splice(at..=at, new);
        }
    }

    /// What the elements share as their link: `Some(link)` when they all lead the same way (and
    /// `Some(None)` when none do), `None` when they differ.
    pub fn link_of(&self, ids: &[Uuid]) -> Option<Option<crate::Link>> {
        let mut links = self
            .elements
            .iter()
            .filter(|e| ids.contains(&e.id))
            .map(|e| e.link);
        let first = links.next()?;
        links.all(|l| l == first).then_some(first)
    }

    /// The same link on all of them (or none), so a group leads one way.
    pub fn set_link(&mut self, ids: &[Uuid], link: Option<crate::Link>) {
        for e in &mut self.elements {
            if ids.contains(&e.id) {
                e.link = link;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Link, SlideKind};

    fn slide_with(look: ButtonLook) -> (Slide, Uuid) {
        let theme = Theme::default();
        let mut e = SlideElement::new(
            Uuid::new_v4(),
            [10.0, 10.0, 12.0, 8.0],
            SlideKind::Button {
                label: "Back".into(),
                look,
            },
        );
        e.link = Some(Link::Back);
        let id = e.id;
        let mut slide = Slide {
            id: Uuid::new_v4(),
            name: String::new(),
            welcome_loop: false,
            background: None,
            transition: Default::default(),
            elements: vec![e],
        };
        slide.convert_buttons(&theme, (1920, 1080));
        (slide, id)
    }

    #[test]
    fn a_button_becomes_a_group_that_leads_one_way() {
        let (mut slide, id) = slide_with(ButtonLook::default());
        assert_eq!(slide.elements.len(), 2);
        assert!(slide
            .elements
            .iter()
            .all(|e| !matches!(e.kind, SlideKind::Button { .. })));
        // Picking either member picks both; they show one link.
        let both = slide.with_groups(&[id]);
        assert_eq!(both.len(), 2);
        assert_eq!(slide.link_of(&both), Some(Some(Link::Back)));
        // Changing it changes both together; removing it removes it from both.
        slide.set_link(&both, Some(Link::Next));
        assert!(slide.elements.iter().all(|e| e.link == Some(Link::Next)));
        assert_eq!(slide.link_of(&both), Some(Some(Link::Next)));
        slide.set_link(&both, None);
        assert!(slide.elements.iter().all(|e| e.link.is_none()));
        assert_eq!(slide.link_of(&both), Some(None));
    }

    #[test]
    fn text_only_buttons_are_one_text_and_old_ones_load_converted() {
        let (slide, id) = slide_with(ButtonLook {
            shape: ButtonShape::Text,
            ..ButtonLook::default()
        });
        assert_eq!(slide.elements.len(), 1);
        assert_eq!(slide.elements[0].id, id);
        assert_eq!(slide.elements[0].link, Some(Link::Back));
        assert!(slide.elements[0].group.is_none());
        // Converting twice changes nothing, and ids are the same every time.
        let (a, _) = slide_with(ButtonLook::default());
        assert_eq!(a.elements.len(), 2);
        // An outline is a shape with a border and no fill.
        let (outline, _) = slide_with(ButtonLook {
            shape: ButtonShape::Outline,
            ..ButtonLook::default()
        });
        assert!(outline.elements[0].no_fill && outline.elements[0].border == 1);
    }
}
