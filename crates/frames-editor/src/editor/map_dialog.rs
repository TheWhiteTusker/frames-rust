//! The map dialog: search for a place, name it, and save the view as a picture in the item's media.
//! The map itself is MapLibre, driven by `vendor/frames-map.js`.

use super::{
    fields::{Accept, MediaField},
    state::Editor,
};
use crate::{api, dialogs::Modal};
use frames_core::{MapPin, MapView, MediaRef};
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
    /// Where each pin is now, in order.
    pins: Vec<Position>,
}

#[derive(serde::Deserialize)]
struct Position {
    lat: f64,
    lon: f64,
}

/// The dialog's words for each pin, put where the map says the pins are. The first pin has its own
/// fields on the view; the others follow it.
fn with_pins(mut view: MapView, words: &[MapPin], at: &[(f64, f64)]) -> MapView {
    let mut pins = words.iter().zip(at).map(|(p, &(lat, lon))| MapPin {
        lat,
        lon,
        label: p.label.trim().to_string(),
        address: p.address.trim().to_string(),
        line: p.line.trim().to_string(),
        photo: p.photo,
    });
    if let Some(first) = pins.next() {
        view.pin_lat = first.lat;
        view.pin_lon = first.lon;
        view.pin_label = first.label;
        view.address = first.address;
        view.line = first.line;
        view.photo = first.photo;
    }
    view.more = pins.collect();
    view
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
    // The words of each pin (the map holds where they are), and the one the fields show.
    let pins = RwSignal::new(if editing { start.pins() } else { Vec::new() });
    let current = RwSignal::new(0usize);
    // The heading a search result filled in, so typing of your own is never overwritten.
    let filled = StoredValue::new(String::new());

    let query = RwSignal::new(String::new());
    let results = RwSignal::new(None::<Vec<api::Place>>);
    let searching = RwSignal::new(false);
    let ready = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);

    let (width, height, theme) = ed
        .frame
        .with_untracked(|f| (f.width, f.height, f.theme.clone()));
    let options = json!({
        "frameWidth": width,
        "frameHeight": height,
        "pins": pins.with_untracked(|p| {
            p.iter()
                .map(|p| json!({ "lat": p.lat, "lon": p.lon, "label": p.label }))
                .collect::<Vec<_>>()
        }),
        "view": was,
        "colours": {
            "bg": theme.background,
            "text": theme.text,
            "accent": theme.accent,
            "accentText": frames_core::contrast_text(&theme.accent),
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
        let Some(handle) = map.get_value() else {
            return;
        };
        let found = serde_json::to_string(&place).unwrap_or_default();
        if let Err(e) = call(&handle, "add", &[found.into(), place.name.clone().into()]) {
            error.set(Some(e));
            return;
        }
        let now = heading.get_untracked();
        if now.is_empty() || now == filled.get_value() {
            heading.set(place.name.clone());
            filled.set_value(place.name.clone());
        }
        pins.update(|p| {
            p.push(MapPin {
                label: place.name.clone(),
                address: place.address.clone(),
                ..MapPin::default()
            })
        });
        current.set(pins.with_untracked(Vec::len).saturating_sub(1));
        results.set(None);
        query.set(String::new());
    };
    let drop_pin = move || {
        let at = current.get_untracked();
        if at >= pins.with_untracked(Vec::len) {
            return;
        }
        if let Some(handle) = map.get_value() {
            let _ = call(&handle, "remove", &[JsValue::from(at as u32)]);
        }
        pins.update(|p| {
            p.remove(at);
        });
        current.set(at.saturating_sub(1));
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
                Ok(Saved {
                    id,
                    view,
                    pins: at_now,
                }) => {
                    let view = MapView {
                        heading: heading.get_untracked().trim().to_string(),
                        subheading: subheading.get_untracked().trim().to_string(),
                        ..view
                    };
                    let at_now: Vec<_> = at_now.iter().map(|p| (p.lat, p.lon)).collect();
                    let view = with_pins(view, &pins.get_untracked(), &at_now);
                    let old = at.and_then(|i| {
                        ed.read_detail(item, |d| d.media.get(i).map(|m| m.id))
                            .flatten()
                    });
                    if let Some(old) = old {
                        ed.replaced_map(old, id);
                    }
                    ed.edit_detail("", item, |d| match at.and_then(|i| d.media.get_mut(i)) {
                        Some(m) => {
                            m.id = id;
                            m.map = Some(view);
                        }
                        None => d.media.push(MediaRef {
                            id,
                            headline: String::new(),
                            caption: String::new(),
                            voice_over: None,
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

    // One field of the pin being edited.
    let pin_text = move |label: &'static str,
                         get: fn(&MapPin) -> &String,
                         set: fn(&mut MapPin, String)| {
        view! {
            <crate::ui::Field label=label>
                <crate::ui::Input
                    prop:value=move || {
                        pins.with(|p| p.get(current.get()).map(|p| get(p).clone()).unwrap_or_default())
                    }
                    on:input=move |e| {
                        let v = event_target_value(&e);
                        let at = current.get_untracked();
                        pins.update(|p| {
                            if let Some(p) = p.get_mut(at) {
                                set(p, v);
                            }
                        });
                    }
                />
            </crate::ui::Field>
        }
    };
    let count = Memo::new(move |_| pins.with(Vec::len));
    let pin_tabs = move || {
        let tabs = (0..count.get())
            .map(|i| {
                view! {
                    <button
                        type="button"
                        class="fx-tool"
                        class:on=move || current.get() == i
                        aria-pressed=move || (current.get() == i).to_string()
                        on:click=move |_| current.set(i)
                    >
                        {format!("Pin {}", i + 1)}
                    </button>
                }
            })
            .collect_view();
        (count.get() > 1).then(|| view! { <div class="fx-button-row">{tabs}</div> })
    };
    let pin_fields = move || {
        if count.get() == 0 {
            return view! { <p class="fx-hint">"Search for a place to put a pin there."</p> }
                .into_any();
        }
        view! {
            <crate::ui::Field label="Pin label">
                <crate::ui::Input
                    prop:value=move || {
                        pins.with(|p| p.get(current.get()).map(|p| p.label.clone()).unwrap_or_default())
                    }
                    on:input=move |e| {
                        let v = event_target_value(&e);
                        let at = current.get_untracked();
                        pins.update(|p| {
                            if let Some(p) = p.get_mut(at) {
                                p.label = v.clone();
                            }
                        });
                        if let Some(handle) = map.get_value() {
                            let _ = call(&handle, "label", &[JsValue::from(at as u32), v.into()]);
                        }
                    }
                />
            </crate::ui::Field>
            <h3 class="fx-props-sub">"Pin card"</h3>
            {pin_text("Address", |p| &p.address, |p, v| p.address = v)}
            {pin_text("One line of text", |p| &p.line, |p, v| p.line = v)}
            <MediaField
                kinds=ed.kinds
                label="Photo (optional)"
                accept=Accept::Image
                value=Signal::derive(move || {
                    pins.with(|p| p.get(current.get()).and_then(|p| p.photo))
                })
                on_set=Callback::new(move |v| {
                    let at = current.get_untracked();
                    pins.update(|p| {
                        if let Some(p) = p.get_mut(at) {
                            p.photo = v;
                        }
                    });
                })
            />
            <crate::ui::Button on:click=move |_| drop_pin()>"Remove this pin"</crate::ui::Button>
            <p class="fx-hint">"Drag a pin to move it. Search again to add another."</p>
        }
        .into_any()
    };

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
                    {pin_tabs}
                    {pin_fields}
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
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>"Cancel"</crate::ui::Button>
                <crate::ui::Button
                    kind=crate::ui::Kind::Primary
                    attr:disabled=move || !ready.get() || count.get() == 0 || saving.get()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_keep_their_words_where_the_map_has_them() {
        let words = |l: &str| MapPin {
            label: format!(" {l} "),
            ..MapPin::default()
        };
        let view = with_pins(
            MapView::default(),
            &[words("A"), words("B")],
            &[(1.0, 2.0), (3.0, 4.0)],
        );
        assert_eq!((view.pin_lat, view.pin_label.as_str()), (1.0, "A"));
        assert_eq!((view.more[0].lon, view.more[0].label.as_str()), (4.0, "B"));
        assert_eq!(view.pins().len(), 2);
    }
}
