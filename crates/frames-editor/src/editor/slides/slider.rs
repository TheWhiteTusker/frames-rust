//! The media slider (its panel and toolbar), maps, and touchpoints on any picture, video or map:
//! a slider's item or one placed on a slide. The right panel also holds the media library.

use super::{case_panel, frame};
use super::{
    tools::{choice, number_control, swatches},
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
    add_touch, move_touch, number_among, touches as touch_kinds, Ink, LayerItem, LayerKind,
    MapView, MediaId, SlideElement, SlideKind, SliderItem, Touch, TouchStyle, ICON_IDS,
    ITEM_CAPTION_MAX, ITEM_TITLE_MAX, MEDIA_MAX, TOUCH_PX,
};
use frames_render::{MediaKinds, TouchMark};
use leptos::{prelude::*, web_sys};
use uuid::Uuid;

/// A touchpoint being dragged: it, the picture's box (percent of the slide), the slide's box on the
/// window, and where the press was.
#[derive(Clone, Copy)]
pub(super) struct TouchDrag {
    touch: Uuid,
    picture: [f32; 4],
    from: (i32, i32),
}

impl State {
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

    /// The only selected element, where touchpoints can go on it, and whether it is a slider.
    fn touch_host(self) -> Option<(Uuid, bool)> {
        let sel = self.sel.get_untracked();
        let [id] = sel.as_slice() else { return None };
        let slide = self.slide_now()?;
        let element = slide.element(*id)?;
        let slider = slide.slider(*id).is_some();
        (slider || element.takes_touches()).then_some((*id, slider))
    }

    /// The touchpoints on a picture, video or map: a slider's shown item, or the element itself.
    fn touches(self, host: Uuid) -> Vec<LayerItem> {
        let Some(slide) = self.slide_now() else {
            return Vec::new();
        };
        match slide.slider(host) {
            Some(items) => items
                .get(self.item.get_untracked())
                .map(|i| i.touches.clone()),
            None => slide.element(host).map(|e| e.touches.clone()),
        }
        .unwrap_or_default()
    }

    /// One change to them; the change is told what they are pinned to.
    fn change_touches(self, host: Uuid, f: impl FnOnce(&mut Vec<LayerItem>, String)) {
        let at = self.item.get_untracked();
        self.on_slide(|s| {
            if let Some(items) = s.slider_mut(host) {
                if let Some(item) = items.get_mut(at) {
                    let to = item.pin_name();
                    f(&mut item.touches, to);
                }
            } else if let Some(e) = s.element_mut(host) {
                let to = e.pin_name();
                f(&mut e.touches, to);
            }
        });
    }

    fn touch_of(self, host: Uuid, touch: Uuid) -> Option<Touch> {
        self.touches(host)
            .into_iter()
            .find(|t| t.id == touch)
            .and_then(|t| match t.kind {
                LayerKind::Touch(t) => Some(*t),
                _ => None,
            })
    }

    fn change_touch(self, host: Uuid, touch: Uuid, f: impl FnOnce(&mut Touch)) {
        self.change_touches(host, |touches, _| {
            if let Some(LayerKind::Touch(t)) = touches
                .iter_mut()
                .find(|t| t.id == touch)
                .map(|t| &mut t.kind)
            {
                f(t);
                t.clamp();
            }
        });
    }

    pub(super) fn remove_touch(self) {
        let (Some((host, _)), Some(touch)) = (self.touch_host(), self.touch.get_untracked()) else {
            return;
        };
        self.touch.set(None);
        self.change_touches(host, |touches, _| touches.retain(|t| t.id != touch));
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

/// A window point as a share of the picture, if it is on it.
fn on_it(picture: [f32; 4], e: &web_sys::MouseEvent) -> Option<(f32, f32)> {
    let (x, y) = on_picture(
        slide_box()?,
        picture,
        (e.client_x().into(), e.client_y().into()),
    );
    ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x, y))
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

/// Where the pointer has taken the dragged touchpoint, once it has really moved.
fn dragged_to(drag: &TouchDrag, e: &web_sys::PointerEvent) -> Option<(f32, f32)> {
    let moved = (e.client_x() - drag.from.0).abs() > 3 || (e.client_y() - drag.from.1).abs() > 3;
    // The slide is measured again: opening the panel may have resized it.
    let (x, y) = on_picture(
        slide_box()?,
        drag.picture,
        (e.client_x().into(), e.client_y().into()),
    );
    moved.then_some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)))
}

/// The marker goes with the pointer.
pub(super) fn pointer_moved(state: State, e: &web_sys::PointerEvent) {
    let Some(drag) = state.touch_drag.try_get_value().flatten() else {
        return;
    };
    if let Some((x, y)) = dragged_to(&drag, e) {
        state.touch_at.set(Some((drag.touch, x, y)));
    }
}

pub(super) fn pointer_up(state: State, e: &web_sys::PointerEvent) {
    let Some(drag) = state.touch_drag.try_update_value(Option::take).flatten() else {
        return;
    };
    if let (Some((host, _)), Some((x, y))) = (state.touch_host(), dragged_to(&drag, e)) {
        state.change_touches(host, |touches, _| move_touch(touches, drag.touch, x, y));
    }
    state.touch_at.set(None);
}

/// A touchpoint's marker as the screen draws it, `px` across on a 1080 screen.
fn mark(state: State, touch: Touch, number: usize) -> impl IntoView {
    let theme = state.deck.with_untracked(|d| d.theme.clone());
    view! { <TouchMark touch number theme unit=1.0 /> }
}

/// The touchpoints of the selected picture as handles; and, while placing one, a crosshair with a
/// marker following it.
pub(super) fn over(state: State) -> impl IntoView {
    move || {
        let sel = state.sel.get();
        let [host] = sel.as_slice() else {
            return None;
        };
        let host = *host;
        // Followed: the slide and which slider item is shown.
        let slide = state.slide()?;
        let shown = state.item.get();
        let element = slide.element(host)?;
        let touches = match slide.slider(host) {
            Some(items) => items.get(shown)?.touches.clone(),
            None if element.takes_touches() => element.touches.clone(),
            None => return None,
        };
        let picture = state
            .pics
            .with(|p| p.iter().find(|p| p.0 == host).map(|p| p.1))?;
        let [px, py, pw, ph] = picture;
        // The slide's own markers give way to the handles, which draw the same thing.
        let hidden = touches
            .iter()
            .map(|t| format!(".sd-stage [data-touch=\"{}\"]{{visibility:hidden}}", t.id))
            .collect::<String>();
        let handles = touches
            .iter()
            .filter_map(|t| match &t.kind {
                LayerKind::Touch(kind) => Some((t, kind.as_ref().clone())),
                _ => None,
            })
            .map(|(t, kind)| {
                let id = t.id;
                let (x, y) = (t.x / 100.0, t.y / 100.0);
                let number = number_among(touch_kinds(&touches), &kind);
                let across = kind.px();
                let place = move || {
                    let (x, y) = state
                        .touch_at
                        .get()
                        .filter(|d| d.0 == id)
                        .map_or((x, y), |d| (d.1, d.2));
                    let across = state
                        .sizing
                        .get()
                        .filter(|d| d.0 == id)
                        .map_or(across, |d| f64::from(d.1));
                    format!("left:{}%;top:{}%;--tp-n:{across}", px + pw * x, py + ph * y)
                };
                view! {
                    <button
                        type="button"
                        class="sd-touch"
                        class:on=move || state.touch.get() == Some(id)
                        style=place
                        title="Touchpoint: drag to move"
                        aria-label="Touchpoint"
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            e.prevent_default();
                            state.touch.set(Some(id));
                            state
                                .touch_drag
                                .set_value(
                                    Some(TouchDrag {
                                        touch: id,
                                        picture,
                                        from: (e.client_x(), e.client_y()),
                                    }),
                                );
                        }
                    >
                        {mark(state, kind, number)}
                    </button>
                }
            })
            .collect_view();
        let placing = state.placing.get().then(|| {
            // Where the pointer is on the picture.
            let ghost = RwSignal::new(None::<(f32, f32)>);
            view! {
                <div
                    class="sd-place"
                    class:aim=move || ghost.get().is_some()
                    on:pointermove=move |e| ghost.set(on_it(picture, &e))
                    on:pointerleave=move |_| ghost.set(None)
                    on:pointerdown=move |e| {
                        e.stop_propagation();
                        e.prevent_default();
                        state.placing.set(false);
                        // Off the picture, video or map: called off.
                        if let Some((x, y)) = on_it(picture, &e) {
                            let mut made = None;
                            state
                                .change_touches(
                                    host,
                                    |touches, to| made = Some(add_touch(touches, to, x, y)),
                                );
                            state.touch.set(made);
                        }
                    }
                >
                    <div
                        class="sd-target"
                        style=format!("left:{px}%;top:{py}%;width:{pw}%;height:{ph}%")
                    ></div>
                    {move || {
                        ghost
                            .get()
                            .map(|(x, y)| {
                                let at = format!("left:{}%;top:{}%", px + pw * x, py + ph * y);
                                let new = Touch::default();
                                let at = format!("{at};--tp-n:{}", new.px());
                                view! {
                                    <span class="sd-touch sd-ghost" style=at>
                                        {mark(state, new, 1)}
                                    </span>
                                }
                            })
                    }}
                </div>
            }
        });
        Some(view! {
            <style>{hidden}</style>
            {handles}
            {placing}
        })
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

/// "Add touchpoint", for the selected picture, video or map.
pub(super) fn add_touch_button(state: State) -> impl IntoView {
    view! {
        <button
            type="button"
            class="fx-btn fx-btn-sm sd-add-touch"
            class:on=move || state.placing.get()
            on:click=move |_| {
                state.touch.set(None);
                state.placing.update(|p| *p = !*p);
            }
        >
            {move || if state.placing.get() { "Click to place… (Esc)" } else { "Add touchpoint" }}
        </button>
    }
}

/// The looks of the selected touchpoint.
pub(super) fn touch_tools(state: State, host: Uuid) -> Option<AnyView> {
    let id = state.touch.get()?;
    let t = state.touch_of(host, id)?;
    let set = move |f: Box<dyn FnOnce(&mut Touch)>| state.change_touch(host, id, f);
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
    let kinds = STYLES
        .iter()
        .map(|&(style, words)| {
            let sample = Touch {
                style,
                icon: t.icon.clone(),
                ink: t.ink,
                ..Touch::default()
            };
            let on = style == t.style;
            view! {
                <button
                    type="button"
                    class="fx-btn fx-btn-sm sd-kind"
                    class:on=on
                    aria-pressed=on.to_string()
                    title=words
                    aria-label=words
                    on:click=move |_| set(Box::new(move |t| t.style = style))
                >
                    {mark(state, sample, 1)}
                </button>
            }
        })
        .collect_view();
    let across = t.px() as u16;
    let shown = move || {
        state
            .sizing
            .get()
            .filter(|s| s.0 == id)
            .map_or(across, |s| s.1)
    };
    let size = view! {
        <label class="sd-tool sd-slide-tool">
            "Size"
            <span class="sd-slide-row">
                <input
                    type="range"
                    min=TOUCH_PX.0.to_string()
                    max=TOUCH_PX.1.to_string()
                    prop:value=across.to_string()
                    on:input=move |e| {
                        if let Ok(to) = event_target_value(&e).parse() {
                            state.sizing.set(Some((id, to)));
                        }
                    }
                    // Kept once, when the slider is let go.
                    on:change=move |e| {
                        state.sizing.set(None);
                        if let Ok(to) = event_target_value(&e).parse() {
                            set(Box::new(move |t| t.across = Some(to)));
                        }
                    }
                />
                <small>{move || format!("{} px", shown())}</small>
            </span>
        </label>
    };
    Some(
        view! {
            <span class="sd-tool">"Type" <span class="sd-row">{kinds}</span></span>
            {icon}
            {size}
            {swatches("Colour", inks, ink, None, move |i| set(Box::new(move |t| t.ink = i)))}
        }
        .into_any(),
    )
}

/// What the right panel is showing; it is rebuilt only when this changes.
#[derive(Clone, PartialEq)]
enum Panel {
    Library(Pick),
    Frame(frame::Side),
    Insert(super::insert::View),
    Case(Uuid),
    Touch(Uuid, Uuid),
    Slider(Uuid),
    Selection,
}

pub(super) fn heading(words: &'static str, close: impl Fn() + 'static) -> impl IntoView {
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
            {move || {
                // From the Insert panel there is a way back to its tiles.
                let from_insert = matches!(pick, Pick::Picture | Pick::Video)
                    && state.insert.get() == Some(super::insert::View::Tiles);
                if from_insert {
                    super::insert::back_heading(
                        "Media library",
                        move || state.picking.set(None),
                        move || {
                            state.picking.set(None);
                            state.insert.set(None);
                        },
                    )
                    .into_any()
                } else {
                    heading("Media library", move || state.picking.set(None)).into_any()
                }
            }}
            <MediaLibrary kinds accept search=true on_pick=Callback::new(move |id| state.picked(pick, id)) />
        </aside>
    }
}

/// A slider (with a typed number) for one item of a media slider.
fn item_number(
    state: State,
    slider: Uuid,
    at: usize,
    (label, max, unit): (&'static str, i64, &'static str),
    now: i64,
    set: fn(&mut SliderItem, i64),
) -> impl IntoView {
    number_control(label, now, max, unit, move |to, again| {
        let apply = |s: &mut frames_core::Slide| {
            if let Some(item) = s.slider_mut(slider).and_then(|v| v.get_mut(at)) {
                set(item, to);
            }
        };
        if again {
            state.on_slide_again(apply);
        } else {
            state.on_slide(apply);
        }
    })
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
            // Replace (Edit map for a map), then how it looks, then touchpoints.
            let first = if map {
                view! {
                    <ui::Button small=true on:click=move |_| state.mapping.set(Some((slider, Some(at))))>
                        "Edit map"
                    </ui::Button>
                }
                .into_any()
            } else {
                view! {
                    <ui::Button small=true on:click=move |_| state.picking.set(Some(Pick::SliderReplace(slider, at)))>
                        "Replace"
                    </ui::Button>
                }
                .into_any()
            };
            let (turn_now, radius_now, clear_now) = now()
                .map(|i| (i.media.rotate % 360, i.radius, i.transparency))
                .unwrap_or_default();
            let look = view! {
                {add_touch_button(state)}
                {item_number(state, slider, at, ("Rotation", 359, "°"), i64::from(turn_now), |i, v| i.media.rotate = v as u16)}
                {item_number(state, slider, at, ("Transparency", 100, "%"), i64::from(clear_now), |i, v| i.transparency = v as u8)}
                {item_number(state, slider, at, ("Corner radius", 200, "px"), i64::from(radius_now), |i, v| i.radius = v as u16)}
                <div class="fx-button-row">{first}</div>
            };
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
                    {look}
                    <div class="fx-button-row">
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
        <aside class="sd-panel fx-pane-props sd-media-panel" aria-label="Media slider">
            {heading("Media slider", move || state.sel.set(Vec::new()))}
            <div class="sd-items">{thumbs}</div>
            {add}
            {detail}
            {move || state.link_target().map(|now| super::tools::link_tool(state, now))}
        </aside>
    }
}

fn touch_panel(
    state: State,
    host: Uuid,
    touch: Uuid,
    kinds: RwSignal<MediaKinds>,
) -> impl IntoView {
    let value = Signal::derive(move || {
        state.deck.track();
        let mut t = state.touch_of(host, touch)?;
        // A copied element's touchpoints still name the one they came from.
        if let (Some(pin), Some(e)) = (&mut t.pin, state.slide_now()?.element(host)) {
            if e.takes_touches() {
                pin.to = e.pin_name();
            }
        }
        Some(t)
    });
    let places = Signal::derive(move || {
        let Some(slide) = state.slide() else {
            return Vec::new();
        };
        match slide.slider(host) {
            Some(items) => items
                .iter()
                .enumerate()
                .map(|(n, i)| (i.pin_name(), format!("Item {}", n + 1)))
                .collect(),
            None => slide
                .element(host)
                .map(|e| (e.pin_name(), "This one".to_string()))
                .into_iter()
                .collect(),
        }
    });
    let theme = Signal::derive(move || state.deck.with(|d| d.theme.clone()));
    let size = state.deck.with_untracked(|d| (d.width, d.height));
    view! {
        <aside class="sd-panel fx-pane-props sd-touch-panel" aria-label="Touchpoint">
            {heading("Touchpoint", move || state.touch.set(None))}
            <TouchSettings
                value
                on_change=Callback::new(move |(_, t): (&'static str, Touch)| {
                    state.change_touch(host, touch, |now| *now = t)
                })
                places
                on_pin=Callback::new(move |to: Option<String>| {
                    // Only a slider has somewhere else to go.
                    let Some(picture) = to
                        .and_then(|to| to.strip_prefix("pic:")?.parse::<Uuid>().ok()) else {
                        return;
                    };
                    let Some(at) = state.items(host).iter().position(|i| i.media.id == picture)
                    else {
                        return;
                    };
                    state.on_slide(|s| s.touch_to_picture(host, touch, picture));
                    state.item.set(at);
                })
                theme
                size
                kinds
                look=false
                label_first=true
                screen=false
            />
            <div class="sd-touch-look">{move || touch_tools(state, host)}</div>
            <ui::Button small=true on:click=move |_| state.remove_touch()>"Delete touchpoint"</ui::Button>
        </aside>
    }
}

/// The right panel: shown only for the library, a case study, a slider or a touchpoint.
pub(super) fn panel(state: State, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    let which = Memo::new(move |_| {
        if let Some(pick) = state.picking.get() {
            return Some(Panel::Library(pick));
        }
        if let Some(side) = state.side.get() {
            return Some(Panel::Frame(side));
        }
        if let Some(card) = case_panel::selected(state) {
            return Some(Panel::Case(card));
        }
        // What is selected has its own panel; with nothing selected, the Insert panel stays.
        let selected = || {
            let sel = state.sel.get();
            let [id] = sel.as_slice() else { return None };
            let slide = state.slide()?;
            let slider = slide.slider(*id).is_some();
            if !slider && !slide.element(*id)?.takes_touches() {
                return None;
            }
            match state.touch.get() {
                Some(touch) => Some(Panel::Touch(*id, touch)),
                None => slider.then_some(Panel::Slider(*id)),
            }
        };
        // The Insert panel stays while nothing is selected; otherwise the selection's own panel.
        let insert = state.insert.get();
        if let Some(sel) = selected() {
            return Some(sel);
        }
        if state.held.get() || (state.sel.with(|s| s.is_empty()) && state.card.get().is_none()) {
            if let Some(view) = insert {
                return Some(Panel::Insert(view));
            }
        }
        Some(Panel::Selection)
    });
    move || {
        which.get().map(|panel| match panel {
            Panel::Library(pick) => library(state, pick, kinds).into_any(),
            Panel::Frame(side) => frame::side_panel(state, side),
            Panel::Insert(super::insert::View::Tiles) => super::insert::panel(state).into_any(),
            Panel::Insert(super::insert::View::Icons) => {
                super::insert::icon_panel(state).into_any()
            }
            Panel::Case(card) => case_panel::panel(state, card, kinds).into_any(),
            Panel::Touch(slider, touch) => touch_panel(state, slider, touch, kinds).into_any(),
            Panel::Slider(slider) => items_panel(state, slider, kinds).into_any(),
            Panel::Selection => super::tools::selection_panel(state, kinds).into_any(),
        })
    }
}

/// The map dialog: a slider's map (new or one of its own), or a map placed on the slide (the nil
/// id places a new one).
pub(super) fn map_dialog(state: State, kinds: RwSignal<MediaKinds>) -> impl IntoView {
    move || {
        state.mapping.get().map(|(target, at)| {
            let element = state
                .slide_now()
                .and_then(|s| s.element(target).cloned())
                .filter(|e| !matches!(e.kind, SlideKind::Slider { .. }));
            let on_slide = target.is_nil() || element.is_some();
            let was = match element {
                Some(e) => e.map.map(|m| *m),
                None => at.and_then(|i| state.items(target).get(i)?.media.map.clone()),
            };
            let frame = state
                .deck
                .with_untracked(|d| (d.width, d.height, d.theme.clone()));
            view! {
                <MapDialog
                    was
                    frame
                    kinds
                    on_save=Callback::new(move |(id, map): (MediaId, MapView)| {
                        if target.is_nil() {
                            place_map(state, id, map);
                        } else if on_slide {
                            state.on_slide(|s| {
                                if let Some(e) = s.element_mut(target) {
                                    e.kind = SlideKind::Image { media: Some(id) };
                                    e.map = Some(Box::new(map));
                                }
                            });
                        } else {
                            save_item(state, target, at, id, map);
                        }
                    })
                    on_remove=Callback::new(move |()| {
                        if on_slide {
                            state.on_slide(|s| s.remove(&[target]));
                            state.sel.set(Vec::new());
                        } else {
                            state.change_items(target, |items| {
                                if let Some(i) = at.filter(|i| *i < items.len()) {
                                    items.remove(i);
                                }
                            });
                            state.item.set(0);
                        }
                    })
                    on_close=Callback::new(move |()| state.mapping.set(None))
                />
            }
        })
    }
}

/// A new map in the middle of the slide, in the screen's shape.
fn place_map(state: State, id: MediaId, map: MapView) {
    let mut element = SlideElement::new(
        Uuid::new_v4(),
        [25.0, 25.0, 50.0, 50.0],
        SlideKind::Image { media: Some(id) },
    );
    element.map = Some(Box::new(map));
    let mut put = Vec::new();
    state.on_slide(|s| put = s.paste(&[element]));
    state.sel.set(put);
}

fn save_item(state: State, slider: Uuid, at: Option<usize>, id: MediaId, map: MapView) {
    let mut put = at.unwrap_or_default();
    state.change_items(slider, |items| match at.and_then(|i| items.get_mut(i)) {
        Some(item) => {
            item.media.id = id;
            item.media.map = Some(map);
            item.repin();
        }
        None => {
            put = items.len();
            let mut item = SliderItem::new(id);
            item.media.map = Some(map);
            items.push(item);
        }
    });
    state.item.set(put);
}

/// An empty slider can be inserted; it is filled from its panel.
pub(super) fn insert(state: State) {
    state.insert(SlideKind::Slider { media: Vec::new() }, 40.0, 60.0);
}
