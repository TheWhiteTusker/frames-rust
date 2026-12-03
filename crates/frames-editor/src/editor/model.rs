//! Changes to a frame's content that the editor makes: finding items, adding, removing, moving.

use frames_core::{
    number_steps, step_number, Attachment, Chapter, Detail, Extras, Filter, InteractiveFrame,
    MainView, MapMode, Marker, Pin, Point, ShowcaseItem, TimelineEvent, Touchpoint,
};
use uuid::Uuid;

pub fn items(f: &InteractiveFrame) -> Vec<(Uuid, String)> {
    let title = |d: &Detail| {
        if d.title.trim().is_empty() {
            "Untitled".to_string()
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
    if let Some(d) = detail_mut(f, id) {
        match d.media.first_mut() {
            Some(m) => m.id = media,
            None => d.media.push(frames_core::MediaRef {
                id: media,
                headline: String::new(),
                caption: String::new(),
                map: None,
            }),
        }
    }
    if let MainView::Showcase { items, .. } = &mut f.main {
        if let Some(i) = items.iter_mut().find(|i| i.id == id) {
            i.cover = Some(media);
        }
    }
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

pub fn new_attachment(kind: &str) -> Attachment {
    match kind {
        "map" => Attachment::Map {
            image: None,
            mode: MapMode::Pins,
            pins: vec![],
            regions: vec![],
        },
        "video" => Attachment::Video {
            chapters: vec![],
            auto_advance: false,
        },
        _ => Attachment::Touchpoints {
            image: None,
            points: vec![],
        },
    }
}

/// Add an attachment of `kind` to an item and select it, as one undo step.
pub fn add_attachment(ed: super::state::Editor, id: Uuid, kind: &str) {
    let mut at = 0;
    ed.edit_detail("", id, |d| {
        d.attachments.push(new_attachment(kind));
        at = d.attachments.len() - 1;
    });
    ed.select(super::state::Sel::Attach(id, at));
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

/// The attachment kinds an item may still add (switched on in extras, not already there).
pub fn addable(extras: Extras, d: &Detail) -> Vec<&'static str> {
    [
        (extras.map, "map"),
        (extras.video, "video"),
        (extras.touchpoints, "touchpoints"),
    ]
    .into_iter()
    .filter(|(on, kind)| *on && !d.attachments.iter().any(|a| attachment_kind(a) == *kind))
    .map(|(_, kind)| kind)
    .collect()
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
}

/// The timeline's style. Items, markers and text are untouched, so switching never loses content.
pub fn set_layout(f: &mut InteractiveFrame, layout: frames_core::TimelineLayout) {
    if let MainView::Timeline { layout: l, .. } = &mut f.main {
        *l = layout;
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
            map: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::{MainType, Theme};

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
    fn only_switched_on_extras_can_be_added_once() {
        let mut d = Detail::default();
        let extras = Extras {
            map: true,
            video: false,
            touchpoints: true,
        };
        assert_eq!(addable(extras, &d), vec!["map", "touchpoints"]);
        d.attachments.push(new_attachment("map"));
        assert_eq!(addable(extras, &d), vec!["touchpoints"]);
    }

    #[test]
    fn media_can_be_moved_to_any_place_in_the_row() {
        let entry = |n: u128| frames_core::MediaRef {
            id: Uuid::from_u128(n),
            headline: String::new(),
            caption: String::new(),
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
}
