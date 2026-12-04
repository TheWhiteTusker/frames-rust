//! The pages bar under the canvas: a picture of each page, adding and ordering them, how long
//! each stays up, and the zoom.

use super::{carries, state::DEd};
use frames_core::{DesignFrame, Interaction, Page};
use frames_render::DesignStill;
use leptos::{ev, prelude::*};
use uuid::Uuid;

const DRAGGED_PAGE: &str = "application/x-frames-page";

/// The zoom steps, as multiples of the frame's own size.
pub const ZOOMS: [f64; 3] = [0.5, 1.0, 2.0];

#[component]
pub fn PagesBar(ed: DEd) -> impl IntoView {
    let ids = Memo::new(move |_| {
        ed.frame
            .with(|f| f.pages.iter().map(|p| p.id).collect::<Vec<_>>())
    });
    let (width, height, theme) = ed
        .frame
        .with_untracked(|f| (f.width, f.height, f.theme.clone()));
    let theme = StoredValue::new(theme);
    let thumb = move |id: Uuid| {
        let index = Memo::new(move |_| ids.with(|l| l.iter().position(|i| *i == id).unwrap_or(0)));
        let page: Memo<Option<Page>> = Memo::new(move |_| {
            ed.frame
                .with(|f| f.pages.iter().find(|p| p.id == id).cloned())
        });
        let picture = move || {
            let kinds = ed.kinds.get();
            page.get().map(|p| {
                let mut one = DesignFrame::new(width, height, theme.get_value());
                one.pages = vec![p];
                view! { <DesignStill frame=one kinds /> }
            })
        };
        view! {
            <button
                type="button"
                role="tab"
                class="fx-strip-item dc-page-thumb"
                draggable="true"
                aria-selected=move || (ed.page_ix() == index.get()).to_string()
                title="Drag to change the order (PageUp / PageDown: previous / next page)"
                on:click=move |_| ed.show_page(index.get_untracked())
                on:dragstart=move |e: ev::DragEvent| {
                    if let Some(data) = e.data_transfer() {
                        let _ = data.set_data(DRAGGED_PAGE, &id.to_string());
                    }
                }
                on:dragover=move |e: ev::DragEvent| {
                    if carries(&e, DRAGGED_PAGE) {
                        e.prevent_default();
                    }
                }
                on:drop=move |e: ev::DragEvent| {
                    e.prevent_default();
                    let from = e
                        .data_transfer()
                        .and_then(|d| d.get_data(DRAGGED_PAGE).ok())
                        .and_then(|d| d.parse::<Uuid>().ok())
                        .and_then(|d| ids.with_untracked(|l| l.iter().position(|i| *i == d)));
                    if let Some(from) = from {
                        ed.move_page(from, index.get_untracked());
                    }
                }
            >
                <span class="fx-strip-thumb" inert="">{picture}</span>
                <span class="fx-strip-name">{move || format!("Page {}", index.get() + 1)}</span>
            </button>
        }
    };
    let cycles = Memo::new(move |_| ed.frame.with(|f| f.interaction) == Interaction::AutoPlay);
    let secs = move || {
        let at = ed.page_ix();
        ed.frame.with(|f| f.secs_for(at)).to_string()
    };
    let zoom = move || ed.zoom.get().map_or("fit".to_string(), |z| z.to_string());
    let zooms = std::iter::once(("fit".to_string(), "Fit".to_string()))
        .chain(
            ZOOMS
                .iter()
                .map(|z| (z.to_string(), format!("{}%", (z * 100.0) as u32))),
        )
        .map(|(value, words)| {
            let mine = value.clone();
            view! { <option value=value selected=move || zoom() == mine>{words}</option> }
        })
        .collect_view();
    view! {
        <div class="dc-pages">
            <div class="fx-strip" role="tablist" aria-label="Pages">
                <For each=move || ids.get() key=|id| *id children=thumb />
            </div>
            <div class="dc-pages-tools">
                <button type="button" class="fx-tool" title="Add page (Ctrl+M)" on:click=move |_| ed.add_page()>
                    "Add page"
                </button>
                <button
                    type="button"
                    class="fx-tool"
                    title="Duplicate page (Ctrl+Shift+D)"
                    on:click=move |_| ed.duplicate_page()
                >
                    "Duplicate page"
                </button>
                <button
                    type="button"
                    class="fx-tool"
                    title="Delete page (Ctrl+Delete)"
                    disabled=move || { ids.with(Vec::len) < 2 }
                    on:click=move |_| ed.delete_page()
                >
                    "Delete page"
                </button>
                <Show when=move || cycles.get()>
                    <label class="dc-range">
                        <span>"Seconds on screen"</span>
                        <input
                            class="fx-tool dc-size"
                            type="number"
                            min="1"
                            max="600"
                            prop:value=secs
                            on:change=move |e| {
                                if let Ok(n) = event_target_value(&e).trim().parse() {
                                    ed.set_page_secs(n);
                                }
                            }
                        />
                    </label>
                    <button type="button" class="fx-tool" on:click=move |_| ed.secs_for_all()>
                        "Use for all pages"
                    </button>
                </Show>
                <span class="fx-tool-space"></span>
                <span class="fx-hint">
                    {move || {
                        let at = ed.page_ix() + 1;
                        format!("Page {at} of {} · {width} × {height}", ids.with(Vec::len))
                    }}
                </span>
                <select
                    class="fx-tool"
                    aria-label="Zoom"
                    title="Zoom (Ctrl+= in, Ctrl+- out, Ctrl+0 fit)"
                    on:change=move |e| ed.zoom.set(event_target_value(&e).parse().ok())
                >
                    {zooms}
                </select>
            </div>
        </div>
    }
}
