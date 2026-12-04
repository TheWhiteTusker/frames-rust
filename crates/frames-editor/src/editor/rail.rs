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
            Panel::Items => "Items",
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

/// How long the pointer may be off the rail and its peeked panel before the panel goes.
const LINGER: std::time::Duration = std::time::Duration::from_millis(250);

/// The panel shown for a moment because the pointer is over its icon.
#[derive(Clone, Copy)]
pub struct Peek<P: Copy + Send + Sync + 'static = Panel> {
    panel: RwSignal<Option<P>>,
    /// Counts what the pointer has done, so an old departure doesn't close a newer visit.
    turn: StoredValue<u32>,
}

impl<P: Copy + Send + Sync + 'static> Peek<P> {
    pub fn new() -> Self {
        Self {
            panel: RwSignal::new(None),
            turn: StoredValue::new(0),
        }
    }

    pub(super) fn shown(self) -> Option<P> {
        self.panel.get()
    }

    pub(super) fn stay(self) {
        self.turn.update_value(|t| *t += 1);
    }

    pub(super) fn show(self, panel: P) {
        self.stay();
        self.panel.set(Some(panel));
    }

    pub(super) fn leave(self) {
        self.stay();
        let mine = self.turn.get_value();
        set_timeout(
            move || {
                // A box or list being used in the panel keeps it there.
                let busy = document()
                    .active_element()
                    .filter(|el| matches!(el.tag_name().as_str(), "INPUT" | "SELECT" | "TEXTAREA"))
                    .and_then(|el| el.closest(".fx-peek").ok().flatten())
                    .is_some();
                if !busy && self.turn.try_get_value() == Some(mine) {
                    let _ = self.panel.try_set(None);
                }
            },
            LINGER,
        );
    }

    pub(super) fn close(self) {
        self.stay();
        self.panel.set(None);
    }
}

/// The rail. Resting on an icon peeks its panel; clicking pins it, and clicking it again closes it.
#[component]
pub fn Rail(open: RwSignal<Option<Panel>>, peek: Peek) -> impl IntoView {
    let buttons = [Panel::Items, Panel::Brand, Panel::Settings, Panel::Media]
        .into_iter()
        .map(|p| {
            view! {
                <button
                    type="button"
                    class="fx-rail-btn"
                    class:on=move || open.get() == Some(p)
                    aria-pressed=move || (open.get() == Some(p)).to_string()
                    on:mouseenter=move |_| peek.show(p)
                    on:click=move |_| {
                        peek.close();
                        open.update(|o| *o = if *o == Some(p) { None } else { Some(p) })
                    }
                >
                    <Icon name=p.icon() />
                    <span>{p.label()}</span>
                </button>
            }
        })
        .collect_view();
    view! { <nav class="fx-rail" aria-label="Panels" on:mouseleave=move |_| peek.leave()>{buttons}</nav> }
}

/// The peeked panel, floating over the canvas. It stays while the pointer is on it.
#[component]
pub fn PeekPanel(ed: Editor, open: RwSignal<Option<Panel>>, peek: Peek) -> impl IntoView {
    let shown = Memo::new(move |_| peek.panel.get().filter(|p| open.get() != Some(*p)));
    move || {
        shown.get().map(|p| {
            view! {
                <div
                    class="fx-peek"
                    on:mouseenter=move |_| peek.stay()
                    on:mouseleave=move |_| peek.leave()
                    // A picture dragged out of it has landed.
                    on:dragend=move |_| peek.close()
                >
                    <RailPanel ed panel=p />
                </div>
            }
        })
    }
}

#[component]
pub fn RailPanel(ed: Editor, panel: Panel) -> impl IntoView {
    let body = match panel {
        Panel::Items => view! {
            <Tree ed />
            <Filters ed />
        }
        .into_any(),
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

/// The media library: a click adds the file to the selected item; a picture can also be dragged
/// onto a card or an item's pictures.
#[component]
fn MediaPanel(ed: Editor) -> impl IntoView {
    let selected = move || match ed.valid_sel() {
        Sel::Item(id) | Sel::Attach(id, _) => Some(id),
        _ => None,
    };
    let hint = move || {
        if selected().is_some() {
            "Click a file to add it to the selected item, or drag a picture onto one."
        } else {
            "Drag a picture onto a card, or select an item and click a file."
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
