//! The media slider: its panel (items, words, voice-over, maps), its toolbar, and the
//! touchpoints on its pictures. The right panel also holds the media library.

use super::{
    tools::{choice, swatches, toggle},
    Pick, State,
};
use crate::{
    editor::{
        fields::{Accept, MediaLibrary},
        map_dialog::MapDialog,
        touch::{slide_thumb, TouchSettings},
    },
    ui,
};
use frames_core::{
    Ink, LayerKind, MapView, MediaId, SlideKind, SliderItem, Touch, TouchSize, TouchStyle,
    ICON_IDS, ITEM_CAPTION_MAX, ITEM_TITLE_MAX, MEDIA_MAX,
};
use frames_render::MediaKinds;
use leptos::{prelude::*, web_sys};
use uuid::Uuid;

/// A touchpoint being dragged: it, the picture's box (percent of the slide), the slide's box on the
/// window, and where the press was.
#[derive(Clone, Copy)]
pub(super) struct TouchDrag {
    touch: Uuid,
    picture: [f32; 4],
    slide: [f64; 4],
    from: (i32, i32),
}

impl State {
    /// The slider that is the only thing selected.
    pub(super) fn slider_id(self) -> Option<Uuid> {
        let sel = self.sel.get_untracked();
        let [id] = sel.as_slice() else { return None };
        self.slide_now()?.slider(*id).map(|_| *id)
    }

    fn items(self, slider: Uuid) -> Vec<SliderItem> {
        self.slide_now()
            .and_then(|s| s.slider(slider).cloned())
            .unwrap_or_default()
    }

    fn change_items(self, slider: Uuid, f: impl FnOnce(&mut Vec<SliderItem>)) {
        self.on_slide(|s| {
            if let Some(items) = s.slider_mut(slider) {
                f(items);
            }
        });
    }

    fn change_item(self, slider: Uuid, at: usize, f: impl FnOnce(&mut SliderItem)) {
        self.change_items(slider, |items| {
            if let Some(item) = items.get_mut(at) {
                f(item);
            }
        });
    }

    /// The selected touchpoint, and the picture it is on.
    fn touch_of(self, slider: Uuid, touch: Uuid) -> Option<(MediaId, Touch)> {
        self.items(slider).iter().find_map(|item| {
            item.touches
                .iter()
                .find(|t| t.id == touch)
                .and_then(|t| match &t.kind {
                    LayerKind::Touch(t) => Some((item.media.id, t.as_ref().clone())),
                    _ => None,
                })
        })
    }

    fn change_touch(self, slider: Uuid, touch: Uuid, f: impl FnOnce(&mut Touch)) {
        self.change_items(slider, |items| {
            for item in items.iter_mut().flat_map(|i| &mut i.touches) {
                if item.id == touch {
                    if let LayerKind::Touch(t) = &mut item.kind {
                        f(t);
                        t.clamp();
                    }
                    return;
                }
            }
        });
    }

    pub(super) fn remove_touch(self) {
        let (Some(slider), Some(touch)) = (self.slider_id(), self.touch.get_untracked()) else {
            return;
        };
        self.touch.set(None);
        self.change_items(slider, |items| {
            for item in items {
                item.touches.retain(|t| t.id != touch);
            }
        });
    }

    /// The media library chose something for a slider.
    pub(super) fn picked_for_slider(self, pick: Pick, media: Uuid) {
        match pick {
            Pick::SliderPicture(slider) | Pick::SliderVideo(slider) => {
                let at = self.items(slider).len();
                if at < MEDIA_MAX {
                    self.change_items(slider, |items| items.push(SliderItem::new(media)));
                    self.item.set(at);
                }
            }
            Pick::SliderReplace(slider, at) => {
                self.change_item(slider, at, |i| i.replace(media));
            }
            Pick::Voice(slider, at) => {
                self.change_item(slider, at, |i| i.media.voice_over = Some(media));
            }
            _ => {}
        }
    }
}

/// Adds a touchpoint where the picture was clicked.
fn place_touch(state: State, picture: [f32; 4], e: &web_sys::MouseEvent) {
    state.placing.set(false);
    let (Some(slider), Some(slide)) = (state.slider_id(), slide_box()) else {
        return;
    };
    let (x, y) = on_picture(slide, picture, (e.client_x().into(), e.client_y().into()));
    let at = state.item.get_untracked();
    let mut made = None;
    state.change_item(slider, at, |i| made = Some(i.add_touch(x, y)));
    state.touch.set(made);
}

/// The slide on the window: left, top, width, height.
fn slide_box() -> Option<[f64; 4]> {
    let r = document()
        .query_selector(".sd-stage .sd-over")
        .ok()??
        .get_bounding_client_rect();
    (r.width() > 0.0 && r.height() > 0.0).then(|| [r.left(), r.top(), r.width(), r.height()])
}

/// A window point as 0 to 1 across and down the picture.
fn on_picture(slide: [f64; 4], picture: [f32; 4], point: (f64, f64)) -> (f32, f32) {
    let x = ((point.0 - slide[0]) / slide[2] * 100.0) as f32;
    let y = ((point.1 - slide[1]) / slide[3] * 100.0) as f32;
    (
        (x - picture[0]) / picture[2].max(0.1),
        (y - picture[1]) / picture[3].max(0.1),
    )
}

pub(super) fn pointer_up(state: State, e: &web_sys::PointerEvent) {
    let Some(drag) = state.touch_drag.try_update_value(Option::take).flatten() else {
        return;
    };
    let moved = (e.client_x() - drag.from.0).abs() > 3 || (e.client_y() - drag.from.1).abs() > 3;
    let Some(slider) = state.slider_id().filter(|_| moved) else {
        return;
    };
    let (x, y) = on_picture(
        drag.slide,
        drag.picture,
        (e.client_x().into(), e.client_y().into()),
    );
    state.change_items(slider, |items| {
        for item in items {
            item.move_touch(drag.touch, x, y);
        }
    });
}

/// The shown picture's touchpoints as handles, and the surface for placing a new one.
pub(super) fn over(state: State) -> impl IntoView {
    move || {
        let sel = state.sel.get();
        let [slider] = sel.as_slice() else {
            return None;
        };
        let slider = *slider;
        let slide = state.slide()?;
        let item = slide.slider(slider)?.get(state.item.get())?.clone();
        let picture = state
            .pics
            .with(|p| p.iter().find(|p| p.0 == slider).map(|p| p.1))?;
        let [px, py, pw, ph] = picture;
        let handles = item
            .touches
            .iter()
            .enumerate()
            .map(|(n, t)| {
                let id = t.id;
                let at = format!(
                    "left:{}%;top:{}%",
                    px + pw * t.x / 100.0,
                    py + ph * t.y / 100.0
                );
                view! {
                    <button
                        type="button"
                        class="sd-touch"
                        class:on=move || state.touch.get() == Some(id)
                        style=at
                        title="Touchpoint: drag to move"
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            e.prevent_default();
                            state.touch.set(Some(id));
                            if let Some(slide) = slide_box() {
                                state
                                    .touch_drag
                                    .set_value(
                                        Some(TouchDrag {
                                            touch: id,
                                            picture,
                                            slide,
                                            from: (e.client_x(), e.client_y()),
                                        }),
                                    );
                            }
                        }
                    >
                        {n + 1}
                    </button>
                }
            })
            .collect_view();
        let placing = state.placing.get().then(|| {
            view! {
                <div
                    class="sd-place"
                    style=format!("left:{px}%;top:{py}%;width:{pw}%;height:{ph}%")
                    on:pointerdown=move |e| {
                        e.stop_propagation();
                        e.prevent_default();
                        place_touch(state, picture, &e);
                    }
                ></div>
            }
        });
        Some(view! {
            {placing}
            {handles}
        })
    }
}

fn button(words: &'static str, run: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| run()>
            {words}
        </button>
    }
}

const STYLES: [(TouchStyle, &str); 6] = [
    (TouchStyle::Dot, "Dot"),
    (TouchStyle::Pulse, "Pulsing dot"),
    (TouchStyle::Ring, "Ring"),
    (TouchStyle::Numbered, "Numbered"),
    (TouchStyle::Pin, "Pin"),
    (TouchStyle::Icon, "Icon"),
];

/// The toolbar of a selected slider: its shown picture, or the selected touchpoint.
pub(super) fn tools(state: State, slider: Uuid, kinds: RwSignal<MediaKinds>) -> AnyView {
    if let Some(id) = state.touch.get() {
        if let Some((_, t)) = state.touch_of(slider, id) {
            let set = move |f: Box<dyn FnOnce(&mut Touch)>| state.change_touch(slider, id, f);
            let inks = state.deck.with_untracked(|d| d.theme.inks());
            let icon = (t.style == TouchStyle::Icon).then(|| {
                let now = ICON_IDS.iter().position(|i| *i == t.icon).unwrap_or(0);
                let options = ICON_IDS.iter().copied().enumerate().collect();
                choice("Icon", options, now, move |n: usize| {
                    set(Box::new(move |t| t.icon = ICON_IDS[n].to_string()))
                })
            });
            let ink = if t.ink == Ink::Auto {
                Ink::Accent
            } else {
                t.ink
            };
            let show = t.show_label;
            return view! {
                {choice("Style", STYLES.to_vec(), t.style, move |s| set(Box::new(move |t| t.style = s)))}
                {icon}
                {choice(
                    "Size",
                    vec![
                        (TouchSize::Xs, "XS"),
                        (TouchSize::S, "S"),
                        (TouchSize::M, "M"),
                        (TouchSize::L, "L"),
                    ],
                    t.marker,
                    move |s| set(Box::new(move |t| t.marker = s)),
                )}
                {swatches("Colour", inks, ink, None, move |i| set(Box::new(move |t| t.ink = i)))}
                {toggle("Show label", show, move || set(Box::new(move |t| t.show_label = !show)))}
            }
            .into_any();
        }
    }
    let at = state.item.get();
    let Some(item) = state.items(slider).get(at).cloned() else {
        return button("+ Picture", move || {
            state.picking.set(Some(Pick::SliderPicture(slider)))
        })
        .into_any();
    };
    let map = item.media.map.is_some();
    let picture = !map && !kinds.get().is_video(item.media.id);
    let replace = (!map).then(|| {
        button("Replace", move || {
            state.picking.set(Some(Pick::SliderReplace(slider, at)))
        })
    });
    let touch = picture.then(|| {
        view! {
            {button("Rotate ↻", move || {
                state.change_item(slider, at, |i| i.media.rotate = (i.media.rotate + 90) % 360)
            })}
            <button
                type="button"
                class="fx-btn fx-btn-sm"
                class:on=move || state.placing.get()
                on:click=move |_| state.placing.update(|p| *p = !*p)
            >
                {move || if state.placing.get() { "Click on the picture…" } else { "Add touchpoint" }}
            </button>
        }
    });
    view! {
        {replace}
        {touch}
    }
    .into_any()
}

/// What the right panel is showing; it is rebuilt only when this changes.
#[derive(Clone, PartialEq)]
enum Panel {
    Library(Pick),
    Touch(Uuid, Uuid),
    Slider(Uuid),
}

fn heading(words: &'static str, close: impl Fn() + 'static) -> impl IntoView {
    view! {
        <div class="sd-panel-head">
            <h2 class="fx-props-title">{words}</h2>
            <button type="button" class="fx-icon-btn" title="Close (Esc)" aria-label="Close" on:click=move |_| close()>
                "×"
            </button>
        </div>
    }
}

fn library(state: State, pick: Pick, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    let accept = match pick {
        Pick::Video | Pick::SliderVideo(_) => Accept::Video,
        Pick::Voice(..) => Accept::Audio,
        Pick::Picture
        | Pick::CardPicture(_)
        | Pick::Marker(_)
        | Pick::SliderPicture(_)
        | Pick::ClientLogo
        | Pick::GuestBackground => Accept::Image,
        Pick::Replace(_) | Pick::Background | Pick::SliderReplace(..) | Pick::CasePicture(_) => {
            Accept::Any
        }
    };
    view! {
        <aside class="sd-panel fx-pane-rail" aria-label="Media library">
            {heading("Media library", move || state.picking.set(None))}
            <MediaLibrary kinds accept search=true on_pick=Callback::new(move |id| state.picked(pick, id)) />
        </aside>
    }
}

fn items_panel(state: State, slider: Uuid, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    let dragged = StoredValue::new(None::<usize>);
    // The files, so the thumbnails are redrawn when one is added, moved or removed.
    let files = Memo::new(move |_| {
        state
            .slide()
            .and_then(|s| s.slider(slider).cloned())
            .unwrap_or_default()
            .into_iter()
            .map(|i| (i.media.id, i.media.map.is_some()))
            .collect::<Vec<_>>()
    });
    let thumbs = move || {
        files
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (id, map))| {
                view! {
                    <button
                        type="button"
                        class="sd-item"
                        class:on=move || state.item.get() == i
                        draggable="true"
                        title="Drag to reorder"
                        on:click=move |_| {
                            state.touch.set(None);
                            state.item.set(i);
                        }
                        on:dragstart=move |e| {
                            dragged.set_value(Some(i));
                            if let Some(data) = e.data_transfer() {
                                let _ = data.set_data("text/plain", &i.to_string());
                            }
                        }
                        on:dragover=move |e| e.prevent_default()
                        on:drop=move |e| {
                            e.prevent_default();
                            if let Some(from) = dragged.get_value().filter(|f| *f != i) {
                                state.change_items(slider, |items| {
                                    if from < items.len() && i < items.len() {
                                        let item = items.remove(from);
                                        items.insert(i, item);
                                    }
                                });
                                state.item.set(i);
                            }
                            dragged.set_value(None);
                        }
                    >
                        {slide_thumb(id, map, kinds)}
                    </button>
                }
            })
            .collect_view()
    };
    // The selected item's words and sound, rebuilt only for another item.
    let shown = Memo::new(move |_| {
        let at = state.item.get();
        files.with(|f| f.get(at).map(|&(id, map)| (at, id, map)))
    });
    let detail = move || {
        shown.get().map(|(at, id, map)| {
            let now = move || {
                state
                    .slide()
                    .and_then(|s| s.slider(slider)?.get(at).cloned())
            };
            let video = !map && kinds.get().is_video(id);
            let voice = video.then(|| {
                view! {
                    <span class="fx-label-text">"Voice-over"</span>
                    <div class="fx-button-row">
                        <ui::Button small=true on:click=move |_| state.picking.set(Some(Pick::Voice(slider, at)))>
                            {move || {
                                if now().is_some_and(|i| i.media.voice_over.is_some()) {
                                    "Change sound"
                                } else {
                                    "Add sound"
                                }
                            }}
                        </ui::Button>
                        {move || {
                            now()
                                .is_some_and(|i| i.media.voice_over.is_some())
                                .then(|| {
                                    view! {
                                        <ui::Button small=true on:click=move |_| {
                                            state.change_item(slider, at, |i| i.media.voice_over = None)
                                        }>"Remove sound"</ui::Button>
                                    }
                                })
                        }}
                    </div>
                }
            });
            let edit_map = map.then(|| {
                view! {
                    <ui::Button small=true on:click=move |_| state.mapping.set(Some((slider, Some(at))))>
                        "Edit map"
                    </ui::Button>
                }
            });
            view! {
                <div class="fx-props-group">
                    <label class="fx-field">
                        <span class="fx-label-text">"Title"</span>
                        <input
                            class="fx-input"
                            maxlength=ITEM_TITLE_MAX.to_string()
                            prop:value=move || now().map(|i| i.media.title).unwrap_or_default()
                            on:change=move |e| {
                                let words = event_target_value(&e);
                                state.change_item(slider, at, |i| i.media.title = words);
                            }
                        />
                    </label>
                    <label class="fx-field">
                        <span class="fx-label-text">"Description"</span>
                        <textarea
                            class="fx-input"
                            rows="3"
                            maxlength=ITEM_CAPTION_MAX.to_string()
                            prop:value=move || now().map(|i| i.media.caption).unwrap_or_default()
                            on:change=move |e| {
                                let words = event_target_value(&e);
                                state.change_item(slider, at, |i| i.media.caption = words);
                            }
                        ></textarea>
                    </label>
                    {voice}
                    <div class="fx-button-row">
                        {edit_map}
                        <ui::Button small=true on:click=move |_| {
                            state.change_items(slider, |items| {
                                if at < items.len() {
                                    items.remove(at);
                                }
                            });
                            state.item.set(at.saturating_sub(1));
                        }>"Remove from slider"</ui::Button>
                    </div>
                </div>
            }
        })
    };
    let add = move || {
        (files.with(Vec::len) < MEDIA_MAX).then(|| {
            view! {
                <div class="fx-button-row">
                    <ui::Button small=true on:click=move |_| state.picking.set(Some(Pick::SliderPicture(slider)))>
                        "+ Picture"
                    </ui::Button>
                    <ui::Button small=true on:click=move |_| state.picking.set(Some(Pick::SliderVideo(slider)))>
                        "+ Video"
                    </ui::Button>
                    <ui::Button small=true on:click=move |_| state.mapping.set(Some((slider, None)))>
                        "+ Map"
                    </ui::Button>
                </div>
            }
        })
    };
    view! {
        <aside class="sd-panel fx-pane-props" aria-label="Media slider">
            {heading("Media slider", move || state.sel.set(Vec::new()))}
            <div class="sd-items">{thumbs}</div>
            {add}
            {detail}
        </aside>
    }
}

fn touch_panel(
    state: State,
    slider: Uuid,
    touch: Uuid,
    kinds: RwSignal<MediaKinds>,
) -> impl IntoView {
    let value = Signal::derive(move || {
        state.deck.track();
        state.touch_of(slider, touch).map(|t| t.1)
    });
    let places = Signal::derive(move || {
        let videos = kinds.get();
        state
            .slide()
            .and_then(|s| s.slider(slider).cloned())
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter(|(_, i)| i.media.map.is_none() && !videos.is_video(i.media.id))
            .map(|(n, i)| (format!("pic:{}", i.media.id), format!("Picture {}", n + 1)))
            .collect::<Vec<_>>()
    });
    let theme = Signal::derive(move || state.deck.with(|d| d.theme.clone()));
    let size = state.deck.with_untracked(|d| (d.width, d.height));
    view! {
        <aside class="sd-panel fx-pane-props" aria-label="Touchpoint">
            {heading("Touchpoint", move || state.touch.set(None))}
            <TouchSettings
                value
                on_change=Callback::new(move |(_, t): (&'static str, Touch)| {
                    state.change_touch(slider, touch, |now| *now = t)
                })
                places
                on_pin=Callback::new(move |to: Option<String>| {
                    let Some(picture) = to
                        .and_then(|to| to.strip_prefix("pic:")?.parse::<Uuid>().ok()) else {
                        return;
                    };
                    state.on_slide(|s| s.touch_to_picture(slider, touch, picture));
                    let at = state.items(slider).iter().position(|i| i.media.id == picture);
                    state.item.set(at.unwrap_or(0));
                })
                theme
                size
                kinds
                look=false
                screen=false
            />
            <ui::Button small=true on:click=move |_| state.remove_touch()>"Delete touchpoint"</ui::Button>
        </aside>
    }
}

/// The right panel: shown only for the library, a slider or a touchpoint.
pub(super) fn panel(state: State, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    let which = Memo::new(move |_| {
        if let Some(pick) = state.picking.get() {
            return Some(Panel::Library(pick));
        }
        let sel = state.sel.get();
        let [id] = sel.as_slice() else { return None };
        state.slide()?.slider(*id)?;
        Some(match state.touch.get() {
            Some(touch) => Panel::Touch(*id, touch),
            None => Panel::Slider(*id),
        })
    });
    move || {
        which.get().map(|panel| match panel {
            Panel::Library(pick) => library(state, pick, kinds).into_any(),
            Panel::Touch(slider, touch) => touch_panel(state, slider, touch, kinds).into_any(),
            Panel::Slider(slider) => items_panel(state, slider, kinds).into_any(),
        })
    }
}

/// The map dialog, for a new map or one of the slider's.
pub(super) fn map_dialog(state: State, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    move || {
        state.mapping.get().map(|(slider, at)| {
            let was = at.and_then(|i| state.items(slider).get(i)?.media.map.clone());
            let frame = state
                .deck
                .with_untracked(|d| (d.width, d.height, d.theme.clone()));
            view! {
                <MapDialog
                    was
                    frame
                    kinds
                    on_save=Callback::new(move |(id, map): (MediaId, MapView)| {
                        let mut put = at.unwrap_or_default();
                        state.change_items(slider, |items| match at.and_then(|i| items.get_mut(i)) {
                            Some(item) => {
                                item.media.id = id;
                                item.media.map = Some(map);
                            }
                            None => {
                                put = items.len();
                                let mut item = SliderItem::new(id);
                                item.media.map = Some(map);
                                items.push(item);
                            }
                        });
                        state.item.set(put);
                    })
                    on_remove=Callback::new(move |()| {
                        state.change_items(slider, |items| {
                            if let Some(i) = at.filter(|i| *i < items.len()) {
                                items.remove(i);
                            }
                        });
                        state.item.set(0);
                    })
                    on_close=Callback::new(move |()| state.mapping.set(None))
                />
            }
        })
    }
}

/// An empty slider can be inserted; it is filled from its panel.
pub(super) fn insert(state: State) {
    state.insert(SlideKind::Slider { media: Vec::new() }, 40.0, 60.0);
}
