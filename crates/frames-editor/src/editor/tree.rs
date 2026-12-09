//! The list of items in the Items panel: it lists and selects, and nothing is edited here.

use super::{
    model, props,
    state::{Editor, Sel},
};
use crate::icons::Icon;
use leptos::prelude::*;
use uuid::Uuid;

/// Selects a section and brings it into view on the canvas.
#[derive(Clone, Copy)]
pub struct ShowSection(pub Callback<Uuid>);

/// Selects an attachment and shows its section's screen.
#[derive(Clone, Copy)]
pub struct ShowAttachment(pub Callback<Sel>);

#[component]
fn Row(
    ed: Editor,
    sel: Sel,
    #[prop(into)] label: Signal<String>,
    /// Set on item rows, which can be dragged to reorder.
    #[prop(optional)]
    item: Option<Uuid>,
    /// The section whose attachments are listed under it.
    open: RwSignal<Option<Uuid>>,
) -> impl IntoView {
    let show = use_context::<ShowSection>();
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
                aria-expanded=item.map(|id| move || (open.get() == Some(id)).to_string())
                aria-current=move || (ed.valid_sel() == sel).then_some("true")
                title=item.map(|_| "← → other sections · Alt+← → reorder · Ctrl+D duplicate · Del delete · Esc deselect")
                // A click on the open section closes it; on another, opens that one instead.
                on:click=move |_| match (item, show) {
                    (Some(id), _) if open.get_untracked() == Some(id) => open.set(None),
                    (Some(id), Some(show)) => {
                        show.0.run(id);
                        open.set(Some(id));
                    }
                    _ => ed.select(sel),
                }
            >
                {move || label.get()}
            </button>
        </li>
    }
}

/// A welcome screen's guest: selected, dragged to reorder, or removed.
#[component]
fn GuestRow(ed: Editor, id: Uuid, label: String) -> impl IntoView {
    let sel = Sel::Item(id);
    view! {
        <li
            class="fx-tree-row"
            draggable="true"
            on:dragstart=move |e: leptos::ev::DragEvent| {
                if let Some(dt) = e.data_transfer() {
                    let _ = dt.set_data("text/plain", &id.to_string());
                    ed.dragging.set(Some(id));
                }
            }
            on:dragend=move |_| ed.dragging.set(None)
            on:dragover=move |e: leptos::ev::DragEvent| {
                if ed.dragging.get_untracked().is_some() {
                    e.prevent_default();
                }
            }
            on:drop=move |e: leptos::ev::DragEvent| {
                e.prevent_default();
                if let Some(from) = ed.dragging.get_untracked() {
                    if from != id {
                        ed.edit("", |f| model::move_onto(f, from, id));
                    }
                }
                ed.dragging.set(None);
            }
            class:fx-tree-selected=move || ed.valid_sel() == sel
        >
            <span class="fx-drag" title="Drag to reorder"><Icon name="drag" /></span>
            <button
                type="button"
                class="fx-tree-main"
                aria-current=move || (ed.valid_sel() == sel).then_some("true")
                on:click=move |_| ed.select(sel)
            >
                {label}
            </button>
            <span class="fx-tree-actions">
                <button
                    type="button"
                    class="fx-icon-btn"
                    title="Remove guest"
                    aria-label="Remove guest"
                    on:click=move |_| {
                        ed.edit("", |f| model::remove_item(f, id));
                        ed.select(Sel::Main);
                    }
                >
                    <Icon name="trash" />
                </button>
            </span>
        </li>
    }
}

/// One attachment under its open section: a small picture or icon, and its title or kind.
#[component]
fn AttachmentRow(
    ed: Editor,
    sel: Sel,
    id: Uuid,
    /// Its place among the section's pictures and videos; those can be dragged to reorder.
    #[prop(optional_no_strip)]
    picture: Option<usize>,
    thumb: AnyView,
    #[prop(into)] label: String,
    dragged: StoredValue<Option<usize>>,
) -> impl IntoView {
    let show = use_context::<ShowAttachment>();
    view! {
        <li
            class="fx-tree-row fx-tree-att"
            class:fx-tree-selected=move || ed.valid_sel() == sel
            draggable=picture.map(|_| "true")
            on:dragstart=move |e: leptos::ev::DragEvent| {
                dragged.set_value(picture);
                if let Some(dt) = e.data_transfer() {
                    let _ = dt.set_data("text/plain", "attachment");
                }
            }
            on:dragover=move |e: leptos::ev::DragEvent| {
                if picture.is_some() && dragged.get_value().is_some() {
                    e.prevent_default();
                }
            }
            on:drop=move |e: leptos::ev::DragEvent| {
                e.prevent_default();
                if let (Some(from), Some(to)) = (dragged.get_value(), picture) {
                    if from != to {
                        props::move_picture(ed, id, from, to);
                    }
                }
                dragged.set_value(None);
            }
        >
            <button
                type="button"
                class="fx-tree-main"
                aria-current=move || (ed.valid_sel() == sel).then_some("true")
                title=label.clone()
                on:click=move |_| match show {
                    Some(show) => show.0.run(sel),
                    None => ed.select(sel),
                }
            >
                <span class="fx-tree-thumb">{thumb}</span>
                <span class="fx-tree-name">{label.clone()}</span>
            </button>
        </li>
    }
}

/// The rows under an open section, in the order of the right panel's attachments row.
fn attachment_rows(ed: Editor, id: Uuid, dragged: StoredValue<Option<usize>>) -> AnyView {
    let named = |title: &str, kind: &str| {
        if title.trim().is_empty() {
            kind.to_string()
        } else {
            title.to_string()
        }
    };
    let Some((media, others)) = ed.read_detail(id, |d| {
        let media: Vec<_> = d
            .media
            .iter()
            .map(|m| (m.id, m.map.is_some(), m.rotate, m.title.clone()))
            .collect();
        let others: Vec<_> = d
            .attachments
            .iter()
            .map(|a| named(a.words().0, model::attachment_name(a)))
            .collect();
        (media, others)
    }) else {
        return ().into_any();
    };
    if media.is_empty() && others.is_empty() {
        return view! { <li class="fx-tree-empty">"No attachments yet"</li> }.into_any();
    }
    let pictures = media
        .into_iter()
        .enumerate()
        .map(|(i, (file, map, rotate, title))| {
            let video = ed
                .kinds
                .with(|k| k.0.get(&file).is_some_and(|m| m.starts_with("video/")));
            let (thumb, kind) = if map {
                (view! { <Icon name="map" /> }.into_any(), "Map")
            } else if video {
                (view! { <Icon name="video" /> }.into_any(), "Video")
            } else {
                let style = format!("transform:rotate({rotate}deg)");
                let src = frames_render::api_url(&format!("/media/{file}"));
                (
                    view! { <img src=src alt="" draggable="false" style=style /> }.into_any(),
                    "Picture",
                )
            };
            let label = named(&title, kind);
            view! {
                <AttachmentRow ed id sel=Sel::Media(id, i) picture=Some(i) thumb label dragged />
            }
        })
        .collect_view();
    let others = others
        .into_iter()
        .enumerate()
        .map(|(n, label)| {
            let thumb = view! { <Icon name="shapes" /> }.into_any();
            view! { <AttachmentRow ed id sel=Sel::Attach(id, n) thumb label dragged /> }
        })
        .collect_view();
    view! { {pictures} {others} }.into_any()
}

/// The Items panel: every section, dragged by its handle to reorder; one at a time opens to list
/// its attachments.
#[component]
pub fn Tree(ed: Editor) -> impl IntoView {
    let ids = Memo::new(move |_| ed.frame.with(model::items));
    let open = RwSignal::new(None::<Uuid>);
    // Whatever selects a section or attachment, here or elsewhere, opens that section.
    let chosen = Memo::new(move |_| ed.valid_sel());
    Effect::new(move |_| {
        if let Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _) = chosen.get() {
            open.set(Some(id));
        }
    });
    let dragged = StoredValue::new(None::<usize>);

    let guests = ed.frame.with_untracked(model::is_welcome);
    let full = move || ed.frame.with(model::guests_full);

    let items = move || {
        ids.get()
            .into_iter()
            .map(|(id, label)| {
                if guests {
                    return view! { <GuestRow ed id label /> }.into_any();
                }
                let attachments =
                    move || (open.get() == Some(id)).then(|| attachment_rows(ed, id, dragged));
                view! {
                    <Row ed sel=Sel::Item(id) label=label item=id open />
                    {attachments}
                }
                .into_any()
            })
            .collect_view()
    };

    let add = move |_| {
        let mut made = Uuid::nil();
        ed.edit("", |f| made = model::add_item(f));
        ed.select(Sel::Item(made));
    };

    view! {
        <nav class="fx-tree" aria-label=if guests { "Guests" } else { "Sections" }>
            <ul class="fx-tree-list">{items}</ul>
            <crate::ui::Button class="fx-tree-add" on:click=add attr:disabled=full>
                <Icon name="plus" />
                {if guests { "Add guest" } else { "Add section" }}
            </crate::ui::Button>
        </nav>
    }
}
