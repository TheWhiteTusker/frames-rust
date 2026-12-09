//! Form fields shared by the properties panel, including the media library picker.

use crate::{api, dialogs::Modal, icons::Icon, wizard::color};
use frames_render::MediaKinds;
use leptos::{prelude::*, task::spawn_local};
use uuid::Uuid;

#[component]
pub fn Text(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    on_set: Callback<String>,
    #[prop(optional)] multiline: bool,
) -> impl IntoView {
    view! {
        <crate::ui::Field label=label>
            {if multiline {
                view! {
                    <crate::ui::TextArea
                        attr:rows="5"
                        prop:value=move || value.get()
                        on:input=move |e| on_set.run(event_target_value(&e))
                    ></crate::ui::TextArea>
                }
                    .into_any()
            } else {
                view! {
                    <crate::ui::Input
                        prop:value=move || value.get()
                        on:input=move |e| on_set.run(event_target_value(&e)) {..} type="text" />
                }
                    .into_any()
            }}
        </crate::ui::Field>
    }
}

#[component]
pub fn Num(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    on_set: Callback<String>,
    #[prop(optional, into)] min: Option<&'static str>,
    #[prop(optional, into)] max: Option<&'static str>,
) -> impl IntoView {
    view! {
        <crate::ui::Field label=label>
            <crate::ui::Input
                attr:min=min
                attr:max=max
                prop:value=move || value.get()
                on:input=move |e| on_set.run(event_target_value(&e)) {..} type="number" />
        </crate::ui::Field>
    }
}

#[component]
pub fn Check(
    label: &'static str,
    #[prop(into)] checked: Signal<bool>,
    on_set: Callback<bool>,
) -> impl IntoView {
    view! {
        <label class="fx-check">
            <input
                type="checkbox"
                prop:checked=move || checked.get()
                on:change=move |e| on_set.run(event_target_checked(&e))
            />
            <span>{label}</span>
        </label>
    }
}

/// A drop-down list of (value, label) options.
#[component]
pub fn Pick(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    options: Vec<(String, String)>,
    on_set: Callback<String>,
    /// The values are font names, each shown in its own font.
    #[prop(optional)]
    typeface: bool,
) -> impl IntoView {
    let style = move |v: &str| {
        if typeface {
            crate::ui::typeface(v)
        } else {
            String::new()
        }
    };
    let options = options
        .into_iter()
        .map(|(v, l)| {
            let selected = {
                let v = v.clone();
                move || value.get() == v
            };
            let face = style(&v);
            view! { <option value=v selected=selected style=face>{l}</option> }
        })
        .collect_view();
    view! {
        <crate::ui::Field label=label>
            <crate::ui::Select
                attr:style=move || style(&value.get())
                on:change=move |e| on_set.run(event_target_value(&e))
            >
                {options}
            </crate::ui::Select>
        </crate::ui::Field>
    }
}

#[component]
pub fn ColorInput(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    on_set: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="fx-field fx-color-field">
            <span class="fx-label-text">{label}</span>
            <div class="fx-color-row">
                <input
                    class="fx-color"
                    type="color"
                    aria-label=format!("{label} colour picker")
                    prop:value=move || color::normalized(&value.get())
                    on:input=move |e| on_set.run(event_target_value(&e))
                />
                <crate::ui::Input
                    attr:maxlength="7"
                    attr:aria-label=format!("{label} hex code")
                    attr:aria-invalid=move || (!color::is_hex(&value.get())).to_string()
                    prop:value=move || value.get()
                    on:input=move |e| on_set.run(event_target_value(&e)) {..} type="text" />
            </div>
        </div>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Accept {
    Image,
    Video,
    Audio,
    /// An image or a video.
    Any,
}

impl Accept {
    fn allows(self, mime: &str) -> bool {
        match self {
            Accept::Image => mime.starts_with("image/"),
            Accept::Video => mime.starts_with("video/"),
            Accept::Audio => mime.starts_with("audio/"),
            Accept::Any => mime.starts_with("image/") || mime.starts_with("video/"),
        }
    }

    fn input(self) -> &'static str {
        match self {
            Accept::Image => "image/*",
            Accept::Video => "video/*",
            Accept::Audio => "audio/*,.mp3,.m4a,.wav,.aac",
            Accept::Any => "image/*,video/*",
        }
    }
}

/// A saved map picture; the map dialog uploads them under this name.
fn is_map(filename: &str, mime: &str) -> bool {
    filename == "map.png" && mime == "image/png"
}

/// The library's filter chips: what each shows.
const CHIPS: [(&str, &str); 4] = [
    ("all", "All"),
    ("pictures", "Pictures"),
    ("videos", "Videos"),
    ("maps", "Maps"),
];

fn chip_allows(chip: &str, filename: &str, mime: &str) -> bool {
    match chip {
        "pictures" => mime.starts_with("image/") && !is_map(filename, mime),
        "videos" => mime.starts_with("video/"),
        "maps" => is_map(filename, mime),
        _ => true,
    }
}

/// A file chosen from the media library (with upload).
#[component]
pub fn MediaField(
    kinds: RwSignal<MediaKinds>,
    label: &'static str,
    #[prop(into)] value: Signal<Option<Uuid>>,
    on_set: Callback<Option<Uuid>>,
    accept: Accept,
    /// Show a button that clears the chosen file.
    #[prop(default = true)]
    can_remove: bool,
    #[prop(default = "Remove picture")] remove_label: &'static str,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let is_video =
        move |id: Uuid| kinds.with(|k| k.0.get(&id).is_some_and(|m| m.starts_with("video/")));
    let current = move || {
        value.get().filter(|id| !id.is_nil()).map(|id| {
            let src = frames_render::api_url(&format!("/media/{id}"));
            let audio = kinds.with(|k| k.0.get(&id).is_some_and(|m| m.starts_with("audio/")));
            let thumb = if audio {
                view! { <span class="fx-hint">"Audio file"</span> }.into_any()
            } else if is_video(id) {
                view! { <video class="fx-media-thumb-sm" src=src preload="metadata" muted=true></video> }
                    .into_any()
            } else {
                view! { <img class="fx-media-thumb-sm" src=src alt="" /> }.into_any()
            };
            view! { <span class="fx-media-current">{thumb}</span> }
        })
    };
    view! {
        <div class="fx-field">
            <span class="fx-label-text">{label}</span>
            <div class="fx-media-row">
                {current}
                <crate::ui::Button on:click=move |_| open.set(true)>
                    {move || if value.get().is_some_and(|i| !i.is_nil()) { "Change" } else { "Choose" }}
                </crate::ui::Button>
                {move || {
                    value
                        .get()
                        .filter(|i| can_remove && !i.is_nil())
                        .map(|_| {
                            view! {
                                <crate::ui::Button on:click=move |_| on_set.run(None)>
                                    {remove_label}
                                </crate::ui::Button>
                            }
                        })
                }}
            </div>
            {move || {
                open.get()
                    .then(|| {
                        view! {
                            <MediaPicker
                                kinds
                                accept
                                on_close=Callback::new(move |()| open.set(false))
                                on_pick=Callback::new(move |id| {
                                    on_set.run(Some(id));
                                    open.set(false);
                                })
                            />
                        }
                    })
            }}
        </div>
    }
}

#[component]
pub fn MediaPicker(
    kinds: RwSignal<MediaKinds>,
    accept: Accept,
    on_close: Callback<()>,
    on_pick: Callback<Uuid>,
) -> impl IntoView {
    view! {
        <Modal title="Media library" on_close>
            <MediaLibrary kinds accept on_pick />
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>"Cancel"</crate::ui::Button>
            </div>
        </Modal>
    }
}

/// The media library with its upload button.
#[component]
pub fn MediaLibrary(
    kinds: RwSignal<MediaKinds>,
    accept: Accept,
    on_pick: Callback<Uuid>,
    /// Videos can be dragged out as well as pictures.
    #[prop(optional)]
    drag_videos: bool,
    /// A box that narrows the list by file name.
    #[prop(optional)]
    search: bool,
) -> impl IntoView {
    let wanted = RwSignal::new(String::new());
    let finding = search.then(|| {
        view! {
            <input
                class="fx-input"
                type="search"
                placeholder="Search by name"
                aria-label="Search by name"
                on:input=move |e| wanted.set(event_target_value(&e).to_lowercase())
            />
        }
    });
    let files = RwSignal::new(None::<Result<Vec<api::MediaFile>, String>>);
    let reload = move || spawn_local(async move { files.set(Some(api::media_files().await)) });
    reload();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    // Where more than one type can be chosen, chips narrow the list.
    let chip = RwSignal::new("all");
    let chips = matches!(accept, Accept::Any).then(|| {
        let all = CHIPS
            .into_iter()
            .map(|(id, words)| {
                view! {
                    <button type="button" class="fx-zoom-btn" class:on=move || chip.get() == id
                        on:click=move |_| chip.set(id)>
                        {words}
                    </button>
                }
            })
            .collect_view();
        view! { <span class="fx-seg fx-zoom fx-media-chips" role="group" aria-label="Show">{all}</span> }
    });

    let upload = move |e: leptos::ev::Event| {
        let input = event_target::<leptos::web_sys::HtmlInputElement>(&e);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match api::upload(&file).await {
                Ok(m) => {
                    spawn_local(async move { kinds.set(api::media_kinds().await) });
                    busy.set(false);
                    reload();
                    on_pick.run(m.id);
                }
                Err(e) => {
                    error.set(Some(e));
                    busy.set(false);
                }
            }
        });
        input.set_value("");
    };

    let grid = move || match files.get() {
        None => view! { <p class="fx-hint" role="status">"Loading…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(list)) => {
            let list: Vec<_> = list
                .into_iter()
                .filter(|m| !m.template_asset && accept.allows(&m.mime))
                // A picture picker offers pictures only: maps are added with Map.
                .filter(|m| !matches!(accept, Accept::Image) || !is_map(&m.filename, &m.mime))
                .filter(|m| chip_allows(chip.get(), &m.filename, &m.mime))
                .filter(|m| wanted.with(|w| m.filename.to_lowercase().contains(w.as_str())))
                .collect();
            if list.is_empty() {
                let words = if chip.get() == "all" && wanted.with(String::is_empty) {
                    "Nothing in the library yet. Upload a file."
                } else {
                    "None of these in the library."
                };
                return view! { <p class="fx-hint">{words}</p> }.into_any();
            }
            let tiles = list
                .into_iter()
                .map(|m| {
                    let id = m.id;
                    let src = frames_render::api_url(&format!("/media/{id}"));
                    let thumb = if m.mime.starts_with("audio/") {
                        view! { <span class="fx-media-thumb fx-media-audio">"Audio"</span> }.into_any()
                    } else if m.mime.starts_with("video/") {
                        view! { <video class="fx-media-thumb" src=src preload="metadata" muted=true></video> }
                            .into_any()
                    } else {
                        view! { <img class="fx-media-thumb" src=src alt="" loading="lazy" /> }
                            .into_any()
                    };
                    let picture = m.mime.starts_with("image/")
                        || (drag_videos && m.mime.starts_with("video/"));
                    view! {
                        <button
                            type="button"
                            class="fx-choice fx-pick-tile"
                            draggable=picture.then_some("true")
                            on:dragstart=move |e| {
                                if let Some(data) = e.data_transfer().filter(|_| picture) {
                                    let _ = data.set_data(super::DRAGGED_MEDIA, &id.to_string());
                                }
                            }
                            on:click=move |_| on_pick.run(id)
                        >
                            {thumb}
                            <span class="fx-upload-name">{m.filename}</span>
                        </button>
                    }
                })
                .collect_view();
            view! { <div class="fx-choice-grid fx-media-grid">{tiles}</div> }.into_any()
        }
    };

    view! {
        <div class="fx-library">
            {finding}
            {chips}
            <label class="fx-btn fx-upload-btn">
                <Icon name="plus" />
                {move || if busy.get() { "Uploading…" } else { "Upload from computer" }}
                <input class="fx-visually-hidden" type="file" accept=accept.input() on:change=upload />
            </label>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })} {grid}
            <p class="fx-hint">
                <a class="fx-link" href="/frames/media" target="_blank" rel="noopener">
                    "Manage media"
                </a>
            </p>
        </div>
    }
}
