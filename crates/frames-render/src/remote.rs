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

/// Back: the standard keys, plus the codes TV remotes send (Tizen 10009, webOS 461, Android 4).
pub fn is_back(e: &web_sys::KeyboardEvent) -> bool {
    matches!(
        e.key().as_str(),
        "Escape" | "Backspace" | "BrowserBack" | "GoBack"
    ) || matches!(e.key_code(), 10009 | 461 | 4)
}

/// Leaves a video's full screen, if one is in it.
pub fn close_full_screen() -> bool {
    let Some(d) = document().filter(|d| d.fullscreen_element().is_some()) else {
        return false;
    };
    d.exit_fullscreen();
    true
}

pub fn map_is_open() -> bool {
    stage().is_some_and(|s| s.query_selector(".map-full").ok().flatten().is_some())
}

/// What is on top: a map or attachment opened over the screen, otherwise the whole stage. The
/// arrows never reach buttons hidden underneath.
fn top_layer() -> Option<Element> {
    let stage = stage()?;
    let over = stage.query_selector(".map-full, .attach").ok().flatten();
    Some(over.unwrap_or(stage))
}

fn find(layer: &Element, selector: &str) -> Option<HtmlElement> {
    layer
        .query_selector(selector)
        .ok()
        .flatten()
        .and_then(|e| e.dyn_into::<HtmlElement>().ok())
}

fn buttons(stage: &Element) -> Vec<HtmlElement> {
    let Ok(list) = stage.query_selector_all("button:not([data-nostop]):not([disabled])") else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<HtmlElement>().ok())
        .filter(|b| b.closest("[hidden]").ok().flatten().is_none())
        .collect()
}

/// Starts on the pictures' "next" arrow where there is one, so left and right turn them at once.
pub fn focus_first() {
    let first =
        top_layer().and_then(|s| find(&s, ".car-next").or_else(|| buttons(&s).into_iter().next()));
    if let Some(first) = first {
        let _ = first.focus();
    }
}

fn centre(el: &Element) -> (f64, f64) {
    let r = el.get_bounding_client_rect();
    (r.x() + r.width() / 2.0, r.y() + r.height() / 2.0)
}

pub fn move_focus(dir: Dir) {
    let Some(stage) = top_layer() else { return };
    // On a map, left and right belong to its pins.
    if stage.class_list().contains("map-full") && matches!(dir, Dir::Left | Dir::Right) {
        return;
    }
    let active = document()
        .and_then(|d| d.active_element())
        .filter(|a| stage.contains(Some(a)));
    let Some(active) = active else {
        focus_first();
        return;
    };
    // On the arrows beside the pictures, left and right turn them. Down goes to a video's play
    // button; otherwise up and down move on.
    if active.class_list().contains("car-arrow") {
        if let Dir::Down = dir {
            let play = find(&stage, ".vid-play-big:not([hidden])")
                .or_else(|| find(&stage, ".vid-bar:not([hidden]) .vid-toggle"));
            if let Some(play) = play {
                let _ = play.focus();
                return;
            }
        }
        let arrow = match dir {
            Dir::Left => Some(".car-prev"),
            Dir::Right => Some(".car-next"),
            _ => None,
        };
        if let Some(arrow) = arrow.and_then(|a| find(&stage, a)) {
            arrow.click();
            let _ = arrow.focus();
            return;
        }
    }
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
