//! The screens bar under the canvas: a picture of the welcome screen, the main view and each item's
//! details. A click shows that screen for editing.

use super::{model, state::Editor};
use frames_core::InteractiveFrame;
use frames_render::{EditOff, MediaKinds, Still, StillScreen};
use leptos::{html, prelude::*, wasm_bindgen::JsCast};
use std::time::Duration;

/// Thumbnails are redrawn when editing pauses for this long, not at every keystroke.
const REST: Duration = Duration::from_millis(600);

/// A screen drawn small, with nothing on it to edit.
#[component]
fn Thumb(
    frame: InteractiveFrame,
    title: String,
    kinds: MediaKinds,
    screen: StillScreen,
) -> impl IntoView {
    provide_context(EditOff);
    view! { <Still frame title kinds screen /> }
}

/// What a screen shows, to tell whether its thumbnail needs drawing again.
fn signature(f: &InteractiveFrame, screen: StillScreen) -> String {
    let shared =
        serde_json::to_string(&(&f.theme, &f.text_styles, f.width, f.height, f.item_colors))
            .unwrap_or_default();
    let own = match screen {
        StillScreen::Welcome => serde_json::to_string(&f.idle),
        StillScreen::Main => serde_json::to_string(&(&f.main, &f.layer, &f.heading, &f.subtitle)),
        StillScreen::Detail(ix) => {
            let id = model::items(f).get(ix).map(|i| i.0);
            let detail = id.and_then(|id| model::detail(f, id));
            let count = model::items(f).len();
            let label = model::items(f).get(ix).map(|i| i.1.clone());
            serde_json::to_string(&(detail, count, label))
        }
    }
    .unwrap_or_default();
    format!("{shared}{own}")
}

#[component]
pub fn ScreensBar(
    ed: Editor,
    name: RwSignal<String>,
    #[prop(into)] current: Signal<StillScreen>,
    on_pick: Callback<StillScreen>,
) -> impl IntoView {
    let shot = RwSignal::new(ed.frame.get_untracked());
    let turn = StoredValue::new(0u32);
    Effect::new(move |_| {
        ed.frame.track();
        turn.update_value(|t| *t += 1);
        let mine = turn.get_value();
        set_timeout(
            move || {
                if turn.try_get_value() == Some(mine) {
                    let _ = shot.try_set(ed.frame.get_untracked());
                }
            },
            REST,
        );
    });

    let count = Memo::new(move |_| ed.frame.with(|f| model::items(f).len()));
    let main_name = ed.frame.with_untracked(|f| match f.main_type() {
        frames_core::MainType::Timeline => "Timeline",
        frames_core::MainType::Showcase => "Showcase",
    });
    let bar = NodeRef::<html::Div>::new();
    // The current screen's picture is kept in view.
    Effect::new(move |_| {
        current.track();
        count.track();
        request_animation_frame(move || {
            let Some(el) = bar.try_get_untracked().flatten() else {
                return;
            };
            let Ok(Some(on)) = el.query_selector("[aria-selected='true']") else {
                return;
            };
            let Ok(on) = on.dyn_into::<leptos::web_sys::HtmlElement>() else {
                return;
            };
            let (left, width, seen) = (on.offset_left(), on.offset_width(), el.client_width());
            let at = el.scroll_left();
            if left < at {
                el.set_scroll_left(left - 8);
            } else if left + width > at + seen {
                el.set_scroll_left(left + width - seen + 8);
            }
        });
    });

    let thumb = move |screen: StillScreen, label: String| {
        let drawn = Memo::new(move |_| {
            let title = name.get();
            (shot.with(|f| signature(f, screen)), title)
        });
        let picture = move || {
            let (_, title) = drawn.get();
            let frame = shot.get_untracked();
            let kinds = ed.kinds.get();
            view! { <Thumb frame title kinds screen /> }
        };
        view! {
            <button
                type="button"
                role="tab"
                class="fx-strip-item"
                aria-selected=move || (current.get() == screen).to_string()
                on:click=move |_| on_pick.run(screen)
            >
                <span class="fx-strip-thumb" inert="">{picture}</span>
                <span class="fx-strip-name">{label}</span>
            </button>
        }
    };

    let tabs = move || {
        let details = (0..count.get())
            .map(|ix| thumb(StillScreen::Detail(ix), format!("Details {}", ix + 1)))
            .collect_view();
        view! {
            {thumb(StillScreen::Welcome, "Welcome".to_string())}
            {thumb(StillScreen::Main, main_name.to_string())}
            {details}
        }
    };

    view! {
        <div class="fx-strip" role="tablist" aria-label="Screens" node_ref=bar>
            {tabs}
        </div>
    }
}
