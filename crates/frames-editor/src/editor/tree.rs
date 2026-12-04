//! The list of items in the Items panel.

use super::{
    model,
    state::{Editor, Sel},
};
use crate::icons::Icon;
use leptos::prelude::*;
use uuid::Uuid;

#[component]
fn Row(
    ed: Editor,
    sel: Sel,
    #[prop(into)] label: Signal<String>,
    #[prop(optional)] depth: u8,
    /// Set on item rows, which can be dragged to reorder.
    #[prop(optional)]
    item: Option<Uuid>,
) -> impl IntoView {
    view! {
        <li
            class="fx-tree-row"
            draggable=item.map(|_| "true")
            on:dragstart=move |e: leptos::ev::DragEvent| {
                if let (Some(id), Some(dt)) = (item, e.data_transfer()) {
                    let _ = dt.set_data("text/plain", &id.to_string());
                    ed.dragging.set(Some(id));
                }
            }
            on:dragend=move |_| ed.dragging.set(None)
            on:dragover=move |e: leptos::ev::DragEvent| {
                if item.is_some() && ed.dragging.get_untracked().is_some() {
                    e.prevent_default();
                }
            }
            on:drop=move |e: leptos::ev::DragEvent| {
                e.prevent_default();
                if let (Some(onto), Some(id)) = (item, ed.dragging.get_untracked()) {
                    if onto != id {
                        ed.edit("", |f| model::move_onto(f, id, onto));
                    }
                }
                ed.dragging.set(None);
            }
            class:fx-tree-selected=move || ed.valid_sel() == sel
            on:mouseenter=move |_| ed.hover.set(Some(sel))
            on:mouseleave=move |_| ed.hover.set(None)
        >
            {item.map(|_| view! { <span class="fx-drag" title="Drag to reorder"><Icon name="drag" /></span> })}
            <button
                type="button"
                class="fx-tree-main"
                style=format!("padding-left:calc(var(--space-3) + {depth} * var(--space-4))")
                aria-current=move || (ed.valid_sel() == sel).then_some("true")
                title=item.map(|_| "← → other items · Alt+← → reorder · Ctrl+D duplicate · Del delete · Esc deselect")
                on:click=move |_| ed.select(sel)
            >
                {move || label.get()}
            </button>
        </li>
    }
}

/// The Items panel: every item, dragged by its handle to reorder, with its attachments under it.
#[component]
pub fn Tree(ed: Editor) -> impl IntoView {
    let ids = Memo::new(move |_| ed.frame.with(model::items));

    let items = move || {
        ids.get()
            .into_iter()
            .map(|(id, label)| {
                let attachments = move || {
                    let names = ed
                        .read_detail(id, |d| {
                            d.attachments
                                .iter()
                                .map(model::attachment_name)
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    names
                        .into_iter()
                        .enumerate()
                        .map(|(n, name)| {
                            view! { <Row ed sel=Sel::Attach(id, n) label=name depth=2 /> }
                        })
                        .collect_view()
                };
                view! {
                    <Row ed sel=Sel::Item(id) label=label item=id />
                    {attachments}
                }
            })
            .collect_view()
    };

    let add = move |_| {
        let mut made = Uuid::nil();
        ed.edit("", |f| made = model::add_item(f));
        ed.select(Sel::Item(made));
    };

    view! {
        <nav class="fx-tree" aria-label="Items">
            <ul class="fx-tree-list">{items}</ul>
            <crate::ui::Button class="fx-tree-add" on:click=add>
                <Icon name="plus" />
                "Add item"
            </crate::ui::Button>
        </nav>
    }
}
