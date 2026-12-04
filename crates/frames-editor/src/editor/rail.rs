//! The left icon rail and its panels: Items, Brand, Settings, Media.

use super::{
    fields::{Accept, MediaLibrary},
    model,
    props::{BrandPanel, Filters, SettingsPanel},
    state::{Editor, Sel},
    tree::Tree,
};
use crate::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Items,
    Brand,
    Settings,
    Media,
}

impl Panel {
    fn label(self) -> &'static str {
        match self {
            Panel::Items => "Sections",
            Panel::Brand => "Brand",
            Panel::Settings => "Settings",
            Panel::Media => "Media",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Panel::Items => "items",
            Panel::Brand => "brands",
            Panel::Settings => "settings",
            Panel::Media => "media",
        }
    }
}

/// The rail. Clicking an icon shows its panel; clicking it again closes it.
#[component]
pub fn Rail(
    open: RwSignal<Option<Panel>>,
    /// A welcome screen: its sections are guests.
    guests: bool,
) -> impl IntoView {
    let buttons = [Panel::Items, Panel::Brand, Panel::Settings, Panel::Media]
        .into_iter()
        .map(|p| {
            let label = if guests && p == Panel::Items {
                "Guests"
            } else {
                p.label()
            };
            view! {
                <button
                    type="button"
                    class="fx-rail-btn"
                    class:on=move || open.get() == Some(p)
                    aria-pressed=move || (open.get() == Some(p)).to_string()
                    title=label
                    on:click=move |_| {
                        open.update(|o| *o = if *o == Some(p) { None } else { Some(p) })
                    }
                >
                    <Icon name=p.icon() />
                    <span>{label}</span>
                </button>
            }
        })
        .collect_view();
    view! { <nav class="fx-rail" aria-label="Panels">{buttons}</nav> }
}

#[component]
pub fn RailPanel(ed: Editor, panel: Panel) -> impl IntoView {
    let guests = ed.frame.with_untracked(super::model::is_welcome);
    let label = if guests && panel == Panel::Items {
        "Guests"
    } else {
        panel.label()
    };
    let body = match panel {
        Panel::Items => view! {
            <Tree ed />
            {ed.frame
                .with_untracked(|f| f.showcase.kind == frames_core::ShowKind::Products)
                .then(|| view! { <Filters ed /> })}
        }
        .into_any(),
        Panel::Brand => view! { <BrandPanel ed /> }.into_any(),
        Panel::Settings => view! { <SettingsPanel ed /> }.into_any(),
        Panel::Media => view! { <MediaPanel ed /> }.into_any(),
    };
    view! {
        <aside class="fx-pane fx-pane-rail" aria-label=label>
            <h2 class="fx-props-title">{label}</h2>
            {body}
        </aside>
    }
}

/// The media library: a click adds the file to the selected item; a picture can also be dragged
/// onto a card or an item's pictures.
#[component]
fn MediaPanel(ed: Editor) -> impl IntoView {
    let selected = move || match ed.valid_sel() {
        Sel::Item(id) | Sel::Attach(id, _) | Sel::Media(id, _) => Some(id),
        _ => None,
    };
    // A welcome screen's pictures are chosen in the right panel; here files are only added.
    let guests = ed.frame.with_untracked(super::model::is_welcome);
    let hint = move || {
        if guests {
            "Choose the client logo and background picture in the panel on the right."
        } else if selected().is_some() {
            "Click a file to add it to the selected section, or drag a picture onto one."
        } else {
            "Drag a picture onto a card, or select a section and click a file."
        }
    };
    view! {
        <p class="fx-hint" role="status">{hint}</p>
        <MediaLibrary
            kinds=ed.kinds
            accept=Accept::Any
            on_pick=Callback::new(move |media| {
                if let Some(id) = selected().filter(|_| !guests) {
                    ed.edit("", |f| model::add_media(f, id, media));
                }
            })
        />
    }
}
