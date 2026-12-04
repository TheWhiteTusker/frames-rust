//! Drag the inner edge of a side panel to resize it. The widths are kept in this browser and are
//! the same in both editors.

use leptos::{ev, html, prelude::*, wasm_bindgen::JsCast, web_sys};

const KEY: &str = "frames.panel-widths";
const LEFT: (f64, f64) = (240.0, 480.0);
const RIGHT: (f64, f64) = (280.0, 520.0);

/// The left and right widths in pixels; `None` is the usual width.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Widths {
    left: Option<f64>,
    right: Option<f64>,
}

impl Widths {
    fn read(saved: &str) -> Self {
        let mut parts = saved.split(',').map(|p| p.parse::<f64>().ok());
        let mut next = |(low, high): (f64, f64)| {
            let width = parts.next().flatten().filter(|w| w.is_finite())?;
            Some(width.clamp(low, high))
        };
        Self {
            left: next(LEFT),
            right: next(RIGHT),
        }
    }

    fn written(self) -> String {
        let text = |w: Option<f64>| w.map_or_else(String::new, |w| format!("{w:.0}"));
        format!("{},{}", text(self.left), text(self.right))
    }

    /// For the `style` of the element that holds the panels.
    pub fn style(self) -> String {
        let mut style = String::new();
        if let Some(w) = self.left {
            style.push_str(&format!("--fx-left:{w:.0}px;"));
        }
        if let Some(w) = self.right {
            style.push_str(&format!("--fx-right:{w:.0}px;"));
        }
        style
    }
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// The widths last used in this browser.
pub fn widths() -> RwSignal<Widths> {
    let saved = storage().and_then(|s| s.get_item(KEY).ok().flatten());
    RwSignal::new(saved.map(|s| Widths::read(&s)).unwrap_or_default())
}

fn remember(widths: Widths) {
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, &widths.written());
    }
}

/// The two edges that can be dragged. `left` and `right` say whether that panel is showing.
#[component]
pub fn Edges(widths: RwSignal<Widths>, left: Signal<bool>, right: Signal<bool>) -> impl IntoView {
    view! {
        {move || left.get().then(|| view! { <Edge widths right=false /> })}
        {move || right.get().then(|| view! { <Edge widths right=true /> })}
    }
}

#[component]
fn Edge(widths: RwSignal<Widths>, right: bool) -> impl IntoView {
    let me = NodeRef::<html::Div>::new();
    // Where the pointer was pressed, and how wide the panel was then.
    let from = StoredValue::new(None::<(i32, f64)>);
    let dragging = RwSignal::new(false);
    let set = move |width: Option<f64>| {
        widths.update(|w| {
            if right {
                w.right = width;
            } else {
                w.left = width;
            }
        });
    };
    let down = move |e: ev::PointerEvent| {
        if e.button() != 0 {
            return;
        }
        let Some(el) = me.get_untracked() else { return };
        let pane = if right {
            ".fx-pane-props, .dc-touch-pane"
        } else {
            ".fx-pane-rail"
        };
        let Some(pane) = el
            .parent_element()
            .and_then(|p| p.query_selector(pane).ok().flatten())
            .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        e.prevent_default();
        let _ = el.set_pointer_capture(e.pointer_id());
        from.set_value(Some((e.client_x(), f64::from(pane.offset_width()))));
        dragging.set(true);
    };
    let moved = move |e: ev::PointerEvent| {
        let Some((x, width)) = from.get_value() else {
            return;
        };
        let by = f64::from(e.client_x() - x);
        if by == 0.0 {
            return;
        }
        let (low, high) = if right { RIGHT } else { LEFT };
        let width = if right { width - by } else { width + by };
        set(Some(width.clamp(low, high)));
    };
    let up = move |_: ev::PointerEvent| {
        if from.get_value().is_some() {
            from.set_value(None);
            dragging.set(false);
            remember(widths.get_untracked());
        }
    };
    view! {
        <div
            node_ref=me
            class=if right { "fx-edge fx-edge-right" } else { "fx-edge fx-edge-left" }
            class:on=move || dragging.get()
            role="separator"
            aria-orientation="vertical"
            aria-label=if right { "Resize the right panel" } else { "Resize the left panel" }
            title="Drag to resize. Double-click to reset."
            on:pointerdown=down
            on:pointermove=moved
            on:pointerup=up
            on:pointercancel=up
            on:dblclick=move |_| {
                set(None);
                remember(widths.get_untracked());
            }
        ></div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_widths_stay_within_the_limits() {
        let w = Widths::read("100,900");
        assert_eq!((w.left, w.right), (Some(240.0), Some(520.0)));
        assert_eq!(w.written(), "240,520");
        let w = Widths::read(",300");
        assert_eq!((w.left, w.right), (None, Some(300.0)));
        assert!(Widths::read("nonsense").style().is_empty());
    }
}
