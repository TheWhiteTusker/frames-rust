//! Changes to a frame's content that the editor makes: finding items, adding, removing, moving.

use frames_core::{
    number_steps, step_number, Attachment, Chapter, Detail, Filter, InteractiveFrame, LayerItem,
    LayerKind, MainView, Marker, Pin, Point, ShowcaseItem, TextStyle, TimelineEvent, Touchpoint,
};
use frames_render::{Field, NodePath};
use uuid::Uuid;

// ---- Typing on the canvas ----

/// The content with `text` typed into one field. Always applied to the content as it was when typing
/// began, so it comes out the same however many keystrokes it took.
pub fn typed(
    before: &InteractiveFrame,
    path: NodePath,
    text: &str,
    style: TextStyle,
) -> InteractiveFrame {
    let mut f = before.clone();
    match path {
        NodePath::Layer(id) => change_layer(&mut f, id, |l| {
            if let LayerKind::Text {
                text: t, style: s, ..
            } = &mut l.kind
            {
                *t = text.to_string();
                *s = style;
            }
        }),
        NodePath::Subtitle => f.subtitle = text.to_string(),
        // Without a heading of its own the frame shows its name there, which is not content.
        NodePath::Heading if !before.heading.is_empty() => f.heading = text.to_string(),
        NodePath::ItemField(id, Field::Year) => set_year_text(&mut f, id, text),
        NodePath::ItemField(id, Field::Text) => set_text(&mut f, id, text),
        NodePath::ItemField(id, field) => {
            if let Some(d) = detail_mut(&mut f, id) {
                match field {
                    Field::Title => d.title = text.to_string(),
                    Field::Subtitle => d.subtitle = text.to_string(),
                    Field::Body => d.body = text.to_string(),
                    Field::Year | Field::Text => {}
                }
            }
        }
        _ => {}
    }
    if let Some(key) = path.style_key() {
        if before.text_styles.get(&key).copied().unwrap_or_default() != style {
            set_text_style(&mut f, key, style);
        }
    }
    f
}

/// Whether two versions of the content are the same.
pub fn same(a: &InteractiveFrame, b: &InteractiveFrame) -> bool {
    serde_json::to_value(a).ok() == serde_json::to_value(b).ok()
}

/// A welcome screen's sections are its guests.
pub fn is_welcome(f: &InteractiveFrame) -> bool {
    f.showcase.kind == frames_core::ShowKind::Welcome
}

/// No more guests fit on a welcome screen.
pub fn guests_full(f: &InteractiveFrame) -> bool {
    is_welcome(f) && items(f).len() >= frames_core::GUESTS_MAX
}

pub fn items(f: &InteractiveFrame) -> Vec<(Uuid, String)> {
    let title = |d: &Detail| {
        if d.title.trim().is_empty() {
            if is_welcome(f) { "Guest" } else { "Untitled" }.to_string()
        } else {
            d.title.clone()
        }
    };
    match &f.main {
        MainView::Timeline { events, .. } => events
            .iter()
            .map(|e| {
                let when = if e.date_label.is_empty() {
                    e.year.to_string()
                } else {
                    e.date_label.clone()
                };
                (e.id, format!("{when} · {}", title(&e.detail)))
            })
            .collect(),
        MainView::Showcase { items, .. } => {
            items.iter().map(|i| (i.id, title(&i.detail))).collect()
        }
    }
}

pub fn detail_mut(f: &mut InteractiveFrame, id: Uuid) -> Option<&mut Detail> {
    match &mut f.main {
        MainView::Timeline { events, .. } => events
            .iter_mut()
            .find(|e| e.id == id)
            .map(|e| &mut e.detail),
        MainView::Showcase { items, .. } => {
            items.iter_mut().find(|i| i.id == id).map(|i| &mut i.detail)
        }
    }
}

pub fn detail(f: &InteractiveFrame, id: Uuid) -> Option<&Detail> {
    match &f.main {
        MainView::Timeline { events, .. } => events.iter().find(|e| e.id == id).map(|e| &e.detail),
        MainView::Showcase { items, .. } => items.iter().find(|i| i.id == id).map(|i| &i.detail),
    }
}

pub fn filters(f: &InteractiveFrame) -> &Vec<Filter> {
    match &f.main {
        MainView::Timeline { filters, .. } | MainView::Showcase { filters, .. } => filters,
    }
}

pub fn filters_mut(f: &mut InteractiveFrame) -> &mut Vec<Filter> {
    match &mut f.main {
        MainView::Timeline { filters, .. } | MainView::Showcase { filters, .. } => filters,
    }
}

fn is_stepped(f: &InteractiveFrame) -> bool {
    let MainView::Timeline { events, .. } = &f.main else {
        return false;
    };
    // Steps carry a number; their years are only 1, 2, 3, which no date would be.
    events.iter().any(|e| step_number(&e.date_label).is_some())
        || (!events.is_empty() && events.iter().all(|e| e.year.abs() < 100))
}

/// On a timeline of steps, number them in order. Labels of the author's own are left as they are.
fn renumber(f: &mut InteractiveFrame, stepped: bool) {
    if let MainView::Timeline { events, .. } = &mut f.main {
        if stepped {
            number_steps(events);
        }
    }
}

/// Whether an item's label is the author's own, and whether the others are numbered steps.
pub fn label_state(f: &InteractiveFrame, id: Uuid) -> (bool, bool) {
    let custom = matches!(&f.main, MainView::Timeline { events, .. }
        if events.iter().any(|e| e.id == id && e.has_custom_label()));
    (custom, is_stepped(f))
}

/// Give an item back its automatic label: its step number, or its year.
pub fn use_automatic_label(f: &mut InteractiveFrame, id: Uuid) {
    let stepped = is_stepped(f);
    if let MainView::Timeline { events, .. } = &mut f.main {
        if let Some(e) = events.iter_mut().find(|e| e.id == id) {
            e.custom_label = false;
            e.date_label.clear();
        }
    }
    renumber(f, stepped);
}

pub fn add_item(f: &mut InteractiveFrame) -> Uuid {
    if guests_full(f) {
        return Uuid::nil();
    }
    let id = Uuid::new_v4();
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            let year = events.iter().map(|e| e.year).max().map_or(2000, |y| y + 1);
            events.push(TimelineEvent {
                id,
                year,
                date_label: String::new(),
                custom_label: false,
                filter: None,
                marker: Marker::default(),
                text: String::new(),
                colour: None,
                detail: Detail::default(),
            });
        }
        MainView::Showcase { items, .. } => items.push(ShowcaseItem {
            text: String::new(),
            picture_focus: Default::default(),
            cover_rotate: 0,
            more_filters: Vec::new(),
            id,
            cover: None,
            filter: None,
            detail: Detail::default(),
        }),
    }
    f.assign_colours();
    renumber(f, stepped);
    id
}

/// A new item at `index` (clamped). On a timeline its year follows the card before it.
pub fn insert_item(f: &mut InteractiveFrame, index: usize) -> Uuid {
    if guests_full(f) {
        return Uuid::nil();
    }
    let id = Uuid::new_v4();
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            let at = index.min(events.len());
            let year = match (
                at.checked_sub(1).and_then(|i| events.get(i)),
                events.get(at),
            ) {
                (Some(prev), _) => prev.year + 1,
                (None, Some(next)) => next.year - 1,
                (None, None) => 2000,
            };
            events.insert(
                at,
                TimelineEvent {
                    id,
                    year,
                    date_label: String::new(),
                    custom_label: false,
                    filter: None,
                    marker: Marker::default(),
                    text: String::new(),
                    colour: None,
                    detail: Detail::default(),
                },
            );
        }
        MainView::Showcase { items, .. } => {
            let at = index.min(items.len());
            items.insert(
                at,
                ShowcaseItem {
                    text: String::new(),
                    picture_focus: Default::default(),
                    cover_rotate: 0,
                    more_filters: Vec::new(),
                    id,
                    cover: None,
                    filter: None,
                    detail: Detail::default(),
                },
            );
        }
    }
    f.assign_colours();
    renumber(f, stepped);
    id
}

/// A copy of an item, placed right after it.
pub fn duplicate_item(f: &mut InteractiveFrame, id: Uuid) -> Option<Uuid> {
    if guests_full(f) {
        return None;
    }
    let new_id = Uuid::new_v4();
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            let at = events.iter().position(|e| e.id == id)?;
            let mut copy = events[at].clone();
            copy.id = new_id;
            copy.colour = None;
            events.insert(at + 1, copy);
        }
        MainView::Showcase { items, .. } => {
            let at = items.iter().position(|e| e.id == id)?;
            let mut copy = items[at].clone();
            copy.id = new_id;
            items.insert(at + 1, copy);
        }
    }
    if let Some(d) = detail_mut(f, new_id) {
        d.layer.iter_mut().for_each(|l| l.id = Uuid::new_v4());
    }
    let styles: Vec<_> = f
        .text_styles
        .iter()
        .filter_map(|(k, v)| {
            let field = k.strip_prefix(&format!("{id}."))?;
            Some((format!("{new_id}.{field}"), *v))
        })
        .collect();
    f.text_styles.extend(styles);
    f.assign_colours();
    renumber(f, stepped);
    Some(new_id)
}

/// What was typed as an item's label. On a timeline of years a whole number is the year; anything
/// else is a label of the author's own. Emptying it goes back to automatic.
pub fn set_year_text(f: &mut InteractiveFrame, id: Uuid, text: &str) {
    let stepped = is_stepped(f);
    let text = text.trim();
    if let MainView::Timeline { events, .. } = &mut f.main {
        let Some(e) = events.iter_mut().find(|e| e.id == id) else {
            return;
        };
        let shown = if e.date_label.is_empty() {
            e.year.to_string()
        } else {
            e.date_label.clone()
        };
        // Leaving the box as it was must not turn an automatic label into a custom one.
        if text == shown {
            return;
        }
        match text.parse::<i32>() {
            _ if text.is_empty() => {
                e.date_label.clear();
                e.custom_label = false;
            }
            Ok(year) if !stepped => {
                e.year = year;
                e.date_label.clear();
                e.custom_label = false;
            }
            _ => {
                e.date_label = text.to_string();
                e.custom_label = true;
            }
        }
    }
    renumber(f, stepped);
}

/// Where a picture goes when picked on the canvas: the card's first picture.
pub fn set_cover(f: &mut InteractiveFrame, id: Uuid, media: Uuid) {
    if let MainView::Showcase { items, .. } = &mut f.main {
        if let Some(i) = items.iter_mut().find(|i| i.id == id) {
            i.cover = Some(media);
            i.cover_rotate = 0;
        }
        return;
    }
    if let Some(d) = detail_mut(f, id) {
        match d.media.first_mut().filter(|m| m.map.is_none()) {
            Some(m) => {
                if m.id != media {
                    m.rotate = 0;
                }
                m.id = media;
            }
            None => d.media.insert(
                0,
                frames_core::MediaRef {
                    id: media,
                    headline: String::new(),
                    caption: String::new(),
                    voice_over: None,
                    title: String::new(),
                    rotate: 0,
                    map: None,
                },
            ),
        }
    }
}

/// The picture on an item's card, when it has one.
pub fn cover(f: &InteractiveFrame, id: Uuid) -> Option<Uuid> {
    match &f.main {
        MainView::Showcase { items, .. } => items.iter().find(|i| i.id == id)?.cover,
        MainView::Timeline { .. } => detail(f, id)?
            .media
            .first()
            .filter(|m| m.map.is_none())
            .map(|m| m.id),
    }
}

/// Turns the card picture `by` degrees clockwise.
pub fn turn_cover(f: &mut InteractiveFrame, id: Uuid, by: u16) {
    let Some(picture) = cover(f, id) else { return };
    if let Some(m) = detail_mut(f, id).and_then(|d| d.media.iter_mut().find(|m| m.id == picture)) {
        m.rotate = (m.rotate + by) % 360;
    } else if let MainView::Showcase { items, .. } = &mut f.main {
        if let Some(i) = items.iter_mut().find(|i| i.id == id) {
            i.cover_rotate = (i.cover_rotate + by) % 360;
        }
    }
}

pub fn remove_cover(f: &mut InteractiveFrame, id: Uuid) {
    if cover(f, id).is_none() {
        return;
    }
    match &mut f.main {
        MainView::Showcase { items, .. } => {
            if let Some(i) = items.iter_mut().find(|i| i.id == id) {
                i.cover = None;
            }
        }
        MainView::Timeline { .. } => {
            if let Some(d) = detail_mut(f, id) {
                d.media.remove(0);
            }
        }
    }
}

// ---- Numbering ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Numbering {
    Steps,
    Years,
    Custom,
}

impl Numbering {
    pub fn label(self) -> &'static str {
        match self {
            Numbering::Steps => "Steps",
            Numbering::Years => "Years",
            Numbering::Custom => "Custom",
        }
    }
}

/// How the timeline's items are labelled now.
pub fn numbering(f: &InteractiveFrame) -> Numbering {
    let MainView::Timeline { events, .. } = &f.main else {
        return Numbering::Years;
    };
    if !events.is_empty() && events.iter().all(|e| e.has_custom_label()) {
        Numbering::Custom
    } else if is_stepped(f) {
        Numbering::Steps
    } else {
        Numbering::Years
    }
}

/// Label every item one way. `Custom` keeps what each shows now as words to type over; `Years`
/// gives items that were only steps the years up to `this_year`.
pub fn set_numbering(f: &mut InteractiveFrame, to: Numbering, this_year: i32) {
    let MainView::Timeline { events, .. } = &mut f.main else {
        return;
    };
    if to == Numbering::Custom {
        for e in events {
            if e.date_label.is_empty() {
                e.date_label = e.year.to_string();
            }
            e.custom_label = true;
        }
        return;
    }
    let only_steps = events.iter().all(|e| e.year.abs() < 100);
    let count = events.len() as i32;
    for (i, e) in events.iter_mut().enumerate() {
        e.custom_label = false;
        e.date_label.clear();
        match to {
            Numbering::Years if only_steps => e.year = this_year - count + 1 + i as i32,
            _ => {}
        }
    }
    if to == Numbering::Steps {
        number_steps(events);
    }
}

// ---- Text styles ----

pub fn set_text_style(f: &mut InteractiveFrame, key: String, style: TextStyle) {
    if style == TextStyle::default() {
        f.text_styles.remove(&key);
    } else {
        f.text_styles.insert(key, style);
    }
}

// ---- Free-hand items ----

/// The screen a free-hand item sits on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenKey {
    Welcome,
    Main,
    Item(Uuid),
}

pub fn layer_mut(f: &mut InteractiveFrame, screen: ScreenKey) -> Option<&mut Vec<LayerItem>> {
    match screen {
        ScreenKey::Welcome => Some(&mut f.idle.layer),
        ScreenKey::Main => Some(&mut f.layer),
        ScreenKey::Item(id) => detail_mut(f, id).map(|d| &mut d.layer),
    }
}

fn screens(f: &InteractiveFrame) -> Vec<ScreenKey> {
    [ScreenKey::Welcome, ScreenKey::Main]
        .into_iter()
        .chain(items(f).into_iter().map(|(id, _)| ScreenKey::Item(id)))
        .collect()
}

/// The list holding a free-hand item, and its place in it.
fn locate(f: &mut InteractiveFrame, id: Uuid) -> Option<(ScreenKey, usize)> {
    screens(f).into_iter().find_map(|s| {
        let at = layer_mut(f, s)?.iter().position(|l| l.id == id)?;
        Some((s, at))
    })
}

pub fn find_layer(f: &InteractiveFrame, id: Uuid) -> Option<&LayerItem> {
    let details = items(f)
        .into_iter()
        .filter_map(|(item, _)| detail(f, item))
        .map(|d| &d.layer);
    [&f.idle.layer, &f.layer]
        .into_iter()
        .chain(details)
        .flatten()
        .find(|l| l.id == id)
}

pub fn change_layer(f: &mut InteractiveFrame, id: Uuid, change: impl FnOnce(&mut LayerItem)) {
    if let Some((s, at)) = locate(f, id) {
        if let Some(item) = layer_mut(f, s).and_then(|l| l.get_mut(at)) {
            change(item);
            item.clamp();
        }
    }
}

pub fn remove_layer(f: &mut InteractiveFrame, id: Uuid) {
    if let Some((s, at)) = locate(f, id) {
        if let Some(list) = layer_mut(f, s) {
            list.remove(at);
        }
    }
}

/// Put an item above (`front`) or below everything else on its screen.
pub fn arrange_layer(f: &mut InteractiveFrame, id: Uuid, front: bool) {
    if let Some((s, at)) = locate(f, id) {
        if let Some(list) = layer_mut(f, s) {
            let item = list.remove(at);
            if front {
                list.push(item);
            } else {
                list.insert(0, item);
            }
        }
    }
}

/// What a touchpoint can be pinned to on its screen: the free items, the sections of the main
/// view, and a section's pictures.
pub fn pin_places(f: &InteractiveFrame, touch: Uuid) -> Vec<(String, String)> {
    let mut f = f.clone();
    let Some((screen, _)) = locate(&mut f, touch) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(list) = layer_mut(&mut f, screen) {
        let mut seen = std::collections::BTreeMap::new();
        for item in list.iter() {
            let name = match &item.kind {
                LayerKind::Text { .. } => "Text",
                LayerKind::Image { .. } => "Picture",
                LayerKind::Logo => "Logo",
                LayerKind::Shape { .. } => "Shape",
                LayerKind::Touch(_) => continue,
            };
            let n = seen.entry(name).or_insert(0);
            *n += 1;
            out.push((format!("layer:{}", item.id), format!("{name} {n}")));
        }
    }
    match screen {
        ScreenKey::Welcome => {}
        ScreenKey::Main => {
            // The road and marker styles have round markers apart from their words.
            let markers = matches!(
                &f.main,
                MainView::Timeline { layout, .. } if *layout != frames_core::TimelineLayout::Cards
            );
            if markers {
                out.extend(
                    items(&f)
                        .into_iter()
                        .map(|(id, name)| (format!("mark:{id}"), format!("Marker: {name}"))),
                );
            }
            out.extend(
                items(&f)
                    .into_iter()
                    .map(|(id, name)| (format!("item:{id}"), format!("Section: {name}"))),
            );
        }
        ScreenKey::Item(id) => {
            if let Some(d) = detail(&f, id) {
                out.extend(d.media.iter().enumerate().map(|(i, m)| {
                    (
                        format!("pic:{}", m.id),
                        format!("Section picture {}", i + 1),
                    )
                }));
            }
        }
    }
    out
}

/// A copy of an item on a screen, a little down and to the right when the original is there too.
pub fn paste_layer(f: &mut InteractiveFrame, screen: ScreenKey, item: &LayerItem) -> Option<Uuid> {
    let list = layer_mut(f, screen)?;
    let mut copy = item.clone();
    copy.id = Uuid::new_v4();
    while list.iter().any(|l| (l.x, l.y) == (copy.x, copy.y)) && copy.y + copy.h < 98.0 {
        copy.x += 2.0;
        copy.y += 2.0;
    }
    if let LayerKind::Touch(t) = &mut copy.kind {
        // The newest on its screen, and beside the one it was copied from.
        t.order = frames_core::touches(list)
            .map(|t| t.order)
            .max()
            .unwrap_or(0)
            + 1;
        if let Some(pin) = t
            .pin
            .as_mut()
            .filter(|_| (copy.x, copy.y) != (item.x, item.y))
        {
            pin.x += 0.08;
            pin.y += 0.08;
        }
    }
    copy.clamp();
    let id = copy.id;
    list.push(copy);
    Some(id)
}

pub fn remove_item(f: &mut InteractiveFrame, id: Uuid) {
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => events.retain(|e| e.id != id),
        MainView::Showcase { items, .. } => items.retain(|i| i.id != id),
    }
    renumber(f, stepped);
}

fn shift<T>(list: &mut [T], from: usize, delta: isize) {
    let to = from as isize + delta;
    if to >= 0 && (to as usize) < list.len() {
        list.swap(from, to as usize);
    }
}

pub fn move_item(f: &mut InteractiveFrame, id: Uuid, delta: isize) {
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            if let Some(i) = events.iter().position(|e| e.id == id) {
                shift(events, i, delta);
            }
        }
        MainView::Showcase { items, .. } => {
            if let Some(i) = items.iter().position(|e| e.id == id) {
                shift(items, i, delta);
            }
        }
    }
    renumber(f, stepped);
}

/// Drag and drop: the item `id` takes the position of the item `onto`.
pub fn move_onto(f: &mut InteractiveFrame, id: Uuid, onto: Uuid) {
    fn reorder<T>(list: &mut Vec<T>, from: usize, to: usize) {
        let moved = list.remove(from);
        list.insert(to, moved);
    }
    let stepped = is_stepped(f);
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            let (a, b) = (
                events.iter().position(|e| e.id == id),
                events.iter().position(|e| e.id == onto),
            );
            if let (Some(a), Some(b)) = (a, b) {
                reorder(events, a, b);
            }
        }
        MainView::Showcase { items, .. } => {
            let (a, b) = (
                items.iter().position(|e| e.id == id),
                items.iter().position(|e| e.id == onto),
            );
            if let (Some(a), Some(b)) = (a, b) {
                reorder(items, a, b);
            }
        }
    }
    renumber(f, stepped);
}

pub fn attachment_name(a: &Attachment) -> &'static str {
    match a {
        Attachment::Map { .. } => "Map",
        Attachment::Video { .. } => "Video",
        Attachment::Touchpoints { .. } => "Touchpoints",
    }
}

pub fn attachment_kind(a: &Attachment) -> &'static str {
    match a {
        Attachment::Map { .. } => "map",
        Attachment::Video { .. } => "video",
        Attachment::Touchpoints { .. } => "touchpoints",
    }
}

pub fn centre() -> Point {
    Point { x: 50.0, y: 50.0 }
}

pub fn new_pin() -> Pin {
    Pin {
        at: centre(),
        label: String::new(),
    }
}

pub fn new_chapter() -> Chapter {
    Chapter {
        title: String::new(),
        video: Uuid::nil(),
        voice_over: None,
        transcript: String::new(),
    }
}

pub fn new_touchpoint() -> Touchpoint {
    Touchpoint {
        at: centre(),
        title: String::new(),
        body: String::new(),
    }
}

fn event_mut(f: &mut InteractiveFrame, id: Uuid) -> Option<&mut TimelineEvent> {
    match &mut f.main {
        MainView::Timeline { events, .. } => events.iter_mut().find(|e| e.id == id),
        MainView::Showcase { .. } => None,
    }
}

pub fn set_marker(f: &mut InteractiveFrame, id: Uuid, marker: Marker) {
    if let Some(e) = event_mut(f, id) {
        e.marker = marker;
    }
}

pub fn set_text(f: &mut InteractiveFrame, id: Uuid, text: &str) {
    if let Some(e) = event_mut(f, id) {
        e.text = text.to_string();
    }
    if let Some(i) = showcase_item_mut(f, id) {
        i.text = text.to_string();
    }
}

pub fn showcase_item(f: &InteractiveFrame, id: Uuid) -> Option<&ShowcaseItem> {
    match &f.main {
        MainView::Showcase { items, .. } => items.iter().find(|i| i.id == id),
        MainView::Timeline { .. } => None,
    }
}

pub fn showcase_item_mut(f: &mut InteractiveFrame, id: Uuid) -> Option<&mut ShowcaseItem> {
    match &mut f.main {
        MainView::Showcase { items, .. } => items.iter_mut().find(|i| i.id == id),
        MainView::Timeline { .. } => None,
    }
}

/// Puts a showcase section in a filter, or takes it out. A section can be in several.
pub fn toggle_filter(item: &mut ShowcaseItem, filter: Uuid) {
    let mut all: Vec<Uuid> = item
        .filter
        .into_iter()
        .chain(item.more_filters.drain(..))
        .collect();
    match all.iter().position(|f| *f == filter) {
        Some(at) => {
            all.remove(at);
        }
        None => all.push(filter),
    }
    let mut all = all.into_iter();
    item.filter = all.next();
    item.more_filters = all.collect();
}

/// The timeline's style. Items, markers and text are untouched, so switching never loses content.
pub fn set_layout(f: &mut InteractiveFrame, layout: frames_core::TimelineLayout) {
    if let MainView::Timeline { layout: l, .. } = &mut f.main {
        *l = layout;
    }
}

/// Remembers both pictures of a replaced map: after an Undo it is the new one that is unused.
/// The same picture again replaces nothing.
pub fn note_replaced(list: &mut Vec<Uuid>, old: Uuid, new: Uuid) {
    if old == new {
        return;
    }
    for id in [old, new] {
        if !list.contains(&id) {
            list.push(id);
        }
    }
}

/// Moves an entry of an item's media to another place in the row.
pub fn move_media(d: &mut Detail, from: usize, to: usize) {
    if from < d.media.len() && to < d.media.len() {
        let moved = d.media.remove(from);
        d.media.insert(to, moved);
    }
}

/// A picture or video added to an item's gallery.
pub fn add_media(f: &mut InteractiveFrame, id: Uuid, media: Uuid) {
    if let Some(d) = detail_mut(f, id) {
        d.media.push(frames_core::MediaRef {
            id: media,
            headline: String::new(),
            caption: String::new(),
            voice_over: None,
            title: String::new(),
            rotate: 0,
            map: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::{MainType, Theme};

    #[test]
    fn words_are_in_the_content_after_every_keystroke() {
        let mut before = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let id = add_item(&mut before);
        let title = NodePath::ItemField(id, Field::Title);
        let plain = TextStyle::default();
        let read = |f: &InteractiveFrame| detail(f, id).map(|d| d.title.clone());
        // Each change is there at once, spaces and all: a redraw now would show the same.
        for so_far in ["N", "New ", "New title"] {
            assert_eq!(
                read(&typed(&before, title, so_far, plain)).as_deref(),
                Some(so_far)
            );
        }
        // Typing back what was there leaves nothing to undo.
        let was = read(&before).unwrap_or_default();
        assert!(same(&typed(&before, title, &was, plain), &before));
        // A year typed digit by digit ends the same as one typed at once.
        let year = NodePath::ItemField(id, Field::Year);
        let _ = typed(&before, year, "2", plain);
        let mut at_once = before.clone();
        set_year_text(&mut at_once, id, "2024");
        assert!(same(&typed(&before, year, "2024", plain), &at_once));
        // The style goes with the words.
        let italic = TextStyle {
            italic: true,
            ..plain
        };
        let styled = typed(&before, title, "A", italic);
        assert_eq!(styled.text_styles.values().next(), Some(&italic));
    }

    #[test]
    fn numbering_switches_between_steps_years_and_words_of_your_own() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let a = add_item(&mut f);
        add_item(&mut f);
        let label = |f: &InteractiveFrame| items(f)[0].1.clone();
        set_numbering(&mut f, Numbering::Steps, 2026);
        assert_eq!(numbering(&f), Numbering::Steps);
        assert!(label(&f).starts_with("Step 1"));
        set_numbering(&mut f, Numbering::Custom, 2026);
        assert_eq!(numbering(&f), Numbering::Custom);
        assert!(label(&f).starts_with("Step 1"));
        set_numbering(&mut f, Numbering::Years, 2026);
        assert_eq!(numbering(&f), Numbering::Years);
        // Real years are left alone.
        set_year_text(&mut f, a, "1999");
        set_numbering(&mut f, Numbering::Years, 2030);
        assert!(label(&f).starts_with("1999"));
    }

    #[test]
    fn free_hand_items_are_found_arranged_and_copied_on_any_screen() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let event = add_item(&mut f);
        let logo = LayerItem::new(LayerKind::Logo);
        let first = paste_layer(&mut f, ScreenKey::Item(event), &logo).unwrap();
        let second = paste_layer(&mut f, ScreenKey::Item(event), &logo).unwrap();
        assert_ne!(first, second);
        let at = |f: &InteractiveFrame, id| find_layer(f, id).map(|l| (l.x, l.y)).unwrap();
        assert_ne!(at(&f, first), at(&f, second));
        arrange_layer(&mut f, second, false);
        assert_eq!(detail(&f, event).unwrap().layer[0].id, second);
        change_layer(&mut f, first, |l| l.x = 500.0);
        assert!(at(&f, first).0 <= 100.0);
        // A duplicated item's copies are its own.
        let copy = duplicate_item(&mut f, event).unwrap();
        assert!(detail(&f, copy)
            .unwrap()
            .layer
            .iter()
            .all(|l| l.id != first && l.id != second));
        remove_layer(&mut f, first);
        assert!(find_layer(&f, first).is_none());
    }

    #[test]
    fn a_card_picture_never_replaces_a_map() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let a = add_item(&mut f);
        let (map, photo) = (Uuid::new_v4(), Uuid::new_v4());
        add_media(&mut f, a, map);
        detail_mut(&mut f, a).unwrap().media[0].map = Some(Default::default());
        assert_eq!(cover(&f, a), None);
        set_cover(&mut f, a, photo);
        assert_eq!(cover(&f, a), Some(photo));
        assert_eq!(detail(&f, a).unwrap().media.len(), 2);
        remove_cover(&mut f, a);
        assert_eq!(detail(&f, a).unwrap().media[0].id, map);
    }

    #[test]
    fn add_move_remove() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let a = add_item(&mut f);
        let b = add_item(&mut f);
        assert_eq!(items(&f).len(), 2);
        move_item(&mut f, b, -1);
        assert_eq!(items(&f)[0].0, b);
        move_item(&mut f, b, -1); // already first: no change
        assert_eq!(items(&f)[0].0, b);
        remove_item(&mut f, a);
        assert_eq!(items(&f).len(), 1);
    }

    #[test]
    fn drag_moves_an_item_onto_another() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let ids: Vec<_> = (0..3).map(|_| add_item(&mut f)).collect();
        move_onto(&mut f, ids[0], ids[2]);
        let order: Vec<_> = items(&f).into_iter().map(|(i, _)| i).collect();
        assert_eq!(order, vec![ids[1], ids[2], ids[0]]);
        move_onto(&mut f, ids[0], ids[1]);
        let order: Vec<_> = items(&f).into_iter().map(|(i, _)| i).collect();
        assert_eq!(order, vec![ids[0], ids[1], ids[2]]);
    }

    #[test]
    fn steps_renumber_on_insert_move_and_delete() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let ids: Vec<_> = (0..3).map(|_| add_item(&mut f)).collect();
        if let MainView::Timeline { events, .. } = &mut f.main {
            events[0].date_label = "Step 1".into();
        }
        let labels = |f: &InteractiveFrame| match &f.main {
            MainView::Timeline { events, .. } => events
                .iter()
                .map(|e| e.date_label.clone())
                .collect::<Vec<_>>(),
            _ => vec![],
        };
        insert_item(&mut f, 1);
        assert_eq!(labels(&f), ["Step 1", "Step 2", "Step 3", "Step 4"]);
        duplicate_item(&mut f, ids[0]);
        assert_eq!(labels(&f)[4], "Step 5");
        set_year_text(&mut f, ids[2], "Launch");
        move_item(&mut f, ids[2], -1);
        remove_item(&mut f, ids[0]);
        assert_eq!(labels(&f), ["Step 1", "Step 2", "Launch", "Step 3"]);
    }

    /// Whatever is done to a timeline of steps, the automatic ones read 1, 2, 3 in order.
    #[test]
    fn automatic_steps_stay_in_order_after_every_edit() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let ids: Vec<_> = (0..5).map(|_| add_item(&mut f)).collect();
        if let MainView::Timeline { events, .. } = &mut f.main {
            for (i, e) in events.iter_mut().enumerate() {
                e.year = i as i32 + 1;
                e.date_label = format!("Step {}", i + 1);
            }
        }
        let check = |f: &InteractiveFrame, what: &str| {
            let MainView::Timeline { events, .. } = &f.main else {
                panic!()
            };
            let auto: Vec<_> = events
                .iter()
                .filter(|e| !e.has_custom_label())
                .map(|e| e.date_label.clone())
                .collect();
            let wanted: Vec<_> = (1..=auto.len()).map(|n| format!("Step {n}")).collect();
            assert_eq!(auto, wanted, "after {what}");
        };
        // A typed label that looks like a step number is still the author's own.
        set_year_text(&mut f, ids[1], "Step 3");
        check(&f, "typing a label");
        assert_eq!(label_state(&f, ids[1]), (true, true));
        // Leaving a box as it was changes nothing.
        set_year_text(&mut f, ids[2], "Step 2");
        assert_eq!(label_state(&f, ids[2]), (false, true));
        move_item(&mut f, ids[3], -1);
        check(&f, "move");
        move_onto(&mut f, ids[4], ids[0]);
        check(&f, "drag");
        insert_item(&mut f, 2);
        check(&f, "insert");
        duplicate_item(&mut f, ids[1]);
        check(&f, "duplicate");
        remove_item(&mut f, ids[0]);
        check(&f, "delete");
        use_automatic_label(&mut f, ids[1]);
        check(&f, "use automatic");
        assert_eq!(label_state(&f, ids[1]), (false, true));
        // And again when saved, whatever order the content arrives in.
        if let MainView::Timeline { events, .. } = &mut f.main {
            events.reverse();
        }
        f.validate();
        check(&f, "save");
    }

    #[test]
    fn insert_duplicate_and_year_text() {
        let mut f = InteractiveFrame::new(MainType::Timeline, 1920, 1080, Theme::default());
        let a = insert_item(&mut f, 0);
        let b = insert_item(&mut f, 5);
        let mid = insert_item(&mut f, 1);
        let order: Vec<_> = items(&f).into_iter().map(|(i, _)| i).collect();
        assert_eq!(order, vec![a, mid, b]);
        let years: Vec<_> = match &f.main {
            MainView::Timeline { events, .. } => events.iter().map(|e| e.year).collect(),
            _ => vec![],
        };
        assert_eq!(years, vec![2000, 2001, 2001]);
        let copy = duplicate_item(&mut f, a).unwrap();
        assert_eq!(items(&f)[1].0, copy);
        set_year_text(&mut f, a, "1990");
        set_year_text(&mut f, b, "Spring 1998");
        match &f.main {
            MainView::Timeline { events, .. } => {
                assert_eq!(events[0].year, 1990);
                assert_eq!(events[3].date_label, "Spring 1998");
            }
            _ => panic!(),
        }
        set_cover(&mut f, a, Uuid::from_u128(7));
        assert_eq!(detail(&f, a).unwrap().media.len(), 1);
    }

    #[test]
    fn a_section_can_be_in_several_filters() {
        let mut f = InteractiveFrame::new(MainType::Showcase, 1920, 1080, Theme::default());
        let id = add_item(&mut f);
        set_text(&mut f, id, "A line");
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let item = showcase_item_mut(&mut f, id).unwrap();
        assert_eq!(item.text, "A line");
        toggle_filter(item, a);
        toggle_filter(item, b);
        assert_eq!((item.filter, item.more_filters.clone()), (Some(a), vec![b]));
        toggle_filter(item, a);
        assert_eq!((item.filter, item.more_filters.len()), (Some(b), 0));
    }

    #[test]
    fn media_can_be_moved_to_any_place_in_the_row() {
        let entry = |n: u128| frames_core::MediaRef {
            id: Uuid::from_u128(n),
            headline: String::new(),
            caption: String::new(),
            voice_over: None,
            title: String::new(),
            rotate: 0,
            map: None,
        };
        let mut d = Detail {
            media: vec![entry(1), entry(2), entry(3)],
            ..Default::default()
        };
        move_media(&mut d, 2, 0);
        move_media(&mut d, 5, 0);
        let ids: Vec<u128> = d.media.iter().map(|m| m.id.as_u128()).collect();
        assert_eq!(ids, [3, 1, 2]);
    }

    #[test]
    fn a_replaced_map_picture_is_noted_once_and_the_same_one_not_at_all() {
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let mut list = Vec::new();
        note_replaced(&mut list, a, a);
        assert!(list.is_empty());
        note_replaced(&mut list, a, b);
        note_replaced(&mut list, b, a);
        assert_eq!(list, [a, b]);
    }
}
