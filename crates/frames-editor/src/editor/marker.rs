//! The marker picker: a small popover beside the toolbar button that opened it.

use frames_core::{Marker, ICON_IDS};
use frames_render::MarkerIcon;
use leptos::{ev, prelude::*};

const WIDTH: f64 = 320.0;
const HEIGHT: f64 = 380.0;

#[component]
pub fn MarkerPicker(
    /// Where the button was, in window pixels.
    x: f64,
    y: f64,
    on_pick: Callback<Marker>,
    on_image: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    let search = RwSignal::new(String::new());
    let size = |v: Result<leptos::wasm_bindgen::JsValue, leptos::wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(1000.0)
    };
    let (vw, vh) = (size(window().inner_width()), size(window().inner_height()));
    // Kept inside the window; above the button when there is no room under it.
    let left = (x - WIDTH / 2.0).clamp(8.0, (vw - WIDTH - 8.0).max(8.0));
    let top = if y + 24.0 + HEIGHT < vh {
        y + 24.0
    } else {
        (y - 24.0 - HEIGHT).max(8.0)
    };
    let keys = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || keys.remove());
    let icons = move || {
        let wanted = search.get().trim().to_lowercase();
        ICON_IDS
            .iter()
            .filter(|name| name.contains(wanted.as_str()))
            .map(|&name| {
                view! {
                    <button
                        type="button"
                        class="fx-marker-opt"
                        on:click=move |_| on_pick.run(Marker::Icon(name.to_string()))
                    >
                        <MarkerIcon id=name />
                        <span>{name}</span>
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <div class="fx-popover-back" on:click=move |_| on_close.run(())></div>
        <div
            class="fx-marker-picker"
            role="dialog"
            aria-label="Marker"
            style=format!("left:{left}px;top:{top}px;width:{WIDTH}px;max-height:{HEIGHT}px")
        >
            <crate::ui::Input
                attr:placeholder="Search icons"
                attr:aria-label="Search icons"
                on:input=move |e| search.set(event_target_value(&e)) {..} type="search" />
            <div class="fx-button-row">
                <crate::ui::Button on:click=move |_| on_pick.run(Marker::Year)>
                    "Year"
                </crate::ui::Button>
                <crate::ui::Button on:click=move |_| on_image.run(())>
                    "Image…"
                </crate::ui::Button>
            </div>
            <div class="fx-marker-grid">{icons}</div>
        </div>
    }
}
