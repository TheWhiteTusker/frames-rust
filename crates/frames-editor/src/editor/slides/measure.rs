//! Where things are drawn on the canvas, so the selection boxes fit them.

use super::State;
use frames_core::CardField;
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use uuid::Uuid;

/// A box as `[left, top, right, bottom]` on the window.
type Sides = [f64; 4];

fn sides(r: &web_sys::DomRect) -> Sides {
    [r.left(), r.top(), r.right(), r.bottom()]
}

/// What an element shows: a picture shown whole is smaller than its box in one direction.
fn drawn(el: &web_sys::Element) -> Sides {
    let picture = el
        .query_selector("img")
        .ok()
        .flatten()
        .filter(|_| el.query_selector(".turned").ok().flatten().is_none())
        .and_then(|i| i.dyn_into::<web_sys::HtmlImageElement>().ok());
    let Some(picture) = picture else {
        return sides(&el.get_bounding_client_rect());
    };
    let r = picture.get_bounding_client_rect();
    let (w, h) = (
        f64::from(picture.natural_width()),
        f64::from(picture.natural_height()),
    );
    if w <= 0.0 || h <= 0.0 {
        return sides(&r);
    }
    let scale = (r.width() / w).min(r.height() / h);
    let (w, h) = (w * scale, h * scale);
    let left = r.left() + (r.width() - w) / 2.0;
    let top = r.top() + (r.height() - h) / 2.0;
    [left, top, left + w, top + h]
}

fn all(find: &str) -> Vec<web_sys::Element> {
    let Ok(list) = document().query_selector_all(find) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.get(i)?.dyn_into::<web_sys::Element>().ok())
        .collect()
}

/// Not a card turned away on a wheel, nor a guest waiting their turn.
fn shown(el: &web_sys::Element) -> bool {
    let hidden = el
        .get_attribute("style")
        .is_some_and(|s| s.contains("visibility:hidden"));
    !hidden && el.closest(".wl-slot:not(.wl-up)").ok().flatten().is_none()
}

/// Adds a box, joined with one already there for the same id (a card is drawn in pieces).
fn join(found: &mut Vec<(Uuid, Sides)>, id: Uuid, s: Sides) {
    match found.iter_mut().find(|f| f.0 == id) {
        Some((_, a)) => {
            *a = [
                a[0].min(s[0]),
                a[1].min(s[1]),
                a[2].max(s[2]),
                a[3].max(s[3]),
            ];
        }
        None => found.push((id, s)),
    }
}

/// The part of a box that is on the slide.
fn clipped([x, y, w, h]: [f32; 4]) -> [f32; 4] {
    let (right, bottom) = ((x + w).min(100.0), (y + h).min(100.0));
    let (x, y) = (x.max(0.0), y.max(0.0));
    [x, y, right - x, bottom - y]
}

/// In percent of the slide; what is not on it, or has no size yet, is left out.
fn percent(found: Vec<(Uuid, Sides)>, slide: &web_sys::DomRect) -> Vec<(Uuid, [f32; 4])> {
    let across = |v: f64| ((v - slide.left()) / slide.width() * 100.0) as f32;
    let down = |v: f64| ((v - slide.top()) / slide.height() * 100.0) as f32;
    found
        .into_iter()
        .filter_map(|(id, [l, t, r, b])| {
            let (x, y) = (across(l), down(t));
            let (w, h) = (across(r) - x, down(b) - y);
            let on = x < 100.0 && y < 100.0 && x + w > 0.0 && y + h > 0.0;
            (w >= 1.0 && h >= 0.5 && on).then_some((id, [x, y, w, h]))
        })
        .collect()
}

pub(super) fn take(state: State) {
    let Some(slide) = all(".sd-stage .sd-over").into_iter().next() else {
        return;
    };
    let slide = slide.get_bounding_client_rect();
    if slide.width() <= 0.0 || slide.height() <= 0.0 {
        return;
    }
    let mut fits = Vec::new();
    for el in all(".sd-stage [data-fit]") {
        if let Some(id) = el.get_attribute("data-fit").and_then(|v| v.parse().ok()) {
            join(&mut fits, id, drawn(&el));
        }
    }
    // A card may be drawn several times (a wheel with few cards): the largest copy is its box.
    let mut items: Vec<(Uuid, Sides)> = Vec::new();
    let mut marks = Vec::new();
    for el in all(".sd-stage .dk-block [data-pin]") {
        let Some(pin) = el.get_attribute("data-pin").filter(|_| shown(&el)) else {
            continue;
        };
        let sides = sides(&el.get_bounding_client_rect());
        if let Some(id) = pin.strip_prefix("mark:").and_then(|v| v.parse().ok()) {
            join(&mut marks, id, sides);
        } else if let Some(id) = pin.strip_prefix("item:").and_then(|v| v.parse().ok()) {
            let area = |s: Sides| (s[2] - s[0]) * (s[3] - s[1]);
            match items.iter_mut().find(|i| i.0 == id) {
                Some((_, kept)) if area(sides) > area(*kept) => *kept = sides,
                Some(_) => {}
                None => items.push((id, sides)),
            }
        }
    }
    let mut cards = items;
    for (id, sides) in marks {
        join(&mut cards, id, sides);
    }
    // The picture, video or map itself (shown whole inside its space), for touchpoints.
    let mut pics = Vec::new();
    let sides_of = |el: &web_sys::Element| {
        let [x, y, w, h] = frames_render::shown_box(el);
        [x, y, x + w, y + h]
    };
    for el in all(".sd-stage [data-media]") {
        if let Some(id) = el.get_attribute("data-media").and_then(|v| v.parse().ok()) {
            pics.push((id, sides_of(&el)));
        }
    }
    for el in all(".sd-stage [data-slider]") {
        let id = el.get_attribute("data-slider").and_then(|v| v.parse().ok());
        let picture = el.query_selector("[data-pin^=\"pic:\"]").ok().flatten();
        if let (Some(id), Some(picture)) = (id, picture) {
            pics.push((id, sides_of(&picture)));
        }
    }
    let pics = percent(pics, &slide);
    if state.pics.try_with_untracked(|p| *p != pics) == Some(true) {
        state.pics.set(pics);
    }
    // A field drawn in several pieces (a folder's paragraphs) is one box.
    let mut parts: Vec<(Uuid, CardField, [f32; 4])> = Vec::new();
    let mut found: Vec<(CardField, Vec<(Uuid, Sides)>)> = Vec::new();
    for el in all(".sd-stage .dk-block [data-part]")
        .into_iter()
        .filter(shown)
    {
        let Some((id, field)) = el.get_attribute("data-part").and_then(|v| {
            let (id, field) = v.split_once(':')?;
            Some((id.parse().ok()?, CardField::named(field)?))
        }) else {
            continue;
        };
        let sides = sides(&el.get_bounding_client_rect());
        match found.iter_mut().find(|f| f.0 == field) {
            Some((_, boxes)) => join(boxes, id, sides),
            None => found.push((field, vec![(id, sides)])),
        }
    }
    for (field, boxes) in found {
        parts.extend(
            percent(boxes, &slide)
                .into_iter()
                .map(|(id, at)| (id, field, clipped(at))),
        );
    }
    if state.parts.try_with_untracked(|p| *p != parts) == Some(true) {
        state.parts.set(parts);
    }
    let fits = percent(fits, &slide);
    let cards: Vec<(Uuid, [f32; 4])> = percent(cards, &slide)
        .into_iter()
        .map(|(id, at)| (id, clipped(at)))
        .collect();
    // Only a change redraws the boxes.
    if state.fits.try_with_untracked(|f| *f != fits) == Some(true) {
        state.fits.set(fits);
    }
    if state.cards.try_with_untracked(|c| *c != cards) == Some(true) {
        state.cards.set(cards);
    }
}

/// Where an element is drawn now.
pub(super) fn fit(state: State, id: Uuid) -> Option<[f32; 4]> {
    state
        .fits
        .with_untracked(|f| f.iter().find(|b| b.0 == id).map(|b| b.1))
}
