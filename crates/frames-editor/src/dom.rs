//! Small focus helpers for menus and dialogs.

use leptos::wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlElement, KeyboardEvent};

const FOCUSABLE: &str =
    "button:not([disabled]), a[href], input:not([disabled]), [tabindex]:not([tabindex='-1'])";

pub fn focusables(root: &Element) -> Vec<HtmlElement> {
    let Ok(list) = root.query_selector_all(FOCUSABLE) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<HtmlElement>().ok())
        .collect()
}

pub fn focus_first_in(root: &Element) {
    if let Some(first) = focusables(root).first() {
        let _ = first.focus();
    }
}

fn index_of_active(items: &[HtmlElement]) -> Option<usize> {
    let active = web_sys::window()?.document()?.active_element()?;
    let active: &JsValue = active.as_ref();
    items
        .iter()
        .position(|el| AsRef::<JsValue>::as_ref(el) == active)
}

/// Move focus one step through the focusable things inside `root`, wrapping around.
pub fn step_focus_in(root: &Element, delta: isize) {
    let items = focusables(root);
    if items.is_empty() {
        return;
    }
    let count = items.len() as isize;
    let next = match index_of_active(&items) {
        Some(i) => (i as isize + delta).rem_euclid(count),
        None if delta > 0 => 0,
        None => count - 1,
    };
    let _ = items[next as usize].focus();
}

/// Keep Tab and Shift+Tab inside a dialog.
pub fn trap_tab(root: &Element, event: &KeyboardEvent) {
    let items = focusables(root);
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return;
    };
    let active = index_of_active(&items);
    if event.shift_key() && active == Some(0) {
        event.prevent_default();
        let _ = last.focus();
    } else if (!event.shift_key() && active == Some(items.len() - 1)) || active.is_none() {
        // Past the last control, or focus is outside the dialog: go to the first.
        event.prevent_default();
        let _ = first.focus();
    }
}
