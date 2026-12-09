//! The pages bar under the canvas: a picture of each page, adding and ordering them, how long
//! each stays up, and the zoom. It looks and works like the screens bar of the other editor.

use super::{carries, state::DEd};
use crate::{editor::overlays::ZoomBar, icons::Icon};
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
        // This page's own buttons, under its thumbnail.
        let act =
            move |icon: &'static str, label: &'static str, off: Signal<bool>, run: fn(DEd)| {
                view! {
                    <button
                        type="button"
                        class="fx-strip-act"
                        title=label
                        aria-label=label
                        disabled=move || off.get()
                        on:click=move |_| {
                            ed.show_page(index.get_untracked());
                            run(ed);
                        }
                    >
                        <Icon name=icon />
                    </button>
                }
            };
        let button = view! {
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
        };
        view! {
            <div class="fx-strip-cell" class:on=move || ed.page_ix() == index.get()>
                {button}
                <span class="fx-strip-acts">
                    {act(
                        "copy",
                        "Duplicate page (Ctrl+Shift+D)",
                        Signal::derive(|| false),
                        |ed| ed.duplicate_page(),
                    )}
                    {act(
                        "trash",
                        "Delete page (Ctrl+Delete)",
                        Signal::derive(move || ids.with(Vec::len) < 2),
                        |ed| ed.delete_page(),
                    )}
                </span>
            </div>
        }
    };
    let cycles = Memo::new(move |_| ed.frame.with(|f| f.interaction) == Interaction::AutoPlay);
    let secs = move || {
        let at = ed.page_ix();
        ed.frame.with(|f| f.secs_for(at)).to_string()
    };
    let size = Signal::derive(move || {
        let at = ed.page_ix() + 1;
        format!("Page {at} of {} · {width} × {height}", ids.with(Vec::len))
    });
    view! {
        <div class="fx-strip" role="tablist" aria-label="Pages">
            <For each=move || ids.get() key=|id| *id children=thumb />
            <div class="fx-strip-cell">
                <button
                    type="button"
                    class="fx-strip-item fx-strip-add"
                    title="Add page (Ctrl+M)"
                    aria-label="Add page"
                    on:click=move |_| ed.add_page()
                >
                    <span class="fx-strip-thumb">"+"</span>
                    <span class="fx-strip-name">"Add page"</span>
                </button>
            </div>
        </div>
        <Show when=move || cycles.get()>
            <div class="dc-pages-tools">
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
            </div>
        </Show>
        <ZoomBar zoom=ed.zoom size />
    }
}
