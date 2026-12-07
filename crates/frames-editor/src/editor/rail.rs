//! The left rail and its one panel: the sections.

use super::{props::Filters, state::Editor, tree::Tree};
use crate::icons::Icon;
use leptos::prelude::*;

fn label(ed_guests: bool) -> &'static str {
    if ed_guests {
        "Guests"
    } else {
        "Sections"
    }
}

/// The rail. Clicking the icon shows the panel; clicking it again closes it.
#[component]
pub fn Rail(
    open: RwSignal<bool>,
    /// A welcome screen: its sections are guests.
    guests: bool,
) -> impl IntoView {
    let label = label(guests);
    view! {
        <nav class="fx-rail" aria-label="Panels">
            <button
                type="button"
                class="fx-rail-btn"
                class:on=move || open.get()
                aria-pressed=move || open.get().to_string()
                title=label
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name="items" />
                <span>{label}</span>
            </button>
        </nav>
    }
}

#[component]
pub fn RailPanel(ed: Editor) -> impl IntoView {
    let label = label(ed.frame.with_untracked(super::model::is_welcome));
    view! {
        <aside class="fx-pane fx-pane-rail" aria-label=label>
            <h2 class="fx-props-title">{label}</h2>
            <Tree ed />
            {ed.frame
                .with_untracked(|f| f.showcase.kind == frames_core::ShowKind::Products)
                .then(|| view! { <Filters ed /> })}
        </aside>
    }
}
