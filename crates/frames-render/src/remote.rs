//! Remote-control support: every button can take focus, and the arrow keys move it to the nearest
//! button in that direction (OK / Enter then activates it natively).

use leptos::wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

#[derive(Clone, Copy)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

fn document() -> Option<web_sys::Document> {
    web_sys::window()?.document()
}

fn stage() -> Option<Element> {
    document()?.query_selector(".stage").ok().flatten()
}

fn buttons(stage: &Element) -> Vec<HtmlElement> {
    let Ok(list) = stage.query_selector_all("button:not([data-nostop]):not([disabled])") else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<HtmlElement>().ok())
        .collect()
}

pub fn focus_first() {
    if let Some(first) = stage().and_then(|s| buttons(&s).into_iter().next()) {
        let _ = first.focus();
    }
}

fn centre(el: &Element) -> (f64, f64) {
    let r = el.get_bounding_client_rect();
    (r.x() + r.width() / 2.0, r.y() + r.height() / 2.0)
}

pub fn move_focus(dir: Dir) {
    let Some(stage) = stage() else { return };
    let active = document()
        .and_then(|d| d.active_element())
        .filter(|a| a.closest(".stage").ok().flatten().is_some());
    let Some(active) = active else {
        focus_first();
        return;
    };
    // On a timeline, the arrows along it step to the previous or next item, on screen or not.
    if let Some(at) = active
        .get_attribute("data-stop")
        .and_then(|s| s.parse::<usize>().ok())
    {
        let down = active.closest(".pan-vertical").ok().flatten().is_some();
        let step: Option<isize> = match dir {
            Dir::Left => Some(-1),
            Dir::Right => Some(1),
            Dir::Up if down => Some(-1),
            Dir::Down if down => Some(1),
            _ => None,
        };
        if let Some(next) = step.and_then(|s| at.checked_add_signed(s)) {
            if let Some(el) = stage
                .query_selector(&format!("[data-stop=\"{next}\"]"))
                .ok()
                .flatten()
                .and_then(|e| e.dyn_into::<HtmlElement>().ok())
            {
                let _ = el.focus();
                return;
            }
        }
    }
    let (cx, cy) = centre(&active);

    let best = buttons(&stage)
        .into_iter()
        .filter_map(|el| {
            let (x, y) = centre(&el);
            let (dx, dy) = (x - cx, y - cy);
            // Distance along the direction of travel, and sideways drift from it.
            let (along, across) = match dir {
                Dir::Right => (dx, dy.abs()),
                Dir::Left => (-dx, dy.abs()),
                Dir::Down => (dy, dx.abs()),
                Dir::Up => (-dy, dx.abs()),
            };
            (along > 1.0).then_some((along + 2.0 * across, el))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, el)) = best {
        let _ = el.focus();
    }
}
