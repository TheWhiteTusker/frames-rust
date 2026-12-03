//! The map dialog: search for a place, name it, and save the view as a picture in the item's media.
//! The map itself is MapLibre, driven by `vendor/frames-map.js`.

use super::{
    fields::{Accept, MediaField},
    state::Editor,
};
use crate::{api, dialogs::Modal};
use frames_core::{MapView, MediaRef};
use leptos::{
    html,
    prelude::*,
    task::spawn_local,
    wasm_bindgen::{JsCast, JsValue},
};
use serde_json::json;
use uuid::Uuid;
use wasm_bindgen_futures::JsFuture;

/// Calls a method of a JavaScript object.
fn call(target: &JsValue, name: &str, args: &[JsValue]) -> Result<JsValue, String> {
    let said = |e: JsValue| {
        js_sys::Reflect::get(&e, &"message".into())
            .ok()
            .and_then(|m| m.as_string())
            .unwrap_or_else(|| "The map could not be loaded".into())
    };
    let method: js_sys::Function = js_sys::Reflect::get(target, &name.into())
        .map_err(said)?
        .dyn_into()
        .map_err(said)?;
    let list = args.iter().collect::<js_sys::Array>();
    js_sys::Reflect::apply(&method, target, &list).map_err(said)
}

/// Waits for what a method promised.
async fn wait(promise: Result<JsValue, String>) -> Result<JsValue, String> {
    JsFuture::from(js_sys::Promise::from(promise?))
        .await
        .map_err(|e| {
            js_sys::Reflect::get(&e, &"message".into())
                .ok()
                .and_then(|m| m.as_string())
                .unwrap_or_else(|| "The map could not be loaded".into())
        })
}

#[derive(serde::Deserialize)]
struct Saved {
    id: Uuid,
    view: MapView,
}

/// A new map for an item, or (with `at`) the one at that place in its media.
#[component]
pub fn MapDialog(
    ed: Editor,
    item: Uuid,
    at: Option<usize>,
    on_close: Callback<()>,
) -> impl IntoView {
    let was: Option<MapView> = at.and_then(|i| {
        ed.frame.with_untracked(|f| {
            super::model::detail(f, item).and_then(|d| d.media.get(i)?.map.clone())
        })
    });
    let editing = was.is_some();
    let start = was.clone().unwrap_or_default();

    let heading = RwSignal::new(start.heading.clone());
    let subheading = RwSignal::new(start.subheading.clone());
    let pin_label = RwSignal::new(start.pin_label.clone());
    let address = RwSignal::new(start.address.clone());
    let line = RwSignal::new(start.line.clone());
    let photo = RwSignal::new(start.photo);
    // What a search result last filled in, so typing of your own is never overwritten.
    let filled = StoredValue::new((String::new(), String::new(), String::new()));

    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<Vec<api::Place>>);
    let searching = RwSignal::new(false);
    let pinned = RwSignal::new(editing);
    let ready = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let (width, height, theme) = ed
        .frame
        .with_untracked(|f| (f.width, f.height, f.theme.clone()));
    let options = json!({
        "frameWidth": width,
        "frameHeight": height,
        "label": start.pin_label,
        "view": was,
        "colours": {
            "bg": theme.background,
            "text": theme.text,
            "accent": theme.accent,
            "accentText": theme.accent_text,
        },
    })
    .to_string();

    let area = NodeRef::<html::Div>::new();
    let map = StoredValue::new_local(None::<JsValue>);
    Effect::new(move |opened: Option<bool>| {
        if opened == Some(true) {
            return true;
        }
        let Some(el) = area.get() else { return false };
        let options = options.clone();
        spawn_local(async move {
            let found = match js_sys::Reflect::get(&window(), &"framesMap".into()) {
                Ok(library) => wait(call(&library, "open", &[el.into(), options.into()])).await,
                Err(_) => Err("The map could not be loaded".into()),
            };
            match found {
                // The dialog may have been closed while the map was loading.
                Ok(handle) => match map.try_update_value(|m| *m = Some(handle.clone())) {
                    Some(()) => ready.set(true),
                    None => drop(call(&handle, "close", &[])),
                },
                Err(e) => drop(error.try_set(Some(e))),
            }
        });
        true
    });
    on_cleanup(move || {
        if let Some(handle) = map.try_get_value().flatten() {
            let _ = call(&handle, "close", &[]);
        }
    });

    let search = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        let q = query.get_untracked().trim().to_string();
        if q.is_empty() || searching.get_untracked() {
            return;
        }
        searching.set(true);
        error.set(None);
        spawn_local(async move {
            let found = api::geocode(&q).await;
            let _ = searching.try_set(false);
            match found {
                Ok(list) => drop(results.try_set(Some(list))),
                Err(e) => drop(error.try_set(Some(e))),
            }
        });
    };

    let choose = move |place: api::Place| {
        if !place.installed {
            error.set(Some("Map data for this area isn't installed yet.".into()));
            return;
        }
        error.set(None);
        let (h, p, a) = filled.get_value();
        let take = |field: RwSignal<String>, last: &str, new: &str| {
            let now = field.get_untracked();
            if now.is_empty() || now == last {
                field.set(new.to_string());
            }
        };
        take(heading, &h, &place.name);
        take(pin_label, &p, &place.name);
        take(address, &a, &place.address);
        filled.set_value((
            place.name.clone(),
            place.name.clone(),
            place.address.clone(),
        ));
        let Some(handle) = map.get_value() else {
            return;
        };
        let found = serde_json::to_string(&place).unwrap_or_default();
        match call(
            &handle,
            "show",
            &[found.into(), pin_label.get_untracked().into()],
        ) {
            Ok(_) => {
                pinned.set(true);
                results.set(None);
            }
            Err(e) => error.set(Some(e)),
        }
    };

    let save = move |_| {
        let Some(handle) = map.get_value() else {
            return;
        };
        saving.set(true);
        error.set(None);
        spawn_local(async move {
            let saved = wait(call(&handle, "save", &[])).await.and_then(|v| {
                serde_json::from_str::<Saved>(&v.as_string().unwrap_or_default())
                    .map_err(|_| "The map could not be saved".to_string())
            });
            if saving.try_set(false).is_some() {
                // Closed while saving: nothing is added.
                return;
            }
            match saved {
                Ok(Saved { id, view }) => {
                    let view = MapView {
                        heading: heading.get_untracked().trim().to_string(),
                        subheading: subheading.get_untracked().trim().to_string(),
                        pin_label: pin_label.get_untracked().trim().to_string(),
                        address: address.get_untracked().trim().to_string(),
                        line: line.get_untracked().trim().to_string(),
                        photo: photo.get_untracked(),
                        ..view
                    };
                    ed.edit_detail("", item, |d| match at.and_then(|i| d.media.get_mut(i)) {
                        Some(m) => {
                            m.id = id;
                            m.map = Some(view);
                        }
                        None => d.media.push(MediaRef {
                            id,
                            headline: String::new(),
                            caption: String::new(),
                            map: Some(view),
                        }),
                    });
                    on_close.run(());
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    let remove = move |_| {
        ed.edit_detail("", item, |d| {
            if let Some(i) = at.filter(|i| *i < d.media.len()) {
                d.media.remove(i);
            }
        });
        on_close.run(());
    };

    let list = move || {
        results.get().map(|list| {
            if list.is_empty() {
                return view! { <p class="fx-hint">"Nothing found. Try fewer words."</p> }.into_any();
            }
            let rows = list
                .into_iter()
                .map(|place| {
                    let (name, full) = (place.name.clone(), place.address.clone());
                    view! {
                        <button type="button" class="fx-place" on:click=move |_| choose(place.clone())>
                            <strong>{name}</strong>
                            <small>{full}</small>
                        </button>
                    }
                })
                .collect_view();
            view! { <div class="fx-places">{rows}</div> }.into_any()
        })
    };

    let text = |label: &'static str, value: RwSignal<String>| {
        view! {
            <crate::ui::Field label=label>
                <crate::ui::Input
                    prop:value=move || value.get()
                    on:input=move |e| value.set(event_target_value(&e))
                />
            </crate::ui::Field>
        }
    };
    let shape = format!(
        "aspect-ratio:{width}/{height};width:min(100%, {:.1}vh)",
        62.0 * f64::from(width) / f64::from(height.max(1))
    );

    view! {
        <Modal title=if editing { "Edit map" } else { "Add a map" } on_close>
            <div class="fx-map-dialog">
                <div class="fx-map-side">
                    <form class="fx-map-search" on:submit=search>
                        <crate::ui::Input
                            attr:placeholder="Search for an address or place"
                            attr:aria-label="Search for an address or place"
                            prop:value=move || query.get()
                            on:input=move |e| query.set(event_target_value(&e))
                        />
                        <crate::ui::Button submit=true attr:disabled=move || searching.get() || !ready.get()>
                            {move || if searching.get() { "Searching…" } else { "Search" }}
                        </crate::ui::Button>
                    </form>
                    {list}
                    <div class="fx-map-box" style=shape>
                        <div class="fx-map-canvas" node_ref=area></div>
                        <span class="fx-map-credit">"© OpenStreetMap contributors"</span>
                    </div>
                </div>
                <div class="fx-map-fields">
                    {text("Heading", heading)}
                    {text("Subheading (optional)", subheading)}
                    <crate::ui::Field label="Pin label">
                        <crate::ui::Input
                            prop:value=move || pin_label.get()
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                pin_label.set(v.clone());
                                if let Some(handle) = map.get_value() {
                                    let _ = call(&handle, "label", &[v.into()]);
                                }
                            }
                        />
                    </crate::ui::Field>
                    <h3 class="fx-props-sub">"Pin card"</h3>
                    {text("Address", address)}
                    {text("One line of text", line)}
                    <MediaField
                        kinds=ed.kinds
                        label="Photo (optional)"
                        accept=Accept::Image
                        value=Signal::derive(move || photo.get())
                        on_set=Callback::new(move |v| photo.set(v))
                    />
                </div>
            </div>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                {editing
                    .then(|| {
                        view! {
                            <crate::ui::Button danger=true class="fx-actions-first" on:click=remove>
                                "Remove map"
                            </crate::ui::Button>
                        }
                    })}
                <crate::ui::Button on:click=move |_| on_close.run(())>"Cancel"</crate::ui::Button>
                <crate::ui::Button
                    kind=crate::ui::Kind::Primary
                    attr:disabled=move || !ready.get() || !pinned.get() || saving.get()
                    on:click=save
                >
                    {move || match (saving.get(), editing) {
                        (true, _) => "Saving…",
                        (false, true) => "Save map",
                        (false, false) => "Add to item",
                    }}
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
