//! The new model of an interactive frame: a deck of slides. Smart blocks (a timeline, a showcase)
//! are elements on a slide, and anything can link to another slide. `Deck::from_frame` converts the
//! old model; the content it was made from stays inside it (`original`), so nothing is lost.
//! Positions and sizes are percentages (0 to 100) of the screen.

use crate::{
    contrast_text, CardRuns, FeedbackWall, FontRole, MapView, Paragraph, RoleStyles, Table,
    TextSize, Transition, Welcome,
};
use crate::{
    Attachment, Detail, Filter, FilterId, Ink, InteractiveFrame, ItemColors, LayerItem, LayerKind,
    LayerShape, MainView, Marker, MediaId, MediaRef, PictureFocus, ShowKind, ShowcaseStyle,
    TextStyle, Theme, TimelineLayout, TouchPin,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use uuid::Uuid;

pub const DECK_VERSION: u32 = 2;
const IDLE_SECS: u32 = 60;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Deck {
    pub schema_version: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub item_colors: ItemColors,
    /// No welcome loop, though slides may be marked for one.
    #[serde(default)]
    pub welcome_off: bool,
    /// Back to the start after this long without a touch.
    #[serde(default)]
    pub idle_secs: u32,
    pub slides: Vec<Slide>,
    /// The content this was converted from, kept until the new editor is signed off.
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub original: Value,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Slide {
    pub id: Uuid,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub welcome_loop: bool,
    /// A picture or video behind everything, shown whole over a blurred copy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<MediaId>,
    /// How the slide comes in.
    #[serde(default)]
    pub transition: Transition,
    #[serde(default)]
    pub elements: Vec<SlideElement>,
}

/// Which corner an element keeps its place from when the screen's size changes.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    #[default]
    Free,
    TopLeft,
    TopRight,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    Slide(Uuid),
    /// The slide before or after this one in the list.
    Previous,
    Next,
    /// Where the visitor came from.
    Back,
}

/// The corners of a regular polygon with `sides` sides, as a CSS `polygon()` list in percent of
/// its box, one corner at the top.
pub fn polygon_points(sides: u8) -> String {
    let n = f64::from(sides.clamp(3, 24));
    (0..sides.clamp(3, 24))
        .map(|i| {
            let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * f64::from(i) / n;
            format!(
                "{:.2}% {:.2}%",
                50.0 + 50.0 * a.cos(),
                50.0 + 50.0 * a.sin()
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod polygon_tests {
    use super::*;

    #[test]
    fn a_triangle_has_its_corner_on_top() {
        let p = polygon_points(3);
        assert_eq!(p.split(',').count(), 3);
        assert!(p.starts_with("50.00% 0.00%"));
    }

    #[test]
    fn sides_are_kept_in_range_and_old_shapes_have_none() {
        assert_eq!(polygon_points(1).split(',').count(), 3);
        assert_eq!(polygon_points(200).split(',').count(), 24);
        let e: SlideElement = serde_json::from_str(
            r#"{"id":"00000000-0000-0000-0000-000000000001","x":0,"y":0,"w":1,"h":1,"kind":{"kind":"shape"}}"#,
        )
        .unwrap();
        assert_eq!(e.sides, 0);
    }
}

fn is_zero_u8(n: &u8) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SlideElement {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub anchor: Anchor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    pub kind: SlideKind,
    #[serde(default)]
    pub rotate: u16,
    #[serde(default)]
    pub transparency: u8,
    #[serde(default)]
    pub border: u8,
    #[serde(default)]
    pub border_ink: Ink,
    #[serde(default)]
    pub radius: Option<u16>,
    /// A shape with only its border (and no fill).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_fill: bool,
    /// How a picture's edges are rounded (the picture is still shown whole).
    #[serde(default, skip_serializing_if = "PictureCorners::is_square")]
    pub corners: PictureCorners,
    #[serde(default)]
    pub weight: u8,
    #[serde(default)]
    pub dashed: bool,
    #[serde(default)]
    pub arrows: u8,
    /// A shape drawn as a regular polygon with this many sides (3 or more); 0 is the plain shape.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub sides: u8,
    #[serde(default)]
    pub locked: bool,
    /// Set when its picture is a map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<Box<MapView>>,
    /// Touchpoints on its picture, video or map; their places are on that, not on the screen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<LayerItem>,
    /// Elements with the same group are selected and moved together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<Uuid>,
    /// Set on every item of a group that is a named section (the group's name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

/// The corners of a picture: square (as it always was), rounded, or the brand's roundness.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PictureCorners {
    #[default]
    Square,
    Rounded,
    Brand,
}

impl PictureCorners {
    pub fn is_square(&self) -> bool {
        *self == PictureCorners::Square
    }
}

/// What a piece of text is for; it sets its usual size.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TextRole {
    #[default]
    Plain,
    /// With no words of its own, it shows the frame's name.
    Heading,
    Subtitle,
    Label,
    Title,
    Body,
}

/// The outline of a button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonShape {
    #[default]
    Pill,
    Rounded,
    Outline,
    /// Words only.
    Text,
}

/// How a button looks. `fill` is a brand colour; "Auto" is the accent. The words' colour follows
/// from what they are on, so they can always be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ButtonLook {
    pub fill: Ink,
    pub shape: ButtonShape,
    pub size: TextSize,
    /// The words' own style: a size in pixels, bold, italic and underline. Colour, alignment and
    /// lists are not used on a button.
    #[serde(skip_serializing_if = "TextStyle::is_plain")]
    pub text: TextStyle,
}

/// A button's colours on a slide.
#[derive(Clone, Debug, PartialEq)]
pub struct ButtonPaint {
    pub fill: Option<String>,
    pub words: String,
    pub border: Option<String>,
}

impl ButtonLook {
    pub fn paint(&self, theme: &Theme, behind: &str) -> ButtonPaint {
        let colour = theme.ink(self.fill).unwrap_or(&theme.accent).to_string();
        // On what is behind: the chosen colour where it can be read, else a readable one.
        let ink = if self.fill == Ink::Auto {
            Ink::Accent
        } else {
            self.fill
        };
        match self.shape {
            ButtonShape::Pill | ButtonShape::Rounded => ButtonPaint {
                words: contrast_text(&colour),
                fill: Some(colour),
                border: None,
            },
            ButtonShape::Outline => ButtonPaint {
                fill: None,
                words: theme.text_ink(ink, behind),
                border: Some(colour),
            },
            ButtonShape::Text => ButtonPaint {
                fill: None,
                words: theme.text_ink(ink, behind),
                border: None,
            },
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SlideKind {
    Text {
        #[serde(default)]
        text: String,
        #[serde(default)]
        style: TextStyle,
        #[serde(default)]
        role: TextRole,
        /// Paragraphs with styles inside them. Empty: the plain `text`, a paragraph per line.
        /// When set, `text` is kept as the same words without the styles.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        rich: Vec<Paragraph>,
        /// Width stays as set and the words wrap; the height grows if they need room. Text boxes
        /// made before this are drawn only as big as their words.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fixed: bool,
    },
    Image {
        #[serde(default)]
        media: Option<MediaId>,
    },
    Logo,
    Shape {
        #[serde(default)]
        shape: LayerShape,
        #[serde(default)]
        ink: Ink,
    },
    Button {
        #[serde(default)]
        label: String,
        #[serde(default)]
        look: ButtonLook,
    },
    Qr {
        #[serde(default)]
        address: String,
        #[serde(default)]
        caption: String,
    },
    Table(Box<Table>),
    Icon {
        #[serde(default)]
        icon: String,
        #[serde(default)]
        ink: Ink,
    },
    /// Pictures, videos and maps, shown one at a time.
    Slider {
        #[serde(default)]
        media: Vec<SliderItem>,
    },
    Block(Box<SmartBlock>),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SliderItem {
    #[serde(flatten)]
    pub media: MediaRef,
    /// Touchpoints on this picture; their `x` and `y` are on the picture.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub touches: Vec<LayerItem>,
    /// Rounded edges, in pixels at 1080 high; 0 is square (as it always was).
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub radius: u16,
    /// Percent see-through, 0 to 100.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub transparency: u8,
}

fn is_zero_u16(n: &u16) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "block", rename_all = "snake_case")]
pub enum BlockView {
    Timeline { layout: TimelineLayout },
    Showcase { style: ShowcaseStyle },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SmartBlock {
    #[serde(flatten)]
    pub view: BlockView,
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub cards: Vec<Card>,
    /// A showcase of products, case studies, feedback or guests. ("kind" is the element's.)
    #[serde(default, rename = "show_kind")]
    pub kind: ShowKind,
    /// The last three draw their own heading, where a product showcase has it on the slide.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub heading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<Box<FeedbackWall>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub welcome: Option<Box<Welcome>>,
    #[serde(default)]
    pub wheel_right: bool,
    #[serde(default)]
    pub flat_wheel: bool,
    /// Styles of a kind of text on every card of this block (all the titles), by field name. A
    /// card's own `styles` come over them. Empty: the template's look.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub role_styles: RoleStyles,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Card {
    pub id: Uuid,
    /// A timeline's step or year.
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub cover: Option<MediaId>,
    #[serde(default)]
    pub rotate: u16,
    /// The picture's rounded edges, in pixels at 1080 high; 0 is square.
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub radius: u16,
    /// The picture's percent see-through, 0 to 100.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub transparency: u8,
    #[serde(default)]
    pub focus: PictureFocus,
    #[serde(default)]
    pub marker: Marker,
    #[serde(default)]
    pub colour: Option<u32>,
    #[serde(default)]
    pub filters: Vec<FilterId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub styles: BTreeMap<String, TextStyle>,
    /// Words of this card styled inside (one bold word), by field name. Empty: drawn plain.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub runs: CardRuns,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
    /// Strips and Folders open in place: what they open to stays on the card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<Box<Detail>>,
}

/// An id made from another, so converting the same content twice gives the same deck.
fn derived(base: Uuid, n: u128) -> Uuid {
    Uuid::from_u128(base.as_u128().rotate_left(17) ^ (0x5de0_u128 << 96) ^ n)
}

impl SlideElement {
    pub fn new(id: Uuid, at: [f32; 4], kind: SlideKind) -> Self {
        Self {
            id,
            x: at[0],
            y: at[1],
            w: at[2],
            h: at[3],
            anchor: Anchor::Free,
            link: None,
            kind,
            rotate: 0,
            transparency: 0,
            border: 0,
            border_ink: Ink::default(),
            radius: None,
            no_fill: false,
            corners: PictureCorners::Square,
            weight: 0,
            dashed: false,
            arrows: 0,
            sides: 0,
            locked: false,
            map: None,
            touches: Vec::new(),
            group: None,
            section: None,
        }
    }

    fn anchored(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    /// A free-hand item of the old model; a touchpoint is not an element any more.
    fn from_layer(item: &LayerItem) -> Option<Self> {
        let kind = match &item.kind {
            LayerKind::Text {
                text,
                style,
                align,
                ink,
            } => SlideKind::Text {
                text: text.clone(),
                style: TextStyle {
                    align: Some(*align),
                    ink: *ink,
                    ..*style
                },
                role: TextRole::Plain,
                rich: Vec::new(),
                fixed: false,
            },
            LayerKind::Image { media } => SlideKind::Image { media: *media },
            LayerKind::Logo => SlideKind::Logo,
            LayerKind::Shape { shape, ink } => SlideKind::Shape {
                shape: *shape,
                ink: *ink,
            },
            LayerKind::Touch(_) => return None,
        };
        let mut e = Self::new(item.id, [item.x, item.y, item.w, item.h], kind);
        e.rotate = item.rotate;
        e.transparency = item.transparency;
        e.border = item.border;
        e.border_ink = item.border_ink;
        e.radius = item.radius;
        e.weight = item.weight;
        e.dashed = item.dashed;
        e.arrows = item.arrows;
        e.locked = item.locked;
        Some(e)
    }
}

/// One section of the old model, before it is a card and maybe a slide.
struct Section<'a> {
    card: Card,
    detail: &'a Detail,
}

fn text(
    id: Uuid,
    at: [f32; 4],
    words: &str,
    role: TextRole,
    styles: &BTreeMap<String, TextStyle>,
    key: &str,
) -> SlideElement {
    let style = styles.get(key).copied().unwrap_or_default();
    SlideElement::new(
        id,
        at,
        SlideKind::Text {
            text: words.to_string(),
            style,
            role,
            rich: Vec::new(),
            fixed: false,
        },
    )
}

fn picture_item(id: MediaId, title: &str, voice_over: Option<MediaId>) -> SliderItem {
    SliderItem {
        media: MediaRef {
            id,
            title: title.to_string(),
            rotate: 0,
            headline: String::new(),
            caption: String::new(),
            voice_over,
            map: None,
        },
        touches: Vec::new(),
        radius: 0,
        transparency: 0,
    }
}

/// A section's pictures, maps and videos as slider items, in the order they were shown.
fn slider_items(d: &Detail, name: &str, notes: &mut Vec<String>) -> Vec<SliderItem> {
    let mut items: Vec<SliderItem> = d
        .media
        .iter()
        .map(|m| SliderItem {
            media: m.clone(),
            touches: Vec::new(),
            radius: 0,
            transparency: 0,
        })
        .collect();
    for a in &d.attachments {
        match a {
            Attachment::Map {
                image,
                pins,
                regions,
                ..
            } => {
                if let Some(id) = image.filter(|i| !i.is_nil()) {
                    items.push(picture_item(id, "", None));
                }
                if !pins.is_empty() || !regions.is_empty() {
                    notes.push(format!(
                        "{name}: the old map's pins and regions are not shown (kept in the original)."
                    ));
                }
            }
            Attachment::Video {
                chapters,
                auto_advance,
                title,
                description,
            } => {
                for (i, c) in chapters.iter().enumerate() {
                    if c.video.is_nil() {
                        continue;
                    }
                    let words = if c.title.is_empty() { title } else { &c.title };
                    let mut item = picture_item(c.video, words, c.voice_over);
                    if i == 0 {
                        item.media.caption = description.clone();
                    }
                    items.push(item);
                }
                if *auto_advance || chapters.iter().any(|c| !c.transcript.is_empty()) {
                    notes.push(format!(
                        "{name}: video transcripts and auto-advance are not shown (kept in the original)."
                    ));
                }
            }
            // Turned into touchpoints when the content loads.
            Attachment::Touchpoints { .. } => {}
        }
    }
    items
}

/// Moves touchpoints onto picture items: the picture one was pinned to, else the first. Those with
/// no picture to go to are listed and left out.
fn place_touches(
    items: &mut [SliderItem],
    layer: &[LayerItem],
    name: &str,
    is_video: &dyn Fn(MediaId) -> bool,
    notes: &mut Vec<String>,
) {
    for item in layer {
        let LayerKind::Touch(t) = &item.kind else {
            continue;
        };
        let takes = |s: &SliderItem| s.media.map.is_none() && !is_video(s.media.id);
        let pinned = t.pin.as_ref().and_then(|p| {
            let id = p.to.strip_prefix("pic:")?.parse::<Uuid>().ok()?;
            let at = items.iter().position(|s| s.media.id == id)?;
            Some((at, p.x * 100.0, p.y * 100.0))
        });
        let found = pinned.or_else(|| {
            let at = items.iter().position(takes)?;
            Some((at, 50.0, 50.0))
        });
        let label = if t.label.is_empty() {
            "unnamed"
        } else {
            &t.label
        };
        let Some((at, x, y)) = found else {
            notes.push(format!(
                "{name}: touchpoint \"{label}\" has no picture to sit on and is left out."
            ));
            continue;
        };
        if pinned.is_none() {
            notes.push(format!(
                "{name}: touchpoint \"{label}\" moved to the middle of the first picture."
            ));
        }
        let mut moved = item.clone();
        (moved.x, moved.y) = (x, y);
        if let LayerKind::Touch(t) = &mut moved.kind {
            t.pin = Some(TouchPin {
                to: format!("pic:{}", items[at].media.id),
                x: x / 100.0,
                y: y / 100.0,
            });
        }
        items[at].touches.push(moved);
    }
}

impl Deck {
    /// One empty slide: the start of a frame designed from scratch.
    pub fn blank(width: u32, height: u32, theme: Theme) -> Deck {
        Deck {
            schema_version: DECK_VERSION,
            width,
            height,
            theme,
            item_colors: ItemColors::default(),
            welcome_off: false,
            idle_secs: IDLE_SECS,
            slides: vec![Slide {
                id: Uuid::new_v4(),
                name: "Slide 1".into(),
                welcome_loop: false,
                background: None,
                transition: Default::default(),
                elements: Vec::new(),
            }],
            original: Value::Null,
        }
    }

    /// The old content as a deck, with a list of what could not be carried over. `original` is the
    /// content as it was stored.
    pub fn from_frame(
        f: &InteractiveFrame,
        original: Value,
        is_video: &dyn Fn(MediaId) -> bool,
    ) -> Result<(Deck, Vec<String>), &'static str> {
        // A timeline is always of products.
        let kind = match f.main {
            MainView::Showcase { .. } => f.showcase.kind,
            MainView::Timeline { .. } => ShowKind::Products,
        };
        let own = kind != ShowKind::Products;
        let mut notes = Vec::new();
        let styles = &f.text_styles;
        let portrait = f.height > f.width;
        let logo = f.theme.logo.is_some();

        let (view, filters, sections): (BlockView, &Vec<Filter>, Vec<Section>) = match &f.main {
            MainView::Timeline {
                layout,
                filters,
                events,
            } => {
                let sections = events
                    .iter()
                    .enumerate()
                    .map(|(ix, e)| Section {
                        card: Card {
                            id: e.id,
                            label: e.label(),
                            title: e.detail.title.clone(),
                            // The plain cards style shows the subtitle where it has no short text.
                            text: if e.text.is_empty() && *layout == TimelineLayout::Cards {
                                e.detail.subtitle.clone()
                            } else {
                                e.text.clone()
                            },
                            cover: e.detail.media.first().map(|m| m.id),
                            rotate: e.detail.media.first().map_or(0, |m| m.rotate),
                            radius: 0,
                            transparency: 0,
                            focus: PictureFocus::default(),
                            marker: e.marker.clone(),
                            colour: Some(e.colour.unwrap_or(ix as u32)),
                            filters: e.filter.into_iter().collect(),
                            styles: BTreeMap::new(),
                            runs: BTreeMap::new(),
                            link: None,
                            open: None,
                        },
                        detail: &e.detail,
                    })
                    .collect();
                (BlockView::Timeline { layout: *layout }, filters, sections)
            }
            MainView::Showcase { filters, items } => {
                let sections = items
                    .iter()
                    .map(|i| Section {
                        card: Card {
                            id: i.id,
                            label: String::new(),
                            title: i.detail.title.clone(),
                            text: i.text.clone(),
                            // Without a picture of its own, a card takes the section's first.
                            cover: i.cover.or_else(|| i.detail.media.first().map(|m| m.id)),
                            rotate: i.cover_rotate,
                            radius: 0,
                            transparency: 0,
                            focus: i.picture_focus,
                            marker: Marker::default(),
                            colour: None,
                            filters: i.filter.into_iter().chain(i.more_filters.clone()).collect(),
                            styles: BTreeMap::new(),
                            runs: BTreeMap::new(),
                            link: None,
                            open: None,
                        },
                        detail: &i.detail,
                    })
                    .collect();
                (
                    BlockView::Showcase {
                        style: f.showcase.style,
                    },
                    filters,
                    sections,
                )
            }
        };
        let in_place = own
            || matches!(
                view,
                BlockView::Showcase {
                    style: ShowcaseStyle::Strips | ShowcaseStyle::Folders
                }
            );

        let main_id = derived(Uuid::nil(), 1);
        let mut cards = Vec::new();
        let mut section_slides = Vec::new();
        for (n, Section { mut card, detail }) in sections.into_iter().enumerate() {
            let name = if detail.title.is_empty() {
                format!("Section {}", n + 1)
            } else {
                detail.title.clone()
            };
            let key = |field: &str| format!("{}.{field}", card.id);
            card.styles = ["year", "title", "text"]
                .into_iter()
                .filter_map(|field| Some((field.to_string(), *styles.get(&key(field))?)))
                .collect();
            if in_place {
                if own
                    && detail
                        .layer
                        .iter()
                        .any(|l| matches!(l.kind, LayerKind::Touch(_)))
                {
                    notes.push(format!(
                        "{name}: touchpoints are left out (kept in the original)."
                    ));
                }
                card.open = Some(Box::new(detail.clone()));
                cards.push(card);
                continue;
            }
            let slide_id = derived(card.id, 1);
            card.link = Some(Link::Slide(slide_id));
            let eid = |n: u128| derived(card.id, 10 + n);

            let mut items = slider_items(detail, &name, &mut notes);
            place_touches(&mut items, &detail.layer, &name, is_video, &mut notes);

            // Where the old screen had them: words left and pictures right, or pictures on top.
            let (tag, title, sub, body, extra, slider) = if portrait {
                (
                    [5.0, 57.0, 90.0, 3.0],
                    [5.0, 60.0, 90.0, 7.0],
                    [5.0, 67.0, 90.0, 4.0],
                    [5.0, 72.0, 90.0, 17.0],
                    [5.0, 90.0, 90.0, 8.0],
                    [5.0, 12.0, 90.0, 43.0],
                )
            } else {
                (
                    [3.75, 15.0, 40.5, 4.0],
                    [3.75, 19.5, 40.5, 11.0],
                    [3.75, 31.0, 40.5, 5.0],
                    [3.75, 38.0, 40.5, 40.0],
                    [3.75, 80.0, 40.5, 15.0],
                    [47.6, 15.0, 48.65, 80.0],
                )
            };
            let mut back = SlideElement::new(
                eid(0),
                // The button fills its box: lower on a tall screen, to keep its shape.
                if portrait {
                    [3.75, 4.0, 18.0, 4.0]
                } else {
                    [3.75, 4.0, 9.0, 7.0]
                },
                SlideKind::Button {
                    label: "Back".into(),
                    look: ButtonLook::default(),
                },
            )
            .anchored(Anchor::TopLeft);
            back.link = Some(Link::Back);
            let mut elements = vec![back];
            if logo {
                elements.push(
                    SlideElement::new(eid(1), [82.25, 4.0, 14.0, 7.0], SlideKind::Logo)
                        .anchored(Anchor::TopRight),
                );
            }
            if !card.label.is_empty() {
                elements.push(text(
                    eid(2),
                    tag,
                    &card.label,
                    TextRole::Label,
                    styles,
                    &key("year"),
                ));
            }
            elements.push(text(
                eid(3),
                title,
                &detail.title,
                TextRole::Title,
                styles,
                &key("title"),
            ));
            if !detail.subtitle.is_empty() {
                elements.push(text(
                    eid(4),
                    sub,
                    &detail.subtitle,
                    TextRole::Subtitle,
                    styles,
                    &key("subtitle"),
                ));
            }
            if !detail.body.is_empty() {
                elements.push(text(
                    eid(5),
                    body,
                    &detail.body,
                    TextRole::Body,
                    styles,
                    &key("body"),
                ));
            }
            let facts: Vec<String> = detail
                .facts
                .iter()
                .filter(|x| !x.label.is_empty() || !x.value.is_empty())
                .map(|x| format!("{}: {}", x.label, x.value))
                .collect();
            let [ex, ey, ew, eh] = extra;
            let code = !detail.link.trim().is_empty();
            if !facts.is_empty() {
                let w = if code { ew * 0.6 } else { ew };
                elements.push(text(
                    eid(6),
                    [ex, ey, w, eh],
                    &facts.join("\n"),
                    TextRole::Plain,
                    styles,
                    "",
                ));
            }
            if code {
                elements.push(SlideElement::new(
                    eid(7),
                    [ex + ew * 0.65, ey, ew * 0.35, eh],
                    SlideKind::Qr {
                        address: detail.link.clone(),
                        caption: detail.link_caption.clone(),
                    },
                ));
            }
            if !items.is_empty() {
                elements.push(SlideElement::new(
                    eid(8),
                    slider,
                    SlideKind::Slider { media: items },
                ));
            }
            elements.extend(detail.layer.iter().filter_map(SlideElement::from_layer));
            if !detail.related.is_empty() {
                notes.push(format!(
                    "{name}: \"related\" sections are left out (kept in the original)."
                ));
            }
            section_slides.push(Slide {
                transition: Default::default(),
                id: slide_id,
                name,
                welcome_loop: false,
                background: None,
                elements,
            });
            cards.push(card);
        }

        // The welcome loop: one slide for each picture, or a plain one where it had none.
        let mut slides = Vec::new();
        let count = if f.idle.off {
            f.idle.slides.len()
        } else {
            f.idle.slides.len().max(1)
        };
        for i in 0..count {
            let id = derived(Uuid::nil(), 100 + i as u128);
            let eid = |n: u128| derived(id, n);
            let shown = f.idle.slides.get(i);
            let mut elements = Vec::new();
            let headline = shown.map_or("", |s| s.headline.as_str());
            let caption = shown.map_or("", |s| s.caption.as_str());
            if !headline.is_empty() {
                elements.push(text(
                    eid(1),
                    [8.0, 62.0, 84.0, 12.0],
                    headline,
                    TextRole::Title,
                    styles,
                    &format!("slide{i}.headline"),
                ));
            }
            if !caption.is_empty() {
                elements.push(text(
                    eid(2),
                    [8.0, 75.0, 84.0, 7.0],
                    caption,
                    TextRole::Subtitle,
                    styles,
                    &format!("slide{i}.caption"),
                ));
            }
            if logo {
                elements.push(
                    SlideElement::new(eid(4), [3.75, 4.0, 18.0, 9.0], SlideKind::Logo)
                        .anchored(Anchor::TopLeft),
                );
            }
            {
                let prompt = if f.idle.prompt.trim().is_empty() {
                    "Touch to explore"
                } else {
                    &f.idle.prompt
                };
                elements.push(text(
                    eid(3),
                    [8.0, 88.0, 84.0, 6.0],
                    prompt,
                    TextRole::Label,
                    styles,
                    "prompt",
                ));
            }
            elements.extend(f.idle.layer.iter().filter_map(|l| {
                let mut e = SlideElement::from_layer(l)?;
                e.id = derived(e.id, i as u128);
                Some(e)
            }));
            slides.push(Slide {
                transition: Default::default(),
                id,
                name: format!("Welcome {}", i + 1),
                welcome_loop: true,
                background: shown.map(|s| s.id),
                elements,
            });
        }

        // The main screen. Touchpoints on it go to the section they were pinned to.
        for item in &f.layer {
            let LayerKind::Touch(t) = &item.kind else {
                continue;
            };
            let to = t
                .pin
                .as_ref()
                .and_then(|p| p.to.strip_prefix("item:")?.parse::<Uuid>().ok());
            let slider = to
                .and_then(|id| {
                    let at = derived(id, 1);
                    section_slides.iter_mut().find(|s| s.id == at)
                })
                .and_then(|s| {
                    s.elements.iter_mut().find_map(|e| match &mut e.kind {
                        SlideKind::Slider { media } => Some(media),
                        _ => None,
                    })
                });
            match slider {
                Some(media) => place_touches(
                    media,
                    std::slice::from_ref(item),
                    "Main screen",
                    is_video,
                    &mut notes,
                ),
                None => place_touches(
                    &mut [],
                    std::slice::from_ref(item),
                    "Main screen",
                    is_video,
                    &mut notes,
                ),
            }
        }
        let block = SmartBlock {
            view,
            filters: filters.clone(),
            cards,
            kind,
            heading: if own {
                f.heading.clone()
            } else {
                String::new()
            },
            subtitle: if own {
                f.subtitle.clone()
            } else {
                String::new()
            },
            wall: (kind == ShowKind::Feedback).then(|| Box::new(f.wall.clone())),
            welcome: (kind == ShowKind::Welcome).then(|| Box::new(f.welcome.clone())),
            wheel_right: f.showcase.wheel_right,
            flat_wheel: f.showcase.flat_wheel,
            role_styles: Default::default(),
        };
        let mut elements = vec![SlideElement::new(
            derived(main_id, 1),
            [0.0, 0.0, 100.0, 100.0],
            SlideKind::Block(Box::new(block)),
        )];
        if !own {
            elements.push(
                text(
                    derived(main_id, 2),
                    [3.75, 4.0, 70.0, 8.0],
                    &f.heading,
                    TextRole::Heading,
                    styles,
                    "heading",
                )
                .anchored(Anchor::TopLeft),
            );
        }
        if !own && !f.subtitle.is_empty() {
            elements.push(
                text(
                    derived(main_id, 3),
                    [3.75, 12.0, 70.0, 5.0],
                    &f.subtitle,
                    TextRole::Subtitle,
                    styles,
                    "subtitle",
                )
                .anchored(Anchor::TopLeft),
            );
        }
        if logo && !own {
            elements.push(
                SlideElement::new(
                    derived(main_id, 4),
                    [82.25, 4.0, 14.0, 7.0],
                    SlideKind::Logo,
                )
                .anchored(Anchor::TopRight),
            );
        }
        elements.extend(f.layer.iter().filter_map(SlideElement::from_layer));
        slides.push(Slide {
            transition: Default::default(),
            id: main_id,
            name: "Main".into(),
            welcome_loop: false,
            background: None,
            elements,
        });
        slides.extend(section_slides);

        let mut deck = Deck {
            schema_version: DECK_VERSION,
            width: f.width,
            height: f.height,
            theme: f.theme.clone(),
            item_colors: f.item_colors,
            welcome_off: f.idle.off,
            idle_secs: if f.idle.timeout_secs == 0 {
                IDLE_SECS
            } else {
                f.idle.timeout_secs
            },
            slides,
            original,
        };
        deck.settle_corners();
        Ok((deck, notes))
    }

    /// Logo bottom left and Back bottom right; see `settle`.
    pub fn settle_corners(&mut self) {
        for slide in &mut self.slides {
            slide.elements.iter_mut().for_each(settle);
            slide.elements.iter_mut().for_each(settle_inks);
            slide.convert_buttons(&self.theme, (self.width, self.height));
        }
    }

    /// Where a link leads from the slide at `from`; `came` is where the visitor was before.
    pub fn follow(&self, link: Link, from: usize, came: Option<usize>) -> Option<usize> {
        match link {
            Link::Slide(id) => self.slides.iter().position(|s| s.id == id),
            Link::Previous => from.checked_sub(1),
            Link::Next => (from + 1 < self.slides.len()).then_some(from + 1),
            Link::Back => came,
        }
    }

    /// Welcome-loop slides stay at the top. Returns where the slide `id` is now.
    fn settle(&mut self, id: Uuid) -> usize {
        self.slides.sort_by_key(|s| !s.welcome_loop);
        self.slides.iter().position(|s| s.id == id).unwrap_or(0)
    }

    /// An empty slide after the one at `at`.
    pub fn add_slide(&mut self, at: usize) -> usize {
        let id = Uuid::new_v4();
        let welcome_loop = self.slides.get(at).is_some_and(|s| s.welcome_loop);
        let slide = Slide {
            transition: Default::default(),
            id,
            name: "New slide".into(),
            welcome_loop,
            background: None,
            elements: Vec::new(),
        };
        self.slides.insert((at + 1).min(self.slides.len()), slide);
        self.settle(id)
    }

    /// A copy right after it, with ids of its own. Its links still lead where they led.
    pub fn duplicate_slide(&mut self, at: usize) -> usize {
        let Some(mut copy) = self.slides.get(at).cloned() else {
            return at;
        };
        copy.id = Uuid::new_v4();
        for e in &mut copy.elements {
            e.id = Uuid::new_v4();
            if let SlideKind::Block(block) = &mut e.kind {
                for card in &mut block.cards {
                    card.id = Uuid::new_v4();
                }
            }
        }
        let id = copy.id;
        self.slides.insert(at + 1, copy);
        self.settle(id)
    }

    /// The last slide that is not part of the welcome loop cannot go.
    pub fn can_delete(&self, at: usize) -> bool {
        self.slides.get(at).is_some_and(|s| {
            s.welcome_loop || self.slides.iter().filter(|s| !s.welcome_loop).count() > 1
        })
    }

    /// Removes a slide and every link to it. Returns the slide to show next.
    pub fn delete_slide(&mut self, at: usize) -> usize {
        if !self.can_delete(at) {
            return at;
        }
        let gone = Some(Link::Slide(self.slides.remove(at).id));
        for e in self.slides.iter_mut().flat_map(|s| &mut s.elements) {
            if e.link == gone {
                e.link = None;
            }
            if let SlideKind::Block(block) = &mut e.kind {
                for card in &mut block.cards {
                    if card.link == gone {
                        card.link = None;
                    }
                }
            }
        }
        at.min(self.slides.len().saturating_sub(1))
    }

    /// Moves a slide to another's place; dropped into the other group, it joins it.
    pub fn move_slide(&mut self, from: usize, to: usize) -> usize {
        if from == to || from >= self.slides.len() || to >= self.slides.len() {
            return from;
        }
        let welcome_loop = self.slides[to].welcome_loop;
        // Never leaves the frame with only welcome slides.
        if welcome_loop && !self.can_delete(from) {
            return from;
        }
        let mut slide = self.slides.remove(from);
        slide.welcome_loop = welcome_loop;
        let id = slide.id;
        self.slides.insert(to, slide);
        self.settle(id)
    }

    /// Into or out of the welcome loop.
    pub fn set_welcome(&mut self, at: usize, welcome: bool) -> usize {
        if welcome && !self.can_delete(at) {
            return at;
        }
        let Some(slide) = self.slides.get_mut(at) else {
            return at;
        };
        slide.welcome_loop = welcome;
        let id = slide.id;
        self.settle(id)
    }

    /// The slides that a card leads to; the slide list sets them in.
    pub fn card_targets(&self) -> std::collections::HashSet<Uuid> {
        self.slides
            .iter()
            .flat_map(|s| &s.elements)
            .filter_map(|e| match &e.kind {
                SlideKind::Block(block) => Some(&block.cards),
                _ => None,
            })
            .flatten()
            .filter_map(|c| match c.link {
                Some(Link::Slide(id)) => Some(id),
                _ => None,
            })
            .collect()
    }

    /// The first slide that is not part of the welcome loop.
    pub fn start(&self) -> usize {
        self.slides
            .iter()
            .position(|s| !s.welcome_loop)
            .unwrap_or(0)
    }
}

/// "Auto" is only for the colour of text. Anywhere else what drew as Auto is now what it drew
/// (the brand's accent; a text's font follows its role), so it looks the same and can be changed
/// like any other.
pub fn settle_inks(e: &mut SlideElement) {
    let SlideElement {
        kind, border_ink, ..
    } = e;
    let fix = |ink: &mut Ink| {
        if *ink == Ink::Auto {
            *ink = Ink::Accent;
        }
    };
    match kind {
        SlideKind::Shape { ink, .. } => {
            fix(ink);
            fix(border_ink);
        }
        SlideKind::Button { look, .. } => fix(&mut look.fill),
        SlideKind::Icon { ink, .. } => fix(ink),
        SlideKind::Text { style, role, .. } if style.font == FontRole::Auto => {
            style.font = if matches!(role, TextRole::Heading | TextRole::Title) {
                FontRole::Heading
            } else {
                FontRole::Body
            };
        }
        _ => {}
    }
}

/// Moves the logo to the bottom left, Back to the bottom right, and a section's words and
/// pictures up into the room they leave. Only what still starts where it was first put is
/// moved, so running this again, or on a slide arranged by hand, changes nothing.
pub(crate) fn settle(e: &mut SlideElement) {
    let near = |a: f32, b: f32| (a - b).abs() < 0.05;
    let (x, y) = (e.x, e.y);
    let at = |ox: f32, oy: f32| near(x, ox) && near(y, oy);
    match &e.kind {
        SlideKind::Logo if at(82.25, 4.0) || at(3.75, 4.0) => {
            (e.x, e.y, e.anchor) = (3.75, 98.0 - e.h, Anchor::Free);
        }
        SlideKind::Button { .. } if e.link == Some(Link::Back) && at(3.75, 4.0) => {
            (e.x, e.y, e.anchor) = (96.25 - e.w, 98.0 - e.h, Anchor::Free);
        }
        SlideKind::Text { .. } => {
            // Landscape, then portrait: where each line was, and where it is now.
            let moves = [
                (3.75, 15.0, 5.0),
                (3.75, 19.5, 9.5),
                (3.75, 31.0, 21.0),
                (3.75, 38.0, 28.0),
                (3.75, 80.0, 70.0),
                (5.0, 57.0, 48.0),
                (5.0, 60.0, 51.0),
                (5.0, 67.0, 58.0),
                (5.0, 72.0, 63.0),
                (5.0, 90.0, 81.0),
            ];
            if let Some(&(_, _, to)) = moves.iter().find(|&&(ox, oy, _)| at(ox, oy)) {
                e.y = to;
            }
        }
        SlideKind::Slider { .. } if at(47.6, 15.0) => {
            e.y = 5.0;
            if near(e.h, 80.0) {
                e.h = 84.0;
            }
        }
        SlideKind::Slider { .. } if at(5.0, 12.0) => e.y = 3.0,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin_templates;

    fn convert(content: Value) -> Option<(Deck, Vec<String>)> {
        let f: InteractiveFrame = serde_json::from_value(content.clone()).ok()?;
        Deck::from_frame(&f, content, &|_| false).ok()
    }

    fn block(deck: &Deck) -> &SmartBlock {
        deck.slides
            .iter()
            .flat_map(|s| &s.elements)
            .find_map(|e| match &e.kind {
                SlideKind::Block(b) => Some(b.as_ref()),
                _ => None,
            })
            .expect("a smart block")
    }

    #[test]
    fn slides_can_be_added_moved_and_deleted() {
        let content = serde_json::json!({
            "width": 1920, "height": 1080,
            "main": { "kind": "timeline", "events": [
                { "id": Uuid::from_u128(1), "year": 2020 }
            ]}
        });
        let (mut deck, _) = convert(content).unwrap();
        // Welcome, main, section.
        let section = deck.slides[2].id;
        assert!(deck.card_targets().contains(&section));
        // The only other slides: the main one cannot join the welcome loop once alone.
        assert_eq!(deck.add_slide(1), 2);
        assert_eq!(deck.duplicate_slide(2), 3);
        assert_ne!(deck.slides[2].id, deck.slides[3].id);
        // A slide moved to the top joins the welcome loop and stays there.
        assert_eq!(deck.move_slide(3, 0), 0);
        assert!(deck.slides[0].welcome_loop);
        assert_eq!(deck.set_welcome(0, false), 1);
        // Deleting a section takes the card's link with it.
        let at = deck.slides.iter().position(|s| s.id == section).unwrap();
        deck.delete_slide(at);
        assert_eq!(block(&deck).cards[0].link, None);
        while deck.can_delete(deck.slides.len() - 1) {
            deck.delete_slide(deck.slides.len() - 1);
        }
        assert_eq!(deck.slides.iter().filter(|s| !s.welcome_loop).count(), 1);
    }

    #[test]
    fn built_in_templates_come_linked_and_load_again() {
        let media = |_: &str| Some(Uuid::from_u128(7));
        let mut done = 0;
        for t in builtin_templates(&Theme::default(), &media) {
            let content = serde_json::to_value(&t.content).unwrap();
            let Some((deck, _)) = convert(content.clone()) else {
                continue;
            };
            done += 1;
            for card in &block(&deck).cards {
                match (card.link, &card.open) {
                    (Some(link), None) => assert!(deck.follow(link, 0, None).is_some()),
                    (None, Some(_)) => {}
                    other => panic!("{}: {other:?}", t.name),
                }
            }
            let (again, _) = convert(content).unwrap();
            let saved = serde_json::to_value(&deck).unwrap();
            assert_eq!(saved, serde_json::to_value(&again).unwrap(), "{}", t.name);
            let loaded: Deck = serde_json::from_value(saved.clone()).unwrap();
            assert_eq!(serde_json::to_value(&loaded).unwrap(), saved, "{}", t.name);
        }
        assert!(done >= 10, "only {done} converted");
    }

    #[test]
    fn a_section_becomes_a_linked_slide_and_keeps_its_content() {
        let (item, picture, video) = (Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3));
        let content = serde_json::json!({
            "width": 1920, "height": 1080,
            "main": { "kind": "timeline", "events": [{
                "id": item, "year": 2020,
                "detail": {
                    "title": "Start", "body": "Words",
                    "facts": [{ "label": "Client", "value": "Acme" }],
                    "media": [{ "id": picture }],
                    "attachments": [{ "kind": "video", "chapters": [
                        { "title": "Tour", "video": video, "transcript": "Hello" }
                    ]}],
                    "layer": [{ "id": Uuid::from_u128(4), "x": 20.0, "y": 30.0, "w": 0.0, "h": 0.0,
                        "kind": { "kind": "touch", "label": "Door" } }]
                }
            }]}
        });
        let (deck, notes) = convert(content.clone()).unwrap();
        assert_eq!(deck.original, content);
        // A welcome slide, the main slide and the section's.
        assert_eq!(deck.slides.len(), 3);
        assert_eq!(deck.start(), 1);
        let Some(Link::Slide(to)) = block(&deck).cards[0].link else {
            panic!("no link");
        };
        let slide = deck.slides.iter().find(|s| s.id == to).unwrap();
        let back = slide.elements.iter().find(|e| e.link == Some(Link::Back));
        let back = back.unwrap();
        assert!(back.x > 50.0 && back.y > 80.0, "Back is bottom right");
        let mut again = deck.clone();
        again.settle_corners();
        assert_eq!(format!("{:?}", again.slides), format!("{:?}", deck.slides));
        let slider = slide
            .elements
            .iter()
            .find_map(|e| match &e.kind {
                SlideKind::Slider { media } => Some(media),
                _ => None,
            })
            .unwrap();
        let ids: Vec<_> = slider.iter().map(|s| s.media.id).collect();
        assert_eq!(ids, [picture, video]);
        assert_eq!(slider[0].touches.len(), 1);
        assert_eq!(notes.len(), 2, "{notes:?}");
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;

    #[test]
    fn a_button_saved_before_styles_still_loads_and_stays_readable() {
        let old: SlideKind = serde_json::from_str(r#"{"kind":"button","label":"Back"}"#).unwrap();
        let SlideKind::Button { look, .. } = old else {
            panic!("not a button");
        };
        assert_eq!(look, ButtonLook::default());
        let theme = Theme::default();
        for shape in [ButtonShape::Pill, ButtonShape::Outline, ButtonShape::Text] {
            let paint = ButtonLook { shape, ..look }.paint(&theme, &theme.background);
            let on = paint.fill.unwrap_or_else(|| theme.background.clone());
            assert!(crate::contrast_ratio(&paint.words, &on).unwrap() >= 4.5);
        }
    }
    #[test]
    fn old_see_through_and_auto_colours_load_and_look_the_same() {
        let old = r##"{"id":"00000000-0000-0000-0000-000000000001","x":10,"y":10,"w":20,"h":20,
            "transparency":25,"kind":{"kind":"shape","shape":"rect"}}"##;
        let mut shape: SlideElement = serde_json::from_str(old).unwrap();
        // Auto was what it saved as: it drew the brand's accent.
        assert!(matches!(
            shape.kind,
            SlideKind::Shape { ink: Ink::Auto, .. }
        ));
        assert_eq!(shape.border_ink, Ink::Auto);
        let theme = Theme::default();
        let drawn_before = theme.ink(Ink::Auto).unwrap_or(&theme.accent).to_string();
        settle_inks(&mut shape);
        match &shape.kind {
            SlideKind::Shape { ink, .. } => {
                assert_eq!(*ink, Ink::Accent);
                assert_eq!(theme.ink(*ink), Some(drawn_before.as_str()));
            }
            _ => panic!("a shape"),
        }
        assert_eq!(shape.border_ink, Ink::Accent);
        // Its see-through value is a percent already: nothing to map.
        assert_eq!(shape.transparency, 25);
        // And a second pass changes nothing.
        let once = serde_json::to_string(&shape).unwrap();
        settle_inks(&mut shape);
        assert_eq!(once, serde_json::to_string(&shape).unwrap());
        // A button and an icon on Auto become the accent too.
        let mut button = SlideElement::new(
            Uuid::new_v4(),
            [0.0, 0.0, 10.0, 5.0],
            SlideKind::Button {
                label: "Go".into(),
                look: ButtonLook::default(),
            },
        );
        settle_inks(&mut button);
        assert!(matches!(button.kind, SlideKind::Button { look, .. } if look.fill == Ink::Accent));
    }

    #[test]
    fn old_auto_fonts_and_pictures_load_as_they_looked() {
        let theme = Theme::default();
        let text = |role| SlideKind::Text {
            text: "Hi".into(),
            style: TextStyle::default(),
            role,
            rich: Vec::new(),
            fixed: false,
        };
        let mut heading = SlideElement::new(Uuid::new_v4(), [0.0; 4], text(TextRole::Heading));
        let mut plain = SlideElement::new(Uuid::new_v4(), [0.0; 4], text(TextRole::Plain));
        settle_inks(&mut heading);
        settle_inks(&mut plain);
        let font = |e: &SlideElement| match &e.kind {
            SlideKind::Text { style, .. } => style.font,
            _ => FontRole::Auto,
        };
        assert_eq!(font(&heading), FontRole::Heading);
        assert_eq!(font(&plain), FontRole::Body);
        // Text colour stays Auto, and Auto still reads on a dark and a light background.
        assert_eq!(
            theme.picked_ink(Ink::Auto, "#000000"),
            contrast_text("#000000")
        );
        assert_eq!(
            theme.picked_ink(Ink::Auto, "#ffffff"),
            contrast_text("#ffffff")
        );
        // A picture saved before corners existed is square.
        let old = r##"{"id":"00000000-0000-0000-0000-000000000001","x":1.0,"y":1.0,"w":5.0,"h":5.0,"kind":{"kind":"image","media":null}}"##;
        let e: SlideElement = serde_json::from_str(old).unwrap();
        assert_eq!(e.corners, PictureCorners::Square);
        assert!(!serde_json::to_string(&e).unwrap().contains("corners"));
    }
}
