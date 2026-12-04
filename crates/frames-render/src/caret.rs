//! Where the text cursor goes when typing starts: where the click was, like any text editor, or
//! after the words when it started without a click on them.

use leptos::wasm_bindgen::{JsCast, JsValue};
use std::cell::Cell;

/// A click that started typing, in window pixels.
#[derive(Clone, Copy)]
pub struct Press {
    pub x: f64,
    pub y: f64,
    /// It was the second click of a double-click: take the whole word.
    pub word: bool,
}

/// Two presses closer together than this are a double-click.
const DOUBLE_MS: f64 = 500.0;

thread_local! {
    static PRESS: Cell<Option<Press>> = const { Cell::new(None) };
    static LAST: Cell<Option<(u128, f64)>> = const { Cell::new(None) };
}

/// Note the click that is starting typing; `None` forgets it (typing started some other way).
pub fn set_press(press: Option<Press>) {
    PRESS.set(press);
}

pub fn press() -> Option<Press> {
    PRESS.get()
}

/// Notes a press on the thing known by `key`; true when it is the second of a double-click.
pub fn double_press(key: u128) -> bool {
    let now = js_sys::Date::now();
    let double = LAST
        .get()
        .is_some_and(|(last, at)| last == key && now - at < DOUBLE_MS);
    LAST.set((!double).then_some((key, now)));
    double
}

fn selection() -> Option<web_sys::Selection> {
    web_sys::window()?.get_selection().ok().flatten()
}

fn call(on: &JsValue, name: &str, args: &[JsValue]) -> Option<JsValue> {
    let f = js_sys::Reflect::get(on, &name.into())
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    let list: js_sys::Array = args.iter().collect();
    f.apply(on, &list).ok()
}

fn get(on: &JsValue, name: &str) -> Option<JsValue> {
    js_sys::Reflect::get(on, &name.into())
        .ok()
        .filter(|v| !v.is_null() && !v.is_undefined())
}

/// The place in the text under a point: the node and how far into it.
fn place_at(x: f64, y: f64) -> Option<(web_sys::Node, u32)> {
    let document: JsValue = web_sys::window()?.document()?.into();
    let args = [x.into(), y.into()];
    let found = call(&document, "caretRangeFromPoint", &args)
        .filter(|v| !v.is_null())
        .map(|r| (r, "startContainer", "startOffset"))
        .or_else(|| {
            call(&document, "caretPositionFromPoint", &args)
                .filter(|v| !v.is_null() && !v.is_undefined())
                .map(|p| (p, "offsetNode", "offset"))
        })?;
    let (at, node, offset) = found;
    let node = get(&at, node)?.dyn_into::<web_sys::Node>().ok()?;
    let offset = get(&at, offset)?.as_f64()? as u32;
    Some((node, offset))
}

/// Whether the point is on the words themselves, not on the empty space around them.
fn on_words(field: &web_sys::HtmlElement, x: f64, y: f64) -> bool {
    let Some(range) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.create_range().ok())
    else {
        return false;
    };
    if range.select_node_contents(field).is_err() {
        return false;
    }
    let Some(rects) = call(range.as_ref(), "getClientRects", &[]) else {
        return false;
    };
    let count = get(&rects, "length")
        .and_then(|l| l.as_f64())
        .unwrap_or(0.0) as u32;
    (0..count).any(|i| {
        let Some(rect) = js_sys::Reflect::get_u32(&rects, i).ok() else {
            return false;
        };
        let edge = |name| get(&rect, name).and_then(|v| v.as_f64()).unwrap_or(0.0);
        (edge("left")..=edge("right")).contains(&x) && (edge("top")..=edge("bottom")).contains(&y)
    })
}

/// The cursor after the last of the words.
pub fn caret_at_end(field: &web_sys::HtmlElement) {
    if let Some(selection) = selection() {
        if selection.select_all_children(field).is_ok() {
            let _ = selection.collapse_to_end();
        }
    }
}

pub fn select_all(field: &web_sys::HtmlElement) {
    if let Some(selection) = selection() {
        let _ = selection.select_all_children(field);
    }
}

/// Put the cursor where the click was, or select the word there for a double-click. A click that
/// was not in this field, or a double-click on its empty space, leaves it at the end.
pub fn place_caret(field: &web_sys::HtmlElement, press: Press) {
    let place = place_at(press.x, press.y).filter(|(node, _)| field.contains(Some(node)));
    let (Some((node, offset)), Some(selection)) = (place, selection()) else {
        caret_at_end(field);
        return;
    };
    if press.word && !on_words(field, press.x, press.y) {
        caret_at_end(field);
        return;
    }
    if selection.collapse_with_offset(Some(&node), offset).is_err() {
        caret_at_end(field);
        return;
    }
    if press.word {
        let selection: JsValue = selection.into();
        let step = |how: &str, way: &str| {
            let _ = call(
                &selection,
                "modify",
                &[how.into(), way.into(), "word".into()],
            );
        };
        step("move", "backward");
        step("extend", "forward");
    }
}
