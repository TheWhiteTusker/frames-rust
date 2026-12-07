//! A touchpoint's settings: the right panel of both editors.

use super::{
    fields::{Accept, Check, MediaPicker, Pick, Text},
    map_dialog::MapDialog,
};
use frames_core::{
    Ink, MediaId, Theme, Touch, TouchMedia, TouchSize, TouchStyle, BODY_MAX, CAPTION_MAX, ICON_IDS,
    LABEL_MAX, MEDIA_MAX,
};
use frames_render::{MarkerIcon, MediaKinds};
use leptos::prelude::*;

const STYLES: [(&str, &str, TouchStyle); 6] = [
    ("dot", "Dot", TouchStyle::Dot),
    ("pulse", "Pulsing dot", TouchStyle::Pulse),
    ("ring", "Ring", TouchStyle::Ring),
    ("numbered", "Numbered", TouchStyle::Numbered),
    ("pin", "Pin", TouchStyle::Pin),
    ("icon", "Icon", TouchStyle::Icon),
];

/// "12 / 30" under a box with a limit.
fn counter(words: impl Fn() -> String + Send + 'static, max: usize) -> impl IntoView {
    view! { <p class="fx-hint fx-limit">{move || format!("{} / {max}", words().chars().count())}</p> }
}

/// A slide's picture: a video's first frame, a map's saved picture, and an icon (never a broken
/// image) where the file cannot be shown.
pub(super) fn slide_thumb(id: MediaId, map: bool, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    // A file not known to be a video is tried as a picture first, then as a video.
    let failed = RwSignal::new(0u8);
    move || {
        let video = !map && kinds.with(|k| k.is_video(id));
        let tries = failed.get();
        let next = move |_| failed.update(|n| *n += 1);
        if tries == 0 && !video {
            view! { <img class="fx-media-thumb-sm" src=frames_render::api_url(&format!("/media/{id}")) alt="" draggable="false" on:error=next /> }
                .into_any()
        } else if !map && tries < if video { 1 } else { 2 } {
            view! {
                <video class="fx-media-thumb-sm" src=frames_render::api_url(&format!("/media/{id}#t=0.1")) preload="metadata"
                    muted=true playsinline=true on:error=next></video>
            }
            .into_any()
        } else {
            let icon = if map { "map" } else { "video" };
            view! { <span class="fx-media-thumb-sm fx-media-audio"><crate::icons::Icon name=icon /></span> }
                .into_any()
        }
    }
}

#[component]
pub fn TouchSettings(
    #[prop(into)] value: Signal<Option<Touch>>,
    /// The changed touchpoint, with the name of what is being typed (so it is one undo step).
    on_change: Callback<(&'static str, Touch)>,
    /// What it can be pinned to: the element's name for the file, and the one on screen.
    #[prop(into)]
    places: Signal<Vec<(String, String)>>,
    on_pin: Callback<Option<String>>,
    #[prop(into)] theme: Signal<Theme>,
    /// The frame's width and height, for the maps drawn for it.
    size: (u32, u32),
    kinds: RwSignal<MediaKinds>,
    /// Style, size, colour and "Show label" too; an editor with them on its toolbar leaves them out.
    #[prop(default = true)]
    look: bool,
    /// It can also sit on the screen itself, pinned to nothing.
    #[prop(default = true)]
    screen: bool,
    /// The label and "Show label" come first.
    #[prop(optional)]
    label_first: bool,
) -> impl IntoView {
    let change = move |key: &'static str, f: &dyn Fn(&mut Touch)| {
        if let Some(mut t) = value.get_untracked() {
            f(&mut t);
            t.clamp();
            on_change.run((key, t));
        }
    };
    let now = move || value.get().unwrap_or_default();
    let label = move || now().label;
    let body = move || now().body;
    let style = Memo::new(move |_| now().style);
    // The slides' files, so the list is redrawn when one is added, moved or removed, and not while
    // a caption is typed.
    let slides = Memo::new(move |_| {
        now()
            .media
            .iter()
            .map(|m| (m.id, m.map.is_some()))
            .collect::<Vec<_>>()
    });
    // Choosing a file for a new slide, and the map dialog (for a new map, or one slide's).
    let adding = RwSignal::new(None::<Accept>);
    let mapping = RwSignal::new(None::<Option<usize>>);
    let dragged = StoredValue::new(None::<usize>);

    let icons = move || {
        (style.get() == TouchStyle::Icon).then(|| {
            let all = ICON_IDS
                .iter()
                .map(|&name| {
                    view! {
                        <button type="button" class="fx-marker-opt" title=name aria-label=name
                            class:on=move || now().icon == name
                            on:click=move |_| change("", &|t| t.icon = name.to_string())>
                            <MarkerIcon id=name />
                        </button>
                    }
                })
                .collect_view();
            view! { <div class="fx-marker-grid fx-touch-icons">{all}</div> }
        })
    };
    let sizes = [
        ("XS", TouchSize::Xs),
        ("S", TouchSize::S),
        ("M", TouchSize::M),
        ("L", TouchSize::L),
    ]
    .into_iter()
    .map(|(words, size)| {
        view! {
            <button type="button" class="fx-zoom-btn" class:on=move || now().marker == size
                on:click=move |_| change("", &|t| t.marker = size)>
                {words}
            </button>
        }
    })
    .collect_view();
    let colours = move || {
        theme
            .get()
            .inks()
            .into_iter()
            .enumerate()
            .map(|(n, (ink, hex))| {
                let name = format!("Brand colour {}", n + 1);
                // The accent is what it has until another is chosen.
                let on = move || {
                    let mine = now().ink;
                    mine == ink || (mine == Ink::Auto && ink == Ink::Accent)
                };
                view! {
                    <button type="button" class="fx-ink" class:on=on style=format!("background:{hex}")
                        title=name.clone() aria-label=name
                        on:click=move |_| change("", &|t| t.ink = ink)></button>
                }
            })
            .collect_view()
    };

    let rows = move || {
        slides
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (id, map))| {
                let caption = move || {
                    now().media.get(i).map(|m| m.caption.clone()).unwrap_or_default()
                };
                let thumb = slide_thumb(id, map, kinds);
                view! {
                    <div
                        class="fx-list-row"
                        on:dragover=move |e| e.prevent_default()
                        on:drop=move |e| {
                            e.prevent_default();
                            if let Some(from) = dragged.get_value() {
                                dragged.set_value(None);
                                change("", &|t| {
                                    if from < t.media.len() && i < t.media.len() {
                                        let m = t.media.remove(from);
                                        t.media.insert(i, m);
                                    }
                                });
                            }
                        }
                    >
                        <span class="fx-slide-handle fx-slide-thumb" draggable="true" title="Drag to reorder"
                            on:dragstart=move |_| dragged.set_value(Some(i))>
                            {thumb}
                        </span>
                        <Text
                            label="Caption"
                            value=Signal::derive(caption)
                            on_set=Callback::new(move |v: String| {
                                change("touch_caption", &|t| {
                                    if let Some(m) = t.media.get_mut(i) {
                                        m.caption = v.clone();
                                    }
                                })
                            })
                        />
                        {counter(caption, CAPTION_MAX)}
                        <div class="fx-button-row">
                            {map.then(|| view! {
                                <crate::ui::Button small=true on:click=move |_| mapping.set(Some(Some(i)))>
                                    "Edit map"
                                </crate::ui::Button>
                            })}
                            <crate::ui::Button small=true on:click=move |_| change("", &|t| {
                                if i < t.media.len() {
                                    t.media.remove(i);
                                }
                            })>"Remove"</crate::ui::Button>
                        </div>
                    </div>
                }
            })
            .collect_view()
    };
    let add = move || {
        (slides.with(Vec::len) < MEDIA_MAX).then(|| {
            view! {
                <div class="fx-button-row">
                    <crate::ui::Button small=true on:click=move |_| adding.set(Some(Accept::Image))>
                        "+ Picture"
                    </crate::ui::Button>
                    <crate::ui::Button small=true on:click=move |_| adding.set(Some(Accept::Video))>
                        "+ Video"
                    </crate::ui::Button>
                    <crate::ui::Button small=true on:click=move |_| mapping.set(Some(None))>
                        "+ Map"
                    </crate::ui::Button>
                </div>
            }
        })
    };
    let picker = move || {
        adding.get().map(|accept| {
            view! {
                <MediaPicker
                    kinds
                    accept
                    on_close=Callback::new(move |()| adding.set(None))
                    on_pick=Callback::new(move |id: MediaId| {
                        adding.set(None);
                        change("", &|t| t.media.push(TouchMedia { id, ..TouchMedia::default() }));
                    })
                />
            }
        })
    };
    let map_dialog = move || {
        mapping.get().map(|at| {
            let was = value
                .get_untracked()
                .and_then(|t| t.media.get(at?)?.map.clone());
            let look = theme.get_untracked();
            view! {
                <MapDialog
                    was
                    frame=(size.0, size.1, look)
                    kinds
                    on_save=Callback::new(move |(id, map): (MediaId, frames_core::MapView)| {
                        change("", &|t| match at.and_then(|i| t.media.get_mut(i)) {
                            Some(m) => {
                                m.id = id;
                                m.map = Some(map.clone());
                            }
                            None => t.media.push(TouchMedia {
                                id,
                                map: Some(map.clone()),
                                ..TouchMedia::default()
                            }),
                        })
                    })
                    on_remove=Callback::new(move |()| {
                        change("", &|t| {
                            if let Some(i) = at.filter(|i| *i < t.media.len()) {
                                t.media.remove(i);
                            }
                        })
                    })
                    on_close=Callback::new(move |()| mapping.set(None))
                />
            }
        })
    };
    let missing = move || {
        value.get().is_some_and(|t| t.is_empty()).then(|| {
            view! { <p class="fx-hint">"Add text or media. Screens leave it out until then."</p> }
        })
    };

    let pinned = Signal::derive(move || now().pin.map(|p| p.to).unwrap_or_default());
    let pin = move || {
        let mut options = Vec::new();
        if screen {
            options.push((String::new(), "Screen".to_string()));
        }
        options.extend(places.get());
        view! {
            <Pick
                label="Pinned to"
                value=pinned
                options
                on_set=Callback::new(move |to: String| on_pin.run((!to.is_empty()).then_some(to)))
            />
        }
    };

    let label_group = move |check: bool| {
        view! {
            <div class="fx-props-group">
                <Text
                    label="Label"
                    value=Signal::derive(label)
                    on_set=Callback::new(move |v: String| change("touch_label", &|t| t.label = v.clone()))
                />
                {counter(label, LABEL_MAX)}
                {check.then(|| view! {
                    <Check
                        label="Show label"
                        checked=Signal::derive(move || now().show_label)
                        on_set=Callback::new(move |on| change("", &|t| t.show_label = on))
                    />
                })}
            </div>
        }
    };

    view! {
        {label_first.then(|| label_group(true))}
        <h3 class="fx-props-sub">"Popup content"</h3>
        <div class="fx-props-group">
            <Text
                label="Text (optional)"
                multiline=true
                value=Signal::derive(body)
                on_set=Callback::new(move |v: String| change("touch_body", &|t| t.body = v.clone()))
            />
            {counter(body, BODY_MAX)}
            <span class="fx-label-text">"Media (optional)"</span>
            {rows}
            {add}
            {missing}
        </div>
        {(!label_first).then(|| label_group(look))}
        {look.then(|| view! {
            <h3 class="fx-props-sub">"Look"</h3>
            <div class="fx-props-group">
                <Pick
                    label="Style"
                    value=Signal::derive(move || {
                        STYLES.iter().find(|s| s.2 == style.get()).map_or("dot", |s| s.0).to_string()
                    })
                    options=STYLES.iter().map(|s| (s.0.to_string(), s.1.to_string())).collect()
                    on_set=Callback::new(move |v: String| {
                        if let Some(s) = STYLES.iter().find(|s| s.0 == v) {
                            change("", &|t| t.style = s.2);
                        }
                    })
                />
                {icons}
                <span class="fx-label-text">"Colour"</span>
                <div class="fx-inks">{colours}</div>
                <span class="fx-label-text">"Size"</span>
                <span class="fx-seg" role="group" aria-label="Size">{sizes}</span>
            </div>
        })}
        <div class="fx-props-group">{pin}</div>
        {picker}
        {map_dialog}
    }
}
