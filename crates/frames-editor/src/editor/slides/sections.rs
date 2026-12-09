//! The right panel opened by "Section" in the menu bar: the slide's sections, each with its title
//! (the section slide's name) and a button that opens it.

use super::{slider, State};
use frames_core::Section;
use leptos::{html, prelude::*};
use uuid::Uuid;

const TITLE_MAX: usize = 60;

pub(super) fn panel(state: State) -> impl IntoView {
    let close = move || state.side.set(None);
    // The section being renamed, if any.
    let editing = RwSignal::new(None::<Uuid>);
    // A highlight belongs to this panel and to this slide.
    Effect::new(move |_| {
        state.at.track();
        state.lit.set(Vec::new());
    });
    on_cleanup(move || {
        let _ = state.lit.try_set(Vec::new());
    });
    let rows = move || {
        let at = state.at.get();
        let groups = state.deck.with(|d| {
            d.section_groups(at)
                .into_iter()
                .map(|g| {
                    let rows = g
                        .sections
                        .into_iter()
                        .map(|s| {
                            let name = s.name.clone();
                            (s, name)
                        })
                        .collect::<Vec<_>>();
                    (g.name, rows)
                })
                .collect::<Vec<_>>()
        });
        if groups.is_empty() {
            return view! {
                <p class="fx-hint">
                    "No sections on this slide yet. Add a card to a block, or select items, right-click and choose Make this a section."
                </p>
            }
            .into_any();
        }
        groups
            .into_iter()
            .map(|(heading, list)| {
                let rows = list
                    .into_iter()
                    .map(|(section, name)| row(state, editing, section, name))
                    .collect_view();
                view! {
                    <h3 class="sd-section-group">{heading}</h3>
                    {rows}
                }
            })
            .collect_view()
            .into_any()
    };
    view! {
        <aside class="sd-panel sd-frame" aria-label="Sections">
            {slider::heading("Sections", close)}
            <div class="sd-sections">{rows}</div>
        </aside>
    }
}

/// One section: its title (double-click to rename the section slide), and Open.
fn row(
    state: State,
    editing: RwSignal<Option<Uuid>>,
    section: Section,
    name: String,
) -> impl IntoView {
    let (slide, card) = (section.slide, section.card.is_some());
    // A card is outlined by its own id, other sections by their items.
    let items = match section.card {
        Some(card) => vec![card],
        None => section.items,
    };
    let key = items[0];
    let lit_items = items.clone();
    let apart = items.clone();
    let renamed = StoredValue::new(items.clone());
    let mine = items.clone();
    let field = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(f) = field.get() {
            let _ = f.focus();
            f.select();
        }
    });
    let commit = move |words: String| {
        // Enter and the blur it causes are one rename.
        if editing.get_untracked() == Some(key) {
            editing.set(None);
            // A card's row names its section slide; a section's own name is its own.
            match slide.filter(|_| card) {
                Some(slide) => state.rename_slide(slide, &words),
                None => state.rename_section(&renamed.get_value(), &words),
            }
        }
    };
    let title = {
        let name = name.clone();
        move || {
            if editing.get() == Some(key) {
                view! {
                    <input
                        class="fx-input"
                        node_ref=field
                        maxlength=TITLE_MAX.to_string()
                        aria-label="Section title"
                        prop:value=name.clone()
                        on:click=|e| e.stop_propagation()
                        on:blur=move |e| commit(event_target_value(&e))
                        on:keydown=move |e| match e.key().as_str() {
                            "Enter" => {
                                e.prevent_default();
                                commit(event_target_value(&e));
                            }
                            "Escape" => {
                                e.prevent_default();
                                e.stop_propagation();
                                editing.set(None);
                            }
                            _ => {}
                        }
                    />
                }
                .into_any()
            } else {
                view! {
                    <span
                        class="sd-section-title"
                        title="Double-click to rename"
                        on:dblclick=move |_| editing.set(Some(key))
                    >
                        {name.clone()}
                    </span>
                }
                .into_any()
            }
        }
    };
    view! {
        <div
            class="sd-section-row"
            class:on=move || state.lit.with(|l| *l == mine)
            on:click=move |_| state.lit.set(lit_items.clone())
        >
            {title}
            {slide
                .map(|slide| {
                    view! {
                        <button
                            type="button"
                            class="fx-btn fx-btn-sm"
                            on:click=move |e| {
                                e.stop_propagation();
                                state.open_slide(slide);
                            }
                        >
                            "Open"
                        </button>
                    }
                })}
            {(!card)
                .then(|| {
                    view! {
                        <button
                            type="button"
                            class="fx-btn fx-btn-sm"
                            on:click=move |e| {
                                e.stop_propagation();
                                state.ungroup_section(&apart);
                            }
                        >
                            "Ungroup section"
                        </button>
                    }
                })}
        </div>
    }
}
