//! The left icon rail and the panel it pins open: Items, Styles, Brand, Settings, Media.

use super::{
    fields::{Accept, MediaLibrary},
    model,
    props::{BrandPanel, Filters, SettingsPanel, StylePicker},
    state::{Editor, Sel},
    tree::Tree,
};
use crate::icons::Icon;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Items,
    Styles,
    Brand,
    Settings,
    Media,
}

impl Panel {
    fn label(self) -> &'static str {
        match self {
            Panel::Items => "Items",
            Panel::Styles => "Styles",
            Panel::Brand => "Brand",
            Panel::Settings => "Settings",
            Panel::Media => "Media",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Panel::Items => "items",
            Panel::Styles => "styles",
            Panel::Brand => "brands",
            Panel::Settings => "settings",
            Panel::Media => "media",
        }
    }
}

/// The rail. Clicking an icon pins its panel open; clicking it again closes it.
#[component]
pub fn Rail(open: RwSignal<Option<Panel>>, timeline: bool) -> impl IntoView {
    let buttons = [
        Panel::Items,
        Panel::Styles,
        Panel::Brand,
        Panel::Settings,
        Panel::Media,
    ]
    .into_iter()
    // Only a timeline has styles to choose from.
    .filter(|p| timeline || *p != Panel::Styles)
    .map(|p| {
        view! {
            <button
                type="button"
                class="fx-rail-btn"
                class:on=move || open.get() == Some(p)
                aria-pressed=move || (open.get() == Some(p)).to_string()
                on:click=move |_| {
                    open.update(|o| *o = if *o == Some(p) { None } else { Some(p) })
                }
            >
                <Icon name=p.icon() />
                <span>{p.label()}</span>
            </button>
        }
    })
    .collect_view();
    view! { <nav class="fx-rail" aria-label="Panels">{buttons}</nav> }
}

#[component]
pub fn RailPanel(ed: Editor, panel: Panel) -> impl IntoView {
    let body = match panel {
        Panel::Items => view! {
            <Tree ed />
            <Filters ed />
        }
        .into_any(),
        Panel::Styles => view! { <StylePicker ed /> }.into_any(),
        Panel::Brand => view! { <BrandPanel ed /> }.into_any(),
        Panel::Settings => view! { <SettingsPanel ed /> }.into_any(),
        Panel::Media => view! { <MediaPanel ed /> }.into_any(),
    };
    view! {
        <aside class="fx-pane fx-pane-rail" aria-label=panel.label()>
            <h2 class="fx-props-title">{panel.label()}</h2>
            {body}
        </aside>
    }
}

/// The media library: a click adds the file to the selected item.
#[component]
fn MediaPanel(ed: Editor) -> impl IntoView {
    let selected = move || match ed.valid_sel() {
        Sel::Item(id) | Sel::Attach(id, _) => Some(id),
        _ => None,
    };
    let hint = move || {
        if selected().is_some() {
            "Click a file to add it to the selected item."
        } else {
            "Select an item first, then click a file to add it."
        }
    };
    view! {
        <p class="fx-hint" role="status">{hint}</p>
        <MediaLibrary
            kinds=ed.kinds
            accept=Accept::Any
            on_pick=Callback::new(move |media| {
                if let Some(id) = selected() {
                    ed.edit("", |f| model::add_media(f, id, media));
                }
            })
        />
    }
}
