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

pub(super) fn all(find: &str) -> Vec<web_sys::Element> {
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

/// The words of a card's field, as drawn.
pub(super) fn part_element(id: Uuid, field: CardField) -> Option<web_sys::Element> {
    all(".sd-stage .dk-block [data-part]")
        .into_iter()
        .filter(shown)
        .find(|el| {
            el.get_attribute("data-part").is_some_and(|v| {
                v.split_once(':')
                    .is_some_and(|(i, f)| i.parse() == Ok(id) && CardField::named(f) == Some(field))
            })
        })
}

/// Every piece the words of a card's field are drawn in (a folder's paragraphs are several).
pub(super) fn part_elements(id: Uuid, field: CardField) -> Vec<web_sys::Element> {
    all(".sd-stage .dk-block [data-part]")
        .into_iter()
        .filter(|el| {
            el.get_attribute("data-part").is_some_and(|v| {
                v.split_once(':')
                    .is_some_and(|(i, f)| i.parse() == Ok(id) && CardField::named(f) == Some(field))
            })
        })
        .collect()
}

/// What a card's words look like as drawn, in the frame's own pixels: the size and whether they
/// are bold, italic or underlined (a template's style included).
pub(super) fn drawn_look(id: Uuid, field: CardField) -> Option<(u16, bool, bool, bool)> {
    let el = part_elements(id, field).into_iter().next()?;
    let stage = el.closest(".stage").ok()??;
    let wide = stage.dyn_ref::<web_sys::HtmlElement>()?.offset_width();
    let scale = stage.get_bounding_client_rect().width() / f64::from(wide.max(1));
    let own = window().get_computed_style(&el).ok()??;
    let get = |name: &str| own.get_property_value(name).unwrap_or_default();
    let px: f64 = get("font-size").trim_end_matches("px").parse().ok()?;
    let weight = get("font-weight");
    let bold = weight == "bold" || weight.parse::<u32>().is_ok_and(|w| w >= 600);
    Some((
        (px / scale.max(0.01)).round().max(1.0) as u16,
        bold,
        get("font-style").starts_with("italic"),
        get("text-decoration-line").contains("underline"),
    ))
}

/// The words or button of an element, as drawn.
pub(super) fn element_words(id: Uuid) -> Option<web_sys::Element> {
    all(&format!(
        ".sd-stage [data-fit=\"{id}\"] .dk-words, .sd-stage [data-fit=\"{id}\"] .dk-button"
    ))
    .into_iter()
    .next()
}

/// The style of a typing box that looks like what is drawn: the same font, size and colours, and
/// a button's shape. `behind` is used where nothing drawn around the words has a colour.
pub(super) fn copied(el: &web_sys::Element, behind: &str) -> Option<String> {
    let stage = el.closest(".stage").ok()??;
    let wide = stage.dyn_ref::<web_sys::HtmlElement>()?.offset_width();
    let scale = stage.get_bounding_client_rect().width() / f64::from(wide.max(1));
    let look = |of: &web_sys::Element| window().get_computed_style(of).ok().flatten();
    let own = look(el)?;
    let get = |name: &str| own.get_property_value(name).unwrap_or_default();
    let mut css = text_css(&get, scale);
    let mut at = Some(el.clone());
    let mut fill = None;
    while let Some(e) = at.filter(|e| *e != stage) {
        fill = look(&e)
            .and_then(|s| s.get_property_value("background-color").ok())
            .filter(|c| c != "rgba(0, 0, 0, 0)" && c != "transparent");
        at = fill.is_none().then(|| e.parent_element()).flatten();
    }
    css.push_str(&format!(
        "background:{};",
        fill.as_deref().unwrap_or(behind)
    ));
    if el.class_list().contains("dk-button") {
        css.push_str(&format!(
            "text-align:center;align-content:center;white-space:pre;border:{} solid {};border-radius:{};",
            sized(&get("border-top-width"), scale),
            get("border-top-color"),
            sized(&get("border-top-left-radius"), scale),
        ));
    }
    Some(css)
}

/// A length as it is on the window; "normal" stays.
fn sized(value: &str, scale: f64) -> String {
    match value.strip_suffix("px").and_then(|v| v.parse::<f64>().ok()) {
        Some(px) => format!("{:.2}px", px * scale),
        None => value.to_string(),
    }
}

/// The text style a typing surface takes from the drawn words: font, size, line height, spacing,
/// alignment, colour, the padding around the words, and how they wrap. `get` reads one computed
/// property of the drawn element.
fn text_css(get: &dyn Fn(&str) -> String, scale: f64) -> String {
    let mut css = String::new();
    for name in [
        "font-family",
        "font-weight",
        "font-style",
        "text-align",
        "text-transform",
        "text-decoration-line",
        "color",
        "white-space",
        "overflow-wrap",
        "word-break",
        "align-content",
    ] {
        let v = get(name);
        if !v.is_empty() {
            css.push_str(&format!("{name}:{v};"));
        }
    }
    for name in [
        "font-size",
        "line-height",
        "letter-spacing",
        "padding-top",
        "padding-right",
        "padding-bottom",
        "padding-left",
    ] {
        css.push_str(&format!("{name}:{};", sized(&get(name), scale)));
    }
    // The drawn box is the surface's box: no minimum height, no clipping of its own.
    css.push_str("min-height:0;");
    css
}

/// Where a typing surface sits: exactly over the drawn words, as percentages of the box it is in
/// (`drawn` and `parent` are `[left, top, right, bottom]` on the window).
/// `grow`: the surface grows with its words (a typing div), instead of keeping the drawn height
/// (a textarea).
fn place_css(drawn: Sides, parent: Sides, grow: bool) -> String {
    // Nothing drawn yet (an empty box): the surface takes the whole box.
    if drawn[3] - drawn[1] < 1.0 {
        let tall = if grow {
            "height:auto;min-height:100%"
        } else {
            "height:100%"
        };
        return format!("inset:auto;left:0;top:0;width:100%;{tall};");
    }
    let (w, h) = (
        (parent[2] - parent[0]).max(1.0),
        (parent[3] - parent[1]).max(1.0),
    );
    // Words at the top of their box: the surface is as tall as the box, however few the words.
    let top_anchored = grow && drawn[1] - parent[1] < 2.0;
    let tall = if top_anchored { h } else { drawn[3] - drawn[1] };
    format!(
        "inset:auto;left:{:.4}%;top:{:.4}%;width:{:.4}%;{}:{:.4}%;",
        (drawn[0] - parent[0]) / w * 100.0,
        (drawn[1] - parent[1]) / h * 100.0,
        (drawn[2] - drawn[0]) / w * 100.0,
        if grow {
            "height:auto;min-height"
        } else {
            "height"
        },
        tall / h * 100.0,
    )
}

/// The position of a typing surface so that it covers the drawn words exactly.
pub(super) fn placed(
    drawn: &web_sys::Element,
    typing: &web_sys::Element,
    grow: bool,
) -> Option<String> {
    let parent = typing.parent_element()?;
    // Percentages count from the padding box, inside the parent's border.
    let r = parent.get_bounding_client_rect();
    let [mut left, mut top, mut right, mut bottom] = sides(&r);
    if let Some(p) = parent.dyn_ref::<web_sys::HtmlElement>() {
        let scale = r.width() / f64::from(p.offset_width().max(1));
        left += f64::from(p.client_left()) * scale;
        top += f64::from(p.client_top()) * scale;
        right = left + f64::from(p.client_width()) * scale;
        bottom = top + f64::from(p.client_height()) * scale;
    }
    Some(place_css(
        sides(&drawn.get_bounding_client_rect()),
        [left, top, right, bottom],
        grow,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surface_takes_the_drawn_text_style() {
        let drawn = |name: &str| {
            match name {
                "font-family" => "Inter",
                "font-weight" => "700",
                "text-align" => "center",
                "color" => "rgb(1, 2, 3)",
                "font-size" => "40px",
                "line-height" => "54px",
                "padding-top" => "10px",
                "padding-left" => "20px",
                _ => "",
            }
            .to_string()
        };
        let css = text_css(&drawn, 0.5);
        for want in [
            "font-family:Inter;",
            "font-weight:700;",
            "text-align:center;",
            "color:rgb(1, 2, 3);",
            "font-size:20.00px;",
            "line-height:27.00px;",
            "padding-top:5.00px;",
            "padding-left:10.00px;",
            "min-height:0;",
        ] {
            assert!(css.contains(want), "{want} missing in {css}");
        }
    }

    #[test]
    fn surface_sits_exactly_over_the_drawn_text() {
        // A card's text, 100 wide and 20 tall, inside a box that is 200 by 100.
        let css = place_css([60.0, 30.0, 160.0, 50.0], [10.0, 10.0, 210.0, 110.0], true);
        assert_eq!(
            css,
            "inset:auto;left:25.0000%;top:20.0000%;width:50.0000%;height:auto;min-height:20.0000%;"
        );
        // A text box whose words fill it: the surface is the box.
        let css = place_css([0.0, 0.0, 80.0, 40.0], [0.0, 0.0, 80.0, 40.0], false);
        assert!(css.contains("left:0.0000%;top:0.0000%;width:100.0000%;height:100.0000%"));
        // Nothing drawn (an empty box): the whole box, and it can still grow.
        let css = place_css([5.0, 5.0, 5.0, 5.0], [0.0, 0.0, 80.0, 40.0], true);
        assert!(css.contains("width:100%;height:auto;min-height:100%"));
    }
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
        // A timeline slot can be far bigger than its words (a hexagon's text slot): the card's
        // box is its words and its marker, not the slot.
        let own = el
            .query_selector(".tlx-words")
            .ok()
            .flatten()
            .filter(|w| {
                let r = w.get_bounding_client_rect();
                r.width() > 0.0 && r.height() > 0.0
            })
            .unwrap_or_else(|| el.clone());
        let sides = sides(&own.get_bounding_client_rect());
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
    let markers = all(r#".sd-stage .dk-block [data-pin^="mark:"]"#)
        .into_iter()
        .filter(shown)
        .filter_map(|el| {
            let id = el
                .get_attribute("data-pin")?
                .strip_prefix("mark:")?
                .parse()
                .ok()?;
            Some((id, sides(&el.get_bounding_client_rect())))
        })
        .collect();
    let markers: Vec<(Uuid, [f32; 4])> = percent(markers, &slide)
        .into_iter()
        .map(|(id, at)| (id, clipped(at)))
        .collect();
    if state.markers.try_with_untracked(|m| *m != markers) == Some(true) {
        state.markers.set(markers);
    }
    let fits = percent(fits, &slide);
    let cards: Vec<(Uuid, [f32; 4])> = percent(cards, &slide)
        .into_iter()
        .map(|(id, at)| (id, clipped(at)))
        .collect();
    // Only a change redraws the boxes. While a drag moves the drawn items, what they were is kept
    // (the outline is worked out from it).
    let dragging = state
        .drag
        .try_get_value()
        .flatten()
        .is_some_and(|d| d.moved);
    if !dragging && state.fits.try_with_untracked(|f| *f != fits) == Some(true) {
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
