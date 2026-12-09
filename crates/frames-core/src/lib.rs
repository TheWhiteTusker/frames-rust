//! Content model shared by the API, editor and player. No I/O; builds for native and WASM.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const SCHEMA_VERSION: u32 = 1;
pub const MIN_SIDE: u32 = 200;
pub const MAX_SIDE: u32 = 7680;

mod brand;
mod buttons;
pub use buttons::*;
mod builtin;
mod card_text;
mod cases;
mod deck;
mod deck_cards;
mod deck_edit;
mod deck_slider;
mod welcome;
pub use cases::*;
pub use deck::*;
pub use deck_cards::*;
pub use deck_edit::*;
pub use deck_slider::*;
pub use welcome::{Welcome, WelcomeDesign, GUESTS_MAX, GUEST_MAX, HEADLINE_MAX, WELCOME_LINE_MAX};
mod design;
mod layer;
pub use layer::*;
mod richedit;
pub use richedit::*;
mod richtext;
pub use richtext::*;
mod scale;
pub use scale::*;
mod map;
pub use map::{MapPin, MapView};
mod table;
mod touch;
pub use table::{Block, Borders, Cell, Table, MAX_TRACKS};
pub use touch::*;
mod timeline;
pub use brand::*;
pub use builtin::*;
pub use design::*;
pub use timeline::*;

pub type MediaId = Uuid;
pub type ItemId = Uuid;
pub type FilterId = Uuid;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Interaction {
    #[default]
    Touch,
    AutoPlay,
    Remote,
}

/// The attachment kinds an interactive frame's items can carry. Only decides which attachment
/// buttons the editor shows; an item that already has an attachment keeps it either way.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(default)]
pub struct Extras {
    pub map: bool,
    pub video: bool,
    pub touchpoints: bool,
}

impl Interaction {
    /// The value stored in the `frames.interaction` column.
    pub fn as_str(self) -> &'static str {
        match self {
            Interaction::Touch => "touch",
            Interaction::AutoPlay => "auto_play",
            Interaction::Remote => "remote",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FrameKind {
    Interactive,
    Design,
}

impl FrameKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FrameKind::Interactive => "interactive",
            FrameKind::Design => "design",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MainType {
    Timeline,
    Showcase,
}

impl MainType {
    pub fn as_str(self) -> &'static str {
        match self {
            MainType::Timeline => "timeline",
            MainType::Showcase => "showcase",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Theme {
    pub background: String,
    pub surface: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub accent_text: String,
    pub heading_font: String,
    pub body_font: String,
    pub radius: u32,
    /// Colours for consecutive timeline items; empty means take them from the brand palette.
    pub sequence: Vec<String>,
    pub heading_weight: u16,
    pub body_weight: u16,
    pub type_scale: TypeScale,
    /// The base spacing unit, in px at a 1080 px tall frame.
    pub spacing: u32,
    pub border_width: u32,
    /// The theme's logo, when its brand has one.
    pub logo: Option<MediaId>,
    /// The brand's palette, which item colours are taken from.
    pub palette: Vec<String>,
    /// The brand's name, for words that name it (a welcome screen's headline).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub brand_name: String,
    /// Every card and marker takes one neutral fill. Set by `item_theme`, never stored.
    #[serde(skip)]
    pub plain_items: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            background: "#101418".into(),
            surface: "#1b2128".into(),
            text: "#f4f6f8".into(),
            muted: "#9aa5b1".into(),
            accent: "#4da3ff".into(),
            accent_text: "#08121c".into(),
            heading_font: "Arimo".into(),
            body_font: "Arimo".into(),
            radius: 8,
            sequence: Vec::new(),
            heading_weight: 700,
            body_weight: 400,
            type_scale: TypeScale::default(),
            spacing: 8,
            border_width: 0,
            logo: None,
            palette: Vec::new(),
            brand_name: String::new(),
            plain_items: false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct IdleLoop {
    pub slides: Vec<MediaRef>,
    pub prompt: String,
    pub timeout_secs: u32,
    /// No welcome loop: the screen starts, and rests, on the main view.
    pub off: bool,
    /// Placed freely on the welcome screen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer: Vec<LayerItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MediaRef {
    pub id: MediaId,
    /// The name shown under it on an item's details screen.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Quarter turns clockwise, in degrees: 0, 90, 180 or 270.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotate: u16,
    /// A large line over a welcome-loop slide.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub headline: String,
    /// The short description under it.
    #[serde(default)]
    pub caption: String,
    /// For a video: sound that plays with it, in place of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_over: Option<MediaId>,
    /// Set when this entry is a map; `id` is then the picture of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<MapView>,
}

fn is_zero(n: &u16) -> bool {
    *n == 0
}

/// Longest title and description an attachment takes.
pub const TITLE_MAX: usize = 40;
pub const DESCRIPTION_MAX: usize = 120;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Filter {
    pub id: FilterId,
    pub label: String,
    pub color: String,
}

pub const RELATED_MAX: usize = 3;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Fact {
    pub label: String,
    pub value: String,
}

/// How a showcase is laid out. Switching never touches the sections.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ShowcaseStyle {
    #[default]
    Grid,
    Carousel,
    Strips,
    Wheel,
    Folders,
}

impl ShowcaseStyle {
    /// The styles a showcase can be given.
    pub const ALL: [ShowcaseStyle; 4] = [
        ShowcaseStyle::Grid,
        ShowcaseStyle::Carousel,
        ShowcaseStyle::Strips,
        ShowcaseStyle::Folders,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ShowcaseStyle::Grid => "Grid",
            ShowcaseStyle::Carousel => "Carousel",
            ShowcaseStyle::Strips => "Strips",
            ShowcaseStyle::Wheel => "Wheel",
            ShowcaseStyle::Folders => "Folders",
        }
    }
}

/// The wheel is not a showcase style any more (it is kept for case studies, to come): content saved
/// with it loads as a carousel.
fn not_wheel<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ShowcaseStyle, D::Error> {
    Ok(match ShowcaseStyle::deserialize(d)? {
        ShowcaseStyle::Wheel => ShowcaseStyle::Carousel,
        style => style,
    })
}

/// Keeps a line of the right-hand text that starts like a point from being read as one.
const NOT_A_POINT: char = '\u{2060}';

fn starts_like_a_point(line: &str) -> bool {
    line.trim_start().starts_with(['•', '-'])
}

/// A folder's body as (points on the left, one a line; words on the right). Lines starting with
/// "•" or "-" are the points, so one body serves both and older content needs no change.
pub fn split_body(body: &str) -> (String, String) {
    let mut points = Vec::new();
    let mut rest = Vec::new();
    for line in body.split('\n').filter(|_| !body.is_empty()) {
        if starts_like_a_point(line) {
            let point =
                &line.trim_start()[line.trim_start().chars().next().map_or(0, char::len_utf8)..];
            points.push(point.strip_prefix(' ').unwrap_or(point));
        } else {
            rest.push(line.strip_prefix(NOT_A_POINT).unwrap_or(line));
        }
    }
    // The empty line between the two belongs to neither.
    if !points.is_empty() && rest.len() > 1 && rest[0].is_empty() {
        rest.remove(0);
    }
    (points.join("\n"), rest.join("\n"))
}

/// The body those two make.
pub fn join_body(points: &str, words: &str) -> String {
    let mut lines: Vec<String> = points
        .split('\n')
        .filter(|_| !points.is_empty())
        .map(|p| format!("• {p}"))
        .collect();
    if !words.is_empty() {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.extend(words.split('\n').map(|l| {
            if starts_like_a_point(l) {
                format!("{NOT_A_POINT}{l}")
            } else {
                l.to_string()
            }
        }));
    }
    lines.join("\n")
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct ShowcaseLook {
    #[serde(deserialize_with = "not_wheel")]
    pub style: ShowcaseStyle,
    /// The wheel curves in from the right instead of the left (landscape screens).
    pub wheel_right: bool,
    /// Never tilt or give depth to the wheel's cards.
    pub flat_wheel: bool,
    /// Products, case studies or a feedback wall.
    pub kind: ShowKind,
}

/// Which part of a picture stays in view where a style fills its space with it (Strips).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PictureFocus {
    Left,
    #[default]
    Centre,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default, remote = "Self")]
pub struct Detail {
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub media: Vec<MediaRef>,
    pub attachments: Vec<Attachment>,
    /// Label and value pairs, such as Client or Year.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Fact>,
    /// A web page, shown on screens as a QR code with `link_caption` beside it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub link_caption: String,
    /// Up to [`RELATED_MAX`] other sections of the same showcase.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub related: Vec<ItemId>,
    /// Placed freely on the item's details screen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layer: Vec<LayerItem>,
    /// Case studies only.
    #[serde(skip_serializing_if = "CaseStudy::is_empty")]
    pub case: CaseStudy,
    /// Feedback walls only; the title is the person's name.
    #[serde(skip_serializing_if = "Feedback::is_empty")]
    pub said: Feedback,
}

impl Serialize for Detail {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Detail::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Detail {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut detail = Detail::deserialize(d)?;
        detail.convert_touchpoints();
        Ok(detail)
    }
}

impl Detail {
    /// Old "Touchpoints" attachments become touchpoints on the section's screen. Their picture
    /// joins the section's pictures, and each one stays at its place on it.
    fn convert_touchpoints(&mut self) {
        let (old, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.attachments)
            .into_iter()
            .partition(|a| matches!(a, Attachment::Touchpoints { .. }));
        self.attachments = kept;
        for a in old {
            let Attachment::Touchpoints { image, points, .. } = a else {
                continue;
            };
            let image = image.filter(|i| !i.is_nil());
            if let Some(id) = image {
                if !points.is_empty() && !self.media.iter().any(|m| m.id == id) {
                    self.media.push(MediaRef {
                        id,
                        title: String::new(),
                        rotate: 0,
                        headline: String::new(),
                        caption: String::new(),
                        voice_over: None,
                        map: None,
                    });
                }
            }
            for p in points {
                let order = touch::touches(&self.layer).count() as u32 + 1;
                let (x, y) = (p.at.x.clamp(0.0, 100.0), p.at.y.clamp(0.0, 100.0));
                let mut t = Touch {
                    label: p.title,
                    style: TouchStyle::Numbered,
                    order,
                    pin: image.map(|id| TouchPin {
                        to: format!("pic:{id}"),
                        x: x / 100.0,
                        y: y / 100.0,
                    }),
                    body: p.body,
                    ..Touch::default()
                };
                t.clamp();
                let mut item = LayerItem::new(LayerKind::Touch(Box::new(t)));
                (item.x, item.y) = (x, y);
                self.layer.push(item);
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(remote = "Self")]
pub struct TimelineEvent {
    pub id: ItemId,
    pub year: i32,
    #[serde(default)]
    pub date_label: String,
    /// The label is exactly what `date_label` says, even when that is nothing. Content saved
    /// before this showed the year for an empty one, and is converted on load.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub custom_label: bool,
    #[serde(default)]
    pub filter: Option<FilterId>,
    /// What the item shows inside its shape on the timeline.
    #[serde(default)]
    pub marker: Marker,
    /// A short description shown on the timeline itself (the detail panel has the long body).
    #[serde(default)]
    pub text: String,
    /// Which of the item colours this item has. Given once, so it stays with the item when
    /// items are moved or others are added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<u32>,
    #[serde(default)]
    pub detail: Detail,
}

impl Serialize for TimelineEvent {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        TimelineEvent::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for TimelineEvent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let mut event = TimelineEvent::deserialize(d)?;
        event.date_label = event.label();
        event.custom_label = true;
        Ok(event)
    }
}

impl TimelineEvent {
    /// The label as it is shown.
    pub fn label(&self) -> String {
        if self.date_label.is_empty() && !self.custom_label {
            self.year.to_string()
        } else {
            self.date_label.clone()
        }
    }
}

/// Where item colours come from. New frames use `Single`; a frame saved without the field keeps
/// `Palette`, so it looks as it did.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ItemColors {
    #[default]
    Palette,
    Accent,
    Tints,
    /// One neutral fill for every item; the accent only for emphasis.
    Single,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ShowcaseItem {
    pub id: ItemId,
    /// The short line on its card.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(default)]
    pub picture_focus: PictureFocus,
    /// How far a card picture that is not among the detail pictures is turned, in degrees.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cover_rotate: u16,
    /// Filters it is in besides `filter`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_filters: Vec<FilterId>,
    #[serde(default)]
    pub cover: Option<MediaId>,
    #[serde(default)]
    pub filter: Option<FilterId>,
    #[serde(default)]
    pub detail: Detail,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MapMode {
    #[default]
    Pins,
    Journey,
    Regions,
}

/// Position as 0..=100 percent of the image.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Pin {
    pub at: Point,
    #[serde(default)]
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Region {
    pub points: Vec<Point>,
    #[serde(default)]
    pub label: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Chapter {
    pub title: String,
    pub video: MediaId,
    #[serde(default)]
    pub voice_over: Option<MediaId>,
    #[serde(default)]
    pub transcript: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Touchpoint {
    pub at: Point,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Attachment {
    Map {
        #[serde(default)]
        image: Option<MediaId>,
        #[serde(default)]
        mode: MapMode,
        #[serde(default)]
        pins: Vec<Pin>,
        #[serde(default)]
        regions: Vec<Region>,
    },
    Video {
        #[serde(default)]
        chapters: Vec<Chapter>,
        #[serde(default)]
        auto_advance: bool,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        description: String,
    },
    Touchpoints {
        #[serde(default)]
        image: Option<MediaId>,
        #[serde(default)]
        points: Vec<Touchpoint>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        title: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        description: String,
    },
}

impl Attachment {
    /// Title and description; the old map attachment has none.
    pub fn words(&self) -> (&str, &str) {
        match self {
            Attachment::Video {
                title, description, ..
            }
            | Attachment::Touchpoints {
                title, description, ..
            } => (title, description),
            Attachment::Map { .. } => ("", ""),
        }
    }

    pub fn words_mut(&mut self) -> Option<(&mut String, &mut String)> {
        match self {
            Attachment::Video {
                title, description, ..
            }
            | Attachment::Touchpoints {
                title, description, ..
            } => Some((title, description)),
            Attachment::Map { .. } => None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MainView {
    Timeline {
        #[serde(default)]
        layout: TimelineLayout,
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default)]
        events: Vec<TimelineEvent>,
    },
    Showcase {
        #[serde(default)]
        filters: Vec<Filter>,
        #[serde(default)]
        items: Vec<ShowcaseItem>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InteractiveFrame {
    #[serde(default = "default_version")]
    pub schema_version: u32,
    /// The heading on screen; empty shows the frame's name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub heading: String,
    /// A line under the heading; empty shows nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub subtitle: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub interaction: Interaction,
    /// Auto-play opens each item's details in turn; off, it only shows the main view.
    #[serde(default = "yes")]
    pub autoplay_show_details: bool,
    /// Which attachment buttons items show in the editor; can be switched on later.
    #[serde(default)]
    pub extras: Extras,
    #[serde(default)]
    pub theme: Theme,
    #[serde(default)]
    pub item_colors: ItemColors,
    #[serde(default)]
    pub idle: IdleLoop,
    pub main: MainView,
    /// How a showcase is drawn; a timeline ignores it.
    #[serde(default)]
    pub showcase: ShowcaseLook,
    /// A feedback wall's speed and QR code; nothing else uses it.
    #[serde(default)]
    pub wall: FeedbackWall,
    /// A welcome screen's design and words; nothing else uses it.
    #[serde(default)]
    pub welcome: Welcome,
    /// Placed freely on the main screen (timeline or showcase).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer: Vec<LayerItem>,
    /// Size, bold and italic typed text was given, by field ("heading", "{item}.title").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub text_styles: BTreeMap<String, TextStyle>,
    /// The slides made in the new editor. Where there are some, screens show them; the fields above
    /// stay as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deck: Option<Box<Deck>>,
}

/// Filters on timelines and showcases are hidden for now; what frames hold is kept.
pub const SHOW_FILTERS: bool = false;

/// The welcome loop (the idle screen) is hidden for now; what frames hold is kept.
pub const SHOW_WELCOME_LOOP: bool = false;

fn yes() -> bool {
    true
}

fn default_version() -> u32 {
    SCHEMA_VERSION
}

fn clamp_point(p: &mut Point) {
    p.x = p.x.clamp(0.0, 100.0);
    p.y = p.y.clamp(0.0, 100.0);
}

impl InteractiveFrame {
    /// An empty frame of the given main type.
    pub fn new(main_type: MainType, width: u32, height: u32, theme: Theme) -> Self {
        let main = match main_type {
            MainType::Timeline => MainView::Timeline {
                layout: TimelineLayout::default(),
                filters: vec![],
                events: vec![],
            },
            MainType::Showcase => MainView::Showcase {
                filters: vec![],
                items: vec![],
            },
        };
        let mut frame = Self {
            deck: None,
            schema_version: SCHEMA_VERSION,
            heading: String::new(),
            subtitle: String::new(),
            width,
            height,
            interaction: Interaction::default(),
            autoplay_show_details: true,
            extras: Extras::default(),
            theme,
            item_colors: ItemColors::Single,
            idle: IdleLoop::default(),
            main,
            showcase: ShowcaseLook::default(),
            wall: FeedbackWall::default(),
            welcome: Welcome::default(),
            layer: Vec::new(),
            text_styles: BTreeMap::new(),
        };
        frame.validate();
        frame
    }

    pub fn main_type(&self) -> MainType {
        match self.main {
            MainView::Timeline { .. } => MainType::Timeline,
            MainView::Showcase { .. } => MainType::Showcase,
        }
    }

    /// Give each timeline item that has no colour yet the next one, in the current order.
    pub fn assign_colours(&mut self) {
        if let MainView::Timeline { events, .. } = &mut self.main {
            let mut next = events
                .iter()
                .filter_map(|e| e.colour)
                .max()
                .map_or(0, |c| c.saturating_add(1));
            for e in events.iter_mut().filter(|e| e.colour.is_none()) {
                e.colour = Some(next);
                next = next.saturating_add(1);
            }
        }
    }

    /// The theme the main view is drawn with: its item colours follow the frame's choice.
    pub fn item_theme(&self) -> Theme {
        let mut theme = self.theme.clone();
        match self.item_colors {
            ItemColors::Palette => {}
            ItemColors::Accent => theme.sequence = vec![theme.accent.clone()],
            ItemColors::Tints => theme.sequence = theme.accent_tints(),
            ItemColors::Single => {
                theme.sequence = vec![theme.accent.clone()];
                theme.plain_items = true;
            }
        }
        theme
    }

    /// Clamp values into their valid ranges (replaces Nex's `normalize…` functions).
    pub fn validate(&mut self) {
        self.schema_version = SCHEMA_VERSION;
        self.width = self.width.clamp(MIN_SIDE, MAX_SIDE);
        self.height = self.height.clamp(MIN_SIDE, MAX_SIDE);
        if self.idle.timeout_secs == 0 {
            self.idle.timeout_secs = 60;
        }
        self.assign_colours();
        self.wall.clamp();
        self.welcome.clamp();
        // A welcome screen is one screen: no loop before it, and six guests at most.
        if self.showcase.kind == ShowKind::Welcome {
            self.idle.off = true;
            if let MainView::Showcase { items, .. } = &mut self.main {
                items.truncate(GUESTS_MAX);
                for i in items {
                    if let Some((end, _)) = i.detail.title.char_indices().nth(GUEST_MAX) {
                        i.detail.title.truncate(end);
                    }
                }
            }
        }
        let details: Vec<&mut Detail> = match &mut self.main {
            MainView::Timeline { events, .. } => events.iter_mut().map(|e| &mut e.detail).collect(),
            MainView::Showcase { items, .. } => items.iter_mut().map(|i| &mut i.detail).collect(),
        };
        self.layer.iter_mut().for_each(LayerItem::clamp);
        self.idle.layer.iter_mut().for_each(LayerItem::clamp);
        for d in details {
            d.layer.iter_mut().for_each(LayerItem::clamp);
            d.related.truncate(RELATED_MAX);
            d.case.clamp();
            d.said.clamp();
            d.media
                .iter_mut()
                .filter_map(|m| m.map.as_mut())
                .for_each(MapView::clamp);
            for a in &mut d.attachments {
                match a {
                    Attachment::Map { pins, regions, .. } => {
                        pins.iter_mut().for_each(|p| clamp_point(&mut p.at));
                        regions
                            .iter_mut()
                            .flat_map(|r| r.points.iter_mut())
                            .for_each(clamp_point);
                    }
                    Attachment::Touchpoints { points, .. } => {
                        points.iter_mut().for_each(|p| clamp_point(&mut p.at));
                    }
                    Attachment::Video { .. } => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_touchpoint_attachments_become_touchpoints_on_the_section() {
        let image = "00000000-0000-0000-0000-000000000009";
        let old = serde_json::json!({"title": "T", "attachments": [
            {"kind": "touchpoints", "image": image, "points": [
                {"at": {"x": 25.0, "y": 75.0}, "title": "Door", "body": "Way in"},
                {"at": {"x": 50.0, "y": 10.0}}]}]});
        let d: Detail = serde_json::from_value(old).unwrap();
        assert!(d.attachments.is_empty());
        assert_eq!(d.media.len(), 1);
        let t: Vec<&Touch> = touch::touches(&d.layer).collect();
        assert_eq!((t.len(), t[0].order, t[1].order), (2, 1, 2));
        assert_eq!(t[0].label, "Door");
        assert_eq!(t[0].body, "Way in");
        let pin = t[0].pin.as_ref().unwrap();
        assert_eq!(
            (pin.to.as_str(), pin.x, pin.y),
            (&*format!("pic:{image}"), 0.25, 0.75)
        );
        // Saved in the new form, it loads the same and is not converted twice.
        let again: Detail = serde_json::from_value(serde_json::to_value(&d).unwrap()).unwrap();
        assert_eq!((again.layer.len(), again.media.len()), (2, 1));
        assert_eq!(touch::touches(&again.layer).next(), Some(t[0]));
    }

    #[test]
    fn a_folder_body_splits_into_points_and_words_and_back() {
        let old = "• Booths\n- Pavilions\n\nWe build them.";
        assert_eq!(
            split_body(old),
            ("Booths\nPavilions".into(), "We build them.".into())
        );
        // What is typed comes back as it was, also half typed.
        for (points, words) in [
            ("", ""),
            ("a\n", ""),
            ("a", "x\n"),
            ("", "- not a point"),
            ("a", "\ny"),
        ] {
            let body = join_body(points, words);
            assert_eq!(split_body(&body), (points.into(), words.into()), "{body:?}");
        }
    }

    #[test]
    fn a_wheel_showcase_loads_as_a_carousel() {
        let look: ShowcaseLook = serde_json::from_str(r#"{"style":"wheel"}"#).unwrap();
        assert_eq!(look.style, ShowcaseStyle::Carousel);
    }

    #[test]
    fn validate_clamps_size_and_points() {
        let mut f = InteractiveFrame {
            deck: None,
            schema_version: 0,
            heading: String::new(),
            subtitle: String::new(),
            width: 10,
            height: 99999,
            interaction: Interaction::Touch,
            autoplay_show_details: false,
            extras: Extras::default(),
            theme: Theme::default(),
            item_colors: ItemColors::default(),
            idle: IdleLoop::default(),
            showcase: ShowcaseLook::default(),
            wall: FeedbackWall::default(),
            welcome: Welcome::default(),
            main: MainView::Showcase {
                filters: vec![],
                items: vec![ShowcaseItem {
                    text: String::new(),
                    picture_focus: PictureFocus::default(),
                    cover_rotate: 0,
                    more_filters: Vec::new(),
                    id: Uuid::nil(),
                    cover: None,
                    filter: None,
                    detail: Detail {
                        attachments: vec![Attachment::Touchpoints {
                            title: String::new(),
                            description: String::new(),
                            image: None,
                            points: vec![Touchpoint {
                                at: Point { x: 150.0, y: -5.0 },
                                title: String::new(),
                                body: String::new(),
                            }],
                        }],
                        ..Default::default()
                    },
                }],
            },
            layer: Vec::new(),
            text_styles: BTreeMap::new(),
        };
        f.validate();
        assert_eq!((f.width, f.height), (MIN_SIDE, MAX_SIDE));
        assert_eq!(f.idle.timeout_secs, 60);
        let MainView::Showcase { items, .. } = &f.main else {
            panic!("shape changed")
        };
        let Attachment::Touchpoints { points, .. } = &items[0].detail.attachments[0] else {
            panic!("shape changed")
        };
        assert_eq!((points[0].at.x, points[0].at.y), (100.0, 0.0));
    }

    #[test]
    fn old_timelines_load_as_cards_with_year_markers() {
        let json = r#"{"width":1920,"height":1080,"main":{"kind":"timeline","events":[
            {"id":"00000000-0000-0000-0000-000000000001","year":1999,"detail":{"title":"Old"}}]}}"#;
        let f: InteractiveFrame = serde_json::from_str(json).unwrap();
        let MainView::Timeline { layout, events, .. } = &f.main else {
            panic!("shape changed")
        };
        assert_eq!(*layout, TimelineLayout::Cards);
        assert_eq!(events[0].marker, Marker::Year);
        assert_eq!(events[0].text, "");
    }

    #[test]
    fn styles_and_markers_round_trip() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let MainView::Timeline { layout, events, .. } = &mut f.main else {
            panic!("shape changed")
        };
        *layout = TimelineLayout::Honeycomb;
        *events = placeholder_timeline(TimelineLayout::Honeycomb, 3);
        events[1].marker = Marker::Image(Uuid::from_u128(7));
        events[2].marker = Marker::Icon("rocket".into());
        let json = serde_json::to_string(&f).unwrap();
        assert!(json.contains("\"layout\":\"honeycomb\""));
        let back: InteractiveFrame = serde_json::from_str(&json).unwrap();
        let MainView::Timeline { layout, events, .. } = &back.main else {
            panic!("shape changed")
        };
        assert_eq!(*layout, TimelineLayout::Honeycomb);
        assert_eq!(events[1].marker, Marker::Image(Uuid::from_u128(7)));
        assert_eq!(events[2].marker, Marker::Icon("rocket".into()));
    }

    #[test]
    fn missing_fields_get_defaults() {
        let json = r#"{"width":1920,"height":1080,"main":{"kind":"timeline"}}"#;
        let f: InteractiveFrame = serde_json::from_str(json).unwrap();
        assert_eq!(f.schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn frames_saved_before_the_flag_show_details_in_auto_play() {
        let old: InteractiveFrame =
            serde_json::from_str(r#"{"width":1920,"height":1080,"main":{"kind":"timeline"}}"#)
                .unwrap();
        assert!(old.autoplay_show_details);
        let off: InteractiveFrame = serde_json::from_str(
            r#"{"width":1920,"height":1080,"autoplay_show_details":false,"main":{"kind":"showcase"}}"#,
        )
        .unwrap();
        assert!(!off.autoplay_show_details);
    }

    #[test]
    fn new_frames_take_one_colour_and_saved_ones_keep_theirs() {
        let new = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        assert_eq!(new.item_colors, ItemColors::Single);
        assert!(new.item_theme().plain_items);

        // A frame saved before the setting existed has no field for it.
        let mut json = serde_json::to_value(&new).unwrap();
        json.as_object_mut().unwrap().remove("item_colors");
        let old: InteractiveFrame = serde_json::from_value(json).unwrap();
        assert_eq!(old.item_colors, ItemColors::Palette);
        assert!(!old.item_theme().plain_items);
    }

    #[test]
    fn saved_fit_and_focus_settings_are_ignored() {
        let slide = r#"{"id":"00000000-0000-0000-0000-000000000001","focus":"bottom"}"#;
        assert!(serde_json::from_str::<MediaRef>(slide).is_ok());

        let kind = ElementKind::Image {
            media: None,
            radius: 4,
            round: false,
            fill_frame: false,
        };
        let mut old = serde_json::to_value(&kind).unwrap();
        old["fit"] = "cover".into();
        assert_eq!(serde_json::from_value::<ElementKind>(old).unwrap(), kind);

        let mut frame = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        if let MainView::Timeline { events, .. } = &mut frame.main {
            *events = placeholder_timeline(TimelineLayout::Cards, 1);
        }
        let mut old = serde_json::to_value(&frame).unwrap();
        old["main"]["events"][0]["image_fit"] = "cover".into();
        assert!(serde_json::from_value::<InteractiveFrame>(old).is_ok());
    }
}
