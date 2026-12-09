//! The right panel for a case study: every one listed, and all the selected one's words and
//! pictures, so nothing has to be found on the wheel.

use super::{slider::heading, Pick, State};
use crate::{editor::touch::slide_thumb, ui};
use frames_core::{CardField, ShowKind};
use frames_render::MediaKinds;
use leptos::prelude::*;
use uuid::Uuid;

const FIELDS: [(&str, CardField); 14] = [
    ("Title", CardField::Title),
    ("Client", CardField::Client),
    ("Location", CardField::Location),
    ("Challenge", CardField::Challenge),
    ("Approach", CardField::Approach),
    ("Solution", CardField::Solution),
    ("Number 1", CardField::ResultValue(0)),
    ("Number 1 means", CardField::ResultLabel(0)),
    ("Number 2", CardField::ResultValue(1)),
    ("Number 2 means", CardField::ResultLabel(1)),
    ("Number 3", CardField::ResultValue(2)),
    ("Number 3 means", CardField::ResultLabel(2)),
    ("Quote", CardField::Quote),
    ("Who said it", CardField::QuoteBy),
];

/// The selected card, if the slide shown is a case study wheel that has it.
pub(super) fn selected(state: State) -> Option<Uuid> {
    let id = state.card.get()?;
    let slide = state.slide()?;
    let block = slide.block()?;
    (block.kind == ShowKind::CaseStudies && block.card(id).is_some()).then_some(id)
}

pub(super) fn panel(state: State, id: Uuid, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    // Only a change of names redraws the list.
    let names = Memo::new(move |_| {
        state
            .slide()
            .and_then(|s| s.block().cloned())
            .map(|b| {
                b.cards
                    .iter()
                    .map(|c| (c.id, c.title.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let list = move || {
        names
            .get()
            .into_iter()
            .enumerate()
            .map(|(n, (case, title))| {
                let title = if title.trim().is_empty() {
                    "Untitled".to_string()
                } else {
                    title
                };
                view! {
                    <button type="button" class="sd-case" class:on=case == id
                        on:click=move |_| state.card.set(Some(case))>
                        {format!("{} · {title}", n + 1)}
                    </button>
                }
            })
            .collect_view()
    };
    let fields = FIELDS
        .iter()
        .map(|&(label, field)| field_box(state, id, label, field))
        .collect_view();
    let card = move || {
        state
            .slide()
            .and_then(|s| s.block().and_then(|b| b.card(id).cloned()))
    };
    let files = Memo::new(move |_| {
        card()
            .and_then(|c| c.open)
            .map(|d| {
                d.media
                    .iter()
                    .map(|m| (m.id, m.map.is_some()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let thumbs = move || {
        files
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (media, map))| {
                view! {
                    <div class="sd-case-pic">
                        {slide_thumb(media, map, kinds)}
                        <button type="button" class="fx-icon-btn" title="Remove" aria-label="Remove"
                            on:click=move |_| state.change_card(id, |c| {
                                if let Some(d) = &mut c.open {
                                    if i < d.media.len() {
                                        d.media.remove(i);
                                    }
                                }
                            })>
                            "×"
                        </button>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <aside class="sd-panel fx-pane-props" aria-label="Case study">
            {heading("Case study", move || state.card.set(None))}
            <div class="sd-cases">{list}</div>
            <div class="sd-case-actions">
                <ui::Button small=true on:click=move |_| state.add_card_after()>"+ Add"</ui::Button>
                <ui::Button small=true on:click=move |_| state.duplicate_card()>"Duplicate"</ui::Button>
                <ui::Button small=true on:click=move |_| state.remove_card()>"Delete"</ui::Button>
            </div>
            <h3 class="sd-case-title">"Pictures and videos"</h3>
            <div class="sd-items">{thumbs}</div>
            <ui::Button small=true on:click=move |_| state.picking.set(Some(Pick::CasePicture(id)))>
                "+ Picture or video"
            </ui::Button>
            {fields}
        </aside>
    }
}

/// One of the case study's words. Kept on leaving the box, or when the panel goes away.
fn field_box(state: State, id: Uuid, label: &'static str, field: CardField) -> impl IntoView {
    let typed = StoredValue::new(None::<String>);
    let keep = move || {
        let Some(words) = typed.try_update_value(Option::take).flatten() else {
            return;
        };
        state.change(|d, at| {
            d.set_card_words(at, id, field, words);
            at
        });
    };
    on_cleanup(keep);
    let value = move || {
        state
            .slide()
            .and_then(|s| s.block().and_then(|b| b.words(id, field, "")))
            .unwrap_or_default()
    };
    let limit = field.limit().to_string();
    let input = move |e| typed.set_value(Some(event_target_value(&e)));
    let control = if field.multiline() {
        view! {
            <textarea class="fx-input" rows="4" maxlength=limit prop:value=value
                on:input=input on:change=move |_| keep()></textarea>
        }
        .into_any()
    } else {
        view! {
            <input class="fx-input" type="text" maxlength=limit prop:value=value
                on:input=input on:change=move |_| keep() />
        }
        .into_any()
    };
    view! {
        <label class="sd-case-field">
            <span>{label}</span>
            {control}
        </label>
    }
}
