//! The showcase styles other than the grid: Carousel, Strips, Wheel and Folders, and the parts of a
//! section's details that every style shares (bullets, key facts, QR code, related sections).

use crate::{
    edit::{edit_ctx, EditText, Field, NodePath},
    items::Item,
    media::Turned,
    stage::accent_on,
    views::ItemDetail,
};
use crate::{
    layer::FrameLook,
    pan::{Panner, Playing},
};
use frames_core::{
    contrast_text, split_body, Filter, FilterId, PictureFocus, ShowKind, ShowcaseLook,
    ShowcaseStyle, Theme,
};
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use std::{sync::Arc, time::Duration};

/// Where a showcase is. Whoever draws it keeps this, so it survives the view being redrawn.
#[derive(Clone, Copy)]
pub(crate) struct ShowState {
    /// The section in the middle of a carousel or wheel (it may be between two while dragged).
    pub at: RwSignal<f64>,
    /// The strip or folder that is open.
    pub open: RwSignal<Option<usize>>,
    /// What is attached to the open strip that is being looked at.
    pub attach: RwSignal<Option<usize>>,
}

impl ShowState {
    pub fn new() -> Self {
        Self {
            at: RwSignal::new(0.0),
            open: RwSignal::new(None),
            attach: RwSignal::new(None),
        }
    }
}

// ---- Details every style shares ---------------------------------------------------------------

/// A piece of the longer text: a paragraph, or a list of the lines that start with "•" or "-".
#[derive(Debug, PartialEq)]
pub(crate) enum Block {
    Words(String),
    List(Vec<String>),
}

pub(crate) fn blocks(body: &str) -> Vec<Block> {
    let point = |line: &str| {
        line.strip_prefix("• ")
            .or_else(|| line.strip_prefix("- "))
            .map(|p| p.trim().to_string())
    };
    body.split("\n\n")
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(|b| match b.lines().map(|l| point(l.trim())).collect() {
            Some(points) => Block::List(points),
            None => Block::Words(b.to_string()),
        })
        .collect()
}

/// The key facts of one section.
#[component]
pub(crate) fn Extras(item: Item) -> impl IntoView {
    let d = item.detail;
    let facts: Vec<_> = d
        .facts
        .iter()
        .filter(|f| !f.value.trim().is_empty())
        .cloned()
        .collect();
    let facts = (!facts.is_empty()).then(|| {
        let rows = facts
            .into_iter()
            .map(|f| view! { <div class="fact"><dt>{f.label}</dt><dd>{f.value}</dd></div> })
            .collect_view();
        view! { <dl class="facts">{rows}</dl> }
    });
    view! { {facts} }.into_any()
}

fn name_of(item: &Item) -> String {
    if item.detail.title.trim().is_empty() {
        item.text.clone()
    } else {
        item.detail.title.clone()
    }
}

// ---- Shared by the styles ---------------------------------------------------------------------

/// The line on a card: the short line, or else the subtitle of content made before there was one.
pub(crate) fn short_line(item: &Item) -> String {
    if item.text.is_empty() {
        item.detail.subtitle.clone()
    } else {
        item.text.clone()
    }
}

/// The fill of a section's card and what is written on it.
fn fill(theme: &Theme, ix: usize) -> String {
    let palette = theme.item_palette();
    match palette.get(ix % palette.len().max(1)) {
        Some(colour) if !theme.plain_items => {
            let words = contrast_text(colour);
            let label = accent_on(theme, colour);
            format!(
                "background:{};color:{words};--label:{label}",
                crate::stage::css_safe(colour)
            )
        }
        _ => {
            "background:var(--card);color:var(--on-card);--label:var(--on-card-accent)".to_string()
        }
    }
}

fn words(item: &Item) -> AnyView {
    view! {
        <div class="sc-words">
            <EditText
                path=NodePath::ItemField(item.id, Field::Title)
                value=item.detail.title.clone()
                placeholder="Add a title"
                class="sc-title"
            />
            <EditText
                path=NodePath::ItemField(item.id, Field::Text)
                value=short_line(item)
                placeholder="Add a short line"
                class="sc-line"
            />
        </div>
    }
    .into_any()
}

fn picture(item: &Item) -> Option<AnyView> {
    let turn = item.cover_turn();
    let (corner, opacity) = (item.cover_corner(), item.cover_opacity());
    item.cover.map(|id| {
        view! { <div class="sc-pic"><Turned id rotate=turn class="sc-img" corner=corner opacity=opacity /></div> }.into_any()
    })
}

/// A section's box: a button on screens, and in the editor a box that selects and holds the bar.
fn pressable(
    item: &Item,
    ix: usize,
    stop: usize,
    class: &'static str,
    style: impl Fn() -> String + Send + 'static,
    press: impl Fn() + 'static,
    inside: AnyView,
) -> AnyView {
    let id = item.id;
    match edit_ctx() {
        None => view! {
            <button
                type="button"
                class=class
                style=style
                data-stop=stop.to_string()
                data-ix=ix.to_string()
                data-pin=format!("item:{id}")
                on:click=move |_| press()
            >
                {inside}
            </button>
        }
        .into_any(),
        Some(ctx) => view! {
            <div
                class=format!("{class} sc-edit")
                class:sc-selected=move || ctx.selected.get().and_then(NodePath::item) == Some(id)
                style=style
                data-item=id.to_string()
                data-pin=format!("item:{id}")
                title=format!("Section {}", ix + 1)
                on:click=move |e| {
                    e.stop_propagation();
                    press();
                }
            >
                {inside}
            </div>
        }
        .into_any(),
    }
}

/// Where `i` is from the middle of a loop of `n`, the short way round.
pub(crate) fn from_middle(i: usize, at: f64, n: usize) -> f64 {
    let n = n.max(1) as f64;
    let d = (i as f64 - at).rem_euclid(n);
    if d > n / 2.0 {
        d - n
    } else {
        d
    }
}

fn turn_by(state: ShowState, by: f64, n: usize) {
    state
        .at
        .update(|a| *a = (a.round() + by).rem_euclid(n.max(1) as f64));
}

/// A chevron in a circle: the one arrow for turning cards and pictures. `--au` is the frame unit.
#[component]
pub(crate) fn ChevronArrow(
    /// The chevron's path in a 24 px box.
    path: &'static str,
    class: &'static str,
    label: &'static str,
    on_press: Callback<()>,
    /// Left out of the remote's stops.
    #[prop(optional)]
    nostop: bool,
) -> impl IntoView {
    let unit = use_context::<FrameLook>().map_or(1.0, |l| l.scale.unit);
    view! {
        <button type="button" class=format!("chev {class}") style=format!("--au:{unit}px")
            data-nostop=nostop.then_some("true") aria-label=label
            on:click=move |e| { e.stop_propagation(); on_press.run(()) }>
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"
                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                <path d=path />
            </svg>
        </button>
    }
}

pub(crate) const CHEVRON_LEFT: &str = "m15 6-6 6 6 6";
pub(crate) const CHEVRON_RIGHT: &str = "m9 6 6 6-6 6";

/// The previous and next buttons of a row of cards. The carousel hides its own: the remote
/// presses them.
fn arrows(state: ShowState, n: usize, down: bool) -> Option<AnyView> {
    let (before, after) = if down {
        ("m6 15 6-6 6 6", "m6 9 6 6 6-6")
    } else {
        (CHEVRON_LEFT, CHEVRON_RIGHT)
    };
    (n > 1).then(|| {
        view! {
            <ChevronArrow path=before class="sc-arrow sc-prev" label="Previous section" nostop=true
                on_press=Callback::new(move |()| turn_by(state, -1.0, n)) />
            <ChevronArrow path=after class="sc-arrow sc-next" label="Next section" nostop=true
                on_press=Callback::new(move |()| turn_by(state, 1.0, n)) />
        }
        .into_any()
    })
}

type Shown = Vec<(usize, Item)>;

// ---- Carousel ---------------------------------------------------------------------------------

fn carousel(
    list: Shown,
    state: ShowState,
    theme: &Theme,
    on_open: Callback<usize>,
    size: (f64, f64),
) -> AnyView {
    let n = list.len();
    let (w, h) = size;
    let card_w = w * if h > w { 0.76 } else { 0.58 };
    let from = StoredValue::new(None::<i32>);
    let swiped = StoredValue::new(false);
    let ctx = edit_ctx();
    let cards = list
        .iter()
        .enumerate()
        .map(|(pos, (ix, item))| {
            let (ix, colour) = (*ix, fill(theme, *ix));
            let d = move || from_middle(pos, state.at.get(), n);
            let style = move || {
                let d = d();
                let scale = if d.abs() < 0.5 { 1.0 } else { 0.84 };
                format!(
                    "width:{card_w:.0}px;margin-left:{:.0}px;transform:translateX({:.0}px) scale({scale});\
                     opacity:{};z-index:{};{colour}",
                    -card_w / 2.0,
                    d * card_w * 0.98,
                    if d.abs() > 1.5 { 0 } else { 1 },
                    10 - d.abs().round() as i64,
                )
            };
            // A neighbour comes to the middle first; the middle one opens.
            let press = move || {
                if swiped.get_value() {
                } else if from_middle(pos, state.at.get_untracked(), n).abs() < 0.5 {
                    on_open.run(ix);
                } else {
                    state.at.set(pos as f64);
                    if ctx.is_some() {
                        on_open.run(ix);
                    }
                }
            };
            let inside = view! { {picture(item)} {words(item)} }.into_any();
            pressable(item, ix, pos, "sc-card", style, press, inside)
        })
        .collect_view();
    view! {
        <div
            class="sc-carousel sc-turns"
            style=format!("--au:{}px", use_context::<FrameLook>().map_or(1.0, |l| l.scale.unit))
            data-axis="x"
            on:pointerdown=move |e| {
                swiped.set_value(false);
                from.set_value(Some(e.client_x()));
            }
            on:pointerup=move |e| {
                if let Some(x) = from.get_value() {
                    from.set_value(None);
                    let moved = e.client_x() - x;
                    if moved.abs() >= 50 {
                        swiped.set_value(true);
                        turn_by(state, if moved < 0 { 1.0 } else { -1.0 }, n);
                    }
                }
            }
        >
            {cards}
            {arrows(state, n, false)}
        </div>
    }
    .into_any()
}

// ---- Wheel ------------------------------------------------------------------------------------

/// Which side of the screen the wheel curves in from.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Side {
    Left,
    Right,
    Bottom,
}

/// Where a card `d` places from the middle sits: its centre in the view, and its tilt in degrees.
pub(crate) fn on_wheel(side: Side, d: f64, w: f64, h: f64) -> (f64, f64, f64) {
    match side {
        Side::Bottom => {
            let (r, a) = (w * 1.2, (d * 27.0).to_radians());
            (
                w / 2.0 + r * a.sin(),
                h * 0.36 + r * (1.0 - a.cos()),
                d * 27.0,
            )
        }
        _ => {
            let (r, a) = (h * 0.9, (d * 25.0).to_radians());
            let x = w * 0.5 - r * (1.0 - a.cos());
            let y = h / 2.0 + r * a.sin();
            if side == Side::Left {
                (x, y, d * 25.0)
            } else {
                (w - x, y, -d * 25.0)
            }
        }
    }
}

/// Lets the wheel run on after a flick, slowing, until it settles on a card. `speed` is in cards a
/// second; the spin stops as soon as `spin` moves on from `mine`.
fn glide(
    state: ShowState,
    n: f64,
    speed: f64,
    last: f64,
    spin: StoredValue<u32>,
    mine: u32,
    moving: RwSignal<bool>,
) {
    request_animation_frame(move || {
        if spin.try_get_value() != Some(mine) {
            return;
        }
        let now = js_sys::Date::now();
        let dt = ((now - last) / 1000.0).clamp(0.0, 0.05);
        let speed = speed * (-dt / 0.35).exp();
        if speed.abs() < 1.0 {
            let _ = moving.try_set(false);
            let _ = state.at.try_update(|a| *a = a.round().rem_euclid(n));
        } else {
            let _ = state.at.try_update(|a| *a += speed * dt);
            glide(state, n, speed, now, spin, mine, moving);
        }
    });
}

/// How many places the wheel has for `n` cards: whole rounds of them, so that it is never short of
/// cards and still loops.
fn places(n: usize) -> usize {
    n * 6usize.div_ceil(n.max(1))
}

/// The band under the wheel that cards stay out of, for the progress bar.
const BAR_BAND: f64 = 48.0;

fn wheel(
    list: Shown,
    state: ShowState,
    theme: &Theme,
    look: ShowcaseLook,
    on_open: Callback<usize>,
    size: (f64, f64),
    live: bool,
) -> AnyView {
    let count = list.len();
    let n = places(count);
    let (w, h) = size;
    // The room along the bottom of a tall screen is wider than it is tall; at the side, it is not.
    let portrait = w > h;
    let h = h - BAR_BAND;
    let side = if portrait {
        Side::Bottom
    } else if look.wheel_right {
        Side::Right
    } else {
        Side::Left
    };
    let card_w = if portrait {
        (w * 0.55).min(h * 0.8 * 1.6)
    } else {
        (w * 0.66).min(h * 0.35 * 1.6)
    };
    let card_h = card_w * 0.625;
    let ctx = edit_ctx();
    // Where a drag began: the pointer, and where the wheel was.
    let from = StoredValue::new(None::<(i32, f64)>);
    let dragged = StoredValue::new(false);
    let dragging = RwSignal::new(false);
    let rolled = StoredValue::new(0.0f64);
    // The last move of a drag (when, and where the wheel was) and how fast it was going.
    let last = StoredValue::new((0.0f64, 0.0f64));
    let speed = StoredValue::new(0.0f64);
    let spin = StoredValue::new(0u32);
    // While a case study is open, the one the wheel stops on is the one shown.
    if cfg!(target_arch = "wasm32") && live && ctx.is_none() && count > 0 {
        let shown: Vec<usize> = list.iter().map(|(ix, _)| *ix).collect();
        Effect::new(move |_| {
            let at = state.at.get();
            if dragging.get() {
                return;
            }
            let Some(open) = state.open.get_untracked() else {
                return;
            };
            let ix = shown[at.round().rem_euclid(n as f64) as usize % count];
            if ix != open {
                state.open.set(Some(ix));
            }
        });
    }
    let cards = (0..n)
        .map(|pos| {
            let (ix, item) = &list[pos % count];
            let (ix, colour) = (*ix, fill(theme, *ix));
            let style = move || {
                let d = from_middle(pos, state.at.get(), n);
                let far = d.abs();
                // Only the place follows the curve: cards stay upright.
                let (x, y, _) = on_wheel(side, d, w, h);
                let scale = (1.0 - 0.24 * far).max(0.4);
                let opacity = if far > 2.6 {
                    0.0
                } else {
                    (1.0 - 0.3 * far).max(0.1)
                };
                // The card at the centre stands out.
                let ring = if far < 0.5 {
                    "outline:6px solid var(--accent);"
                } else {
                    ""
                };
                format!(
                    "width:{card_w:.0}px;height:{card_h:.0}px;margin:{:.0}px 0 0 {:.0}px;\
                     transform:translate({x:.0}px,{y:.0}px) scale({scale:.3});\
                     --fade:{opacity:.2};z-index:{};visibility:{};{ring}{colour}",
                    -card_h / 2.0,
                    -card_w / 2.0,
                    100 - (far * 10.0) as i64,
                    if far > 2.6 { "hidden" } else { "visible" },
                )
            };
            let press = move || {
                if dragged.get_value() {
                    return;
                }
                state.at.set(pos as f64);
                if ctx.is_some() {
                    on_open.run(ix);
                } else {
                    state.open.set(Some(ix));
                }
            };
            let inside = view! { {picture(item)} {crate::cases::card_words(item)} }.into_any();
            pressable(item, ix, pos, "sc-card sc-spoke", style, press, inside)
        })
        .collect_view();
    let along = move |e: &leptos::ev::PointerEvent| {
        if portrait {
            e.client_x()
        } else {
            e.client_y()
        }
    };
    let done = move || {
        if from.get_value().is_some() {
            from.set_value(None);
            let (when, _) = last.get_value();
            let flick = speed.get_value().clamp(-14.0, 14.0);
            let now = js_sys::Date::now();
            // Held still before letting go is no flick.
            if dragged.get_value() && flick.abs() > 1.5 && now - when < 120.0 {
                let n = n.max(1) as f64;
                glide(state, n, flick, now, spin, spin.get_value(), dragging);
            } else {
                dragging.set(false);
                state
                    .at
                    .update(|a| *a = a.round().rem_euclid(n.max(1) as f64));
            }
        }
    };
    // The bar shows how far round the real cards the wheel is.
    let thumb = move || {
        let n = count.max(1) as f64;
        format!(
            "width:{:.2}%;left:{:.2}%",
            100.0 / n,
            (state.at.get().rem_euclid(n) / n * 100.0).min(100.0 - 100.0 / n)
        )
    };
    view! {
        <div
            class="sc-wheel sc-turns"
            class:sc-dragging=move || dragging.get()
            data-axis=if portrait { "x" } else { "y" }
            on:pointerdown=move |e| {
                spin.update_value(|s| *s += 1);
                speed.set_value(0.0);
                last.set_value((js_sys::Date::now(), state.at.get_untracked()));
                dragged.set_value(false);
                from.set_value(Some((along(&e), state.at.get_untracked())));
            }
            on:pointermove=move |e| {
                let Some((start, at)) = from.get_value() else { return };
                let moved = along(&e) - start;
                if moved.abs() > 8 {
                    dragged.set_value(true);
                    dragging.set(true);
                }
                if dragged.get_value() {
                    // Along the bottom, dragging left brings the next card; at a side, up does.
                    let to = at - f64::from(moved) / 140.0;
                    let now = js_sys::Date::now();
                    let (when, was) = last.get_value();
                    if now > when {
                        speed.set_value((to - was) / ((now - when) / 1000.0));
                        last.set_value((now, to));
                    }
                    state.at.set(to);
                }
            }
            on:pointerup=move |_| done()
            on:pointerleave=move |_| done()
            on:wheel=move |e| {
                e.prevent_default();
                spin.update_value(|s| *s += 1);
                dragging.set(false);
                let now = js_sys::Date::now();
                if now - rolled.get_value() > 220.0 && e.delta_y() != 0.0 {
                    rolled.set_value(now);
                    turn_by(state, e.delta_y().signum(), n);
                }
            }
        >
            <div class="sc-spokes" style=format!("bottom:{BAR_BAND}px")>{cards}</div>
            // Not on screen: the remote presses them.
            {arrows(state, n, true)}
            {(count > 1).then(|| view! { <div class="pan-bar"><i style=thumb></i></div> })}
        </div>
    }
    .into_any()
}

// ---- Strips -----------------------------------------------------------------------------------

fn focus_css(focus: PictureFocus) -> &'static str {
    match focus {
        PictureFocus::Left => "left",
        PictureFocus::Centre => "center",
        PictureFocus::Right => "right",
    }
}

/// Space between strips, in design pixels.
const STRIP_GAP: f64 = 16.0;

fn strips(
    list: Shown,
    state: ShowState,
    theme: &Theme,
    on_open: Callback<usize>,
    size: (f64, f64),
) -> AnyView {
    let ctx = edit_ctx();
    let portrait = size.1 > size.0;
    let count = list.len();
    // A fifth of the room each, whatever their number; the opened one takes most of it.
    let view = if portrait { size.1 } else { size.0 };
    let len = ((view - 4.0 * STRIP_GAP) / 5.0).max(1.0);
    let wide = view * 0.6;
    let track = count as f64 * len + count.saturating_sub(1) as f64 * STRIP_GAP;
    let unit = use_context::<FrameLook>().map_or(1.0, |l| l.scale.unit);
    let playing = use_context::<Playing>().filter(|_| ctx.is_none());
    let marks = list
        .iter()
        .enumerate()
        .map(|(pos, (_, item))| (item.id, pos as f64 * (len + STRIP_GAP) + len / 2.0))
        .collect::<Vec<_>>();
    let grow = Signal::derive(move || {
        if ctx.is_none() && state.open.get().is_some() {
            wide - len
        } else {
            0.0
        }
    });
    let rows = list
        .iter()
        .enumerate()
        .map(|(pos, (ix, item))| {
            let (ix, colour) = (*ix, fill(theme, *ix));
            let open = move || ctx.is_none() && state.open.get() == Some(ix);
            let press = move || {
                if ctx.is_some() {
                    on_open.run(ix);
                } else {
                    state.attach.set(None);
                    // The open strip closes when it is tapped again.
                    state.open.update(|o| *o = (*o != Some(ix)).then_some(ix));
                    // The row moves so that the opened strip is in view.
                    if let Some(p) = playing {
                        let opened = state.open.get_untracked().is_some();
                        let extra = if opened { wide - len } else { 0.0 };
                        let max = (track + extra - view).max(0.0);
                        let to = if opened {
                            pos as f64 * (len + STRIP_GAP) - (view - wide) / 2.0
                        } else {
                            p.pos.get_untracked()
                        };
                        p.pos.set(to.clamp(0.0, max));
                    }
                }
            };
            let turn = item.cover_turn();
    let (corner, opacity) = (item.cover_corner(), item.cover_opacity());
            let cover = item.cover.map(|id| {
                let style = format!("object-position:{}", focus_css(item.focus));
                view! { <div class="strip-pic" style=style><Turned id rotate=turn class="strip-img" corner=corner opacity=opacity /></div> }
            });
            let inside = view! {
                <div class="strip-head">
                    <span class="strip-number">{format!("{:02}", ix + 1)}</span>
                    {words(item)}
                </div>
                {cover}
            }
            .into_any();
            let face = pressable(item, ix, pos, "strip-face", String::new, press, inside);
            let detail = {
                let item = item.clone();
                move || {
                    open().then(|| {
                        view! {
                            <div class="strip-detail">
                                <ItemDetail
                                    item=item.clone()
                                    attach=state.attach
                                    on_close=Callback::new(move |()| state.open.set(None))
                                />
                            </div>
                        }
                        .into_any()
                    })
                }
            };
            let style = move || {
                format!("{colour};flex-basis:{:.0}px", if open() { wide } else { len })
            };
            // One way back, at the open strip's top left.
            let back = move || {
                open().then(|| {
                    view! {
                        <button type="button" class="back strip-back" aria-label="Back"
                            on:click=move |e| { e.stop_propagation(); state.open.set(None) }>
                            <svg viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2.5"
                                stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                                <path d="M19 12H5M11 6l-6 6 6 6" />
                            </svg>
                        </button>
                    }
                })
            };
            view! {
                <div class="strip" class:open=open style=style>
                    {back}
                    {face}
                    {detail}
                </div>
            }
        })
        .collect_view();
    view! {
        <Panner
            vertical=portrait
            view_len=view
            track_len=track
            unit
            marks
            class="sc-strips-pan"
            style=format!("top:0;--au:{unit}px")
            grow=grow
        >
            <div class="sc-strips" class:down=portrait>
                {rows}
            </div>
        </Panner>
    }
    .into_any()
}

// ---- Folders ----------------------------------------------------------------------------------

/// Where folder tabs sit across the folder, in percent, so that neighbours do not line up.
const TABS: [u32; 4] = [64, 22, 46, 6];

/// Where folder `i` of `n` starts, in a view `h` tall, with `open` pulled up over the rest.
pub(crate) fn folder_top(i: usize, n: usize, open: Option<usize>, h: f64, tab: f64) -> f64 {
    match open {
        // Equal bands.
        None => i as f64 * (h / n.max(1) as f64),
        // The ones before it are stacked above as tabs, the ones after it below.
        Some(k) if i <= k => i as f64 * tab,
        Some(_) => h - (n - i) as f64 * tab,
    }
}

fn folders(
    list: Shown,
    state: ShowState,
    theme: &Theme,
    on_open: Callback<usize>,
    size: (f64, f64),
    marked: Signal<Option<usize>>,
) -> AnyView {
    let n = list.len();
    let (w, h) = size;
    let tab = 76.0 * w.min(h) / 900.0;
    let ctx = edit_ctx();
    let ids: Vec<usize> = list.iter().map(|(ix, _)| *ix).collect();
    // In the editor the selected section's folder is the open one.
    let open = Signal::derive(move || {
        let wanted = if ctx.is_some() {
            marked.get()
        } else {
            state.open.get()
        };
        wanted.and_then(|ix| ids.iter().position(|i| *i == ix))
    });
    let rows = list
        .iter()
        .enumerate()
        .map(|(pos, (ix, item))| {
            let (ix, colour) = (*ix, fill(theme, *ix));
            let style = move || {
                format!(
                    "top:{:.0}px;z-index:{}",
                    folder_top(pos, n, open.get(), h, tab),
                    pos + 1
                )
            };
            let press = move || {
                if ctx.is_some() {
                    on_open.run(ix);
                } else {
                    state.open.update(|o| *o = (*o != Some(ix)).then_some(ix));
                }
            };
            let tab_colour = colour.clone();
            let name = view! {
                <EditText
                    path=NodePath::ItemField(item.id, Field::Title)
                    value=item.detail.title.clone()
                    placeholder="Add a title"
                    class="folder-name"
                />
            }
            .into_any();
            let at = TABS[pos % TABS.len()];
            let tab_button = pressable(
                item,
                ix,
                pos,
                "folder-tab",
                move || format!("left:{at}%;height:{tab:.0}px;{tab_colour}"),
                press,
                name,
            );
            let inside = {
                let item = item.clone();
                move || {
                    (open.get() == Some(pos)).then(|| {
                        let room = h - n as f64 * tab;
                        view! { <FolderPage item=item.clone() ix height=room on_open /> }.into_any()
                    })
                }
            };
            let pin = format!("item:{}", item.id);
            view! {
                <div class="folder" class:open=move || open.get() == Some(pos) style=style>
                    {tab_button}
                    <div class="folder-body" data-pin=pin style=format!("top:{tab:.0}px;{colour}")>{inside}</div>
                </div>
            }
        })
        .collect_view();
    // A press anywhere else closes the open folder (on screens) or lets go of it (in the editor).
    // Only a real screen has presses to listen for (the readability test draws to text).
    if cfg!(target_arch = "wasm32") {
        let away = window_event_listener(leptos::ev::click, move |e| {
            let Some(target) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            let within = |s: &str| target.closest(s).ok().flatten().is_some();
            let slide = if ctx.is_some() {
                ".fx-preview-stage"
            } else {
                ".stage"
            };
            if !within(slide)
                || within(".folder.open .folder-body, .folder-tab, .tl2-field, .tl2-toolbar, [data-layer], button, a, input, video")
            {
                return;
            }
            match ctx {
                Some(ctx) if marked.get_untracked().is_some() => ctx.on_select.run(None),
                Some(_) => {}
                None => state.open.set(None),
            }
        });
        on_cleanup(move || away.remove());
    }
    view! { <div class="sc-folders" class:down={h > w}>{rows}</div> }.into_any()
}

/// What an open folder shows: its bullet list, then its picture, name and words.
#[component]
fn FolderPage(item: Item, ix: usize, height: f64, on_open: Callback<usize>) -> impl IntoView {
    let ctx = edit_ctx();
    let (left, right) = split_body(&item.detail.body);
    // In the editor each half is typed where it stands.
    let editing = ctx.is_some();
    let points = if editing {
        let path = NodePath::ItemField(item.id, Field::Points);
        Some(view! { <EditText path value=left placeholder="Add points" class="folder-points folder-typed" /> }.into_any())
    } else {
        let path = NodePath::ItemField(item.id, Field::Points);
        let css = crate::edit::style_of(path);
        let theme = use_context::<FrameLook>().map(|l| l.theme.clone());
        let rows: Vec<AnyView> = match crate::edit::field_paragraphs(path, &left).zip(theme) {
            // Styled words inside: a point for each paragraph.
            Some((paras, theme)) => paras
                .iter()
                .filter(|p| !p.runs.is_empty())
                .map(|p| {
                    view! { <li style=css.clone()>{crate::rich::runs_view(p, &theme)}</li> }
                        .into_any()
                })
                .collect(),
            None => left
                .lines()
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(|p| {
                    view! { <li>{crate::edit::styled_text(css.clone(), p.to_string())}</li> }
                        .into_any()
                })
                .collect(),
        };
        let part = crate::edit::part_of(NodePath::ItemField(item.id, Field::Points));
        (!rows.is_empty())
            .then(|| view! { <ul class="folder-points" data-part=part>{rows}</ul> }.into_any())
    };
    let words = if editing {
        let path = NodePath::ItemField(item.id, Field::More);
        view! { <EditText path value=right placeholder="Add a description" class="folder-words" /> }
            .into_any()
    } else {
        let path = NodePath::ItemField(item.id, Field::More);
        let css = crate::edit::style_of(path);
        let part = crate::edit::part_of(path);
        let theme = use_context::<FrameLook>().map(|l| l.theme.clone());
        match crate::edit::field_paragraphs(path, &right).zip(theme) {
            Some((paras, theme)) => paras
                .iter()
                .filter(|p| !p.runs.is_empty())
                .map(|p| view! { <p data-part=part.clone() style=css.clone()>{crate::rich::runs_view(p, &theme)}</p> })
                .collect_view()
                .into_any(),
            None => right
                .split("\n\n")
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(|p| view! { <p data-part=part.clone()>{crate::edit::styled_text(css.clone(), p.to_string())}</p> })
                .collect_view()
                .into_any(),
        }
    };
    let line = if editing {
        let path = NodePath::ItemField(item.id, Field::Text);
        view! { <EditText path value=short_line(&item) placeholder="Add a short line" class="folder-line" /> }
            .into_any()
    } else {
        let path = NodePath::ItemField(item.id, Field::Text);
        let part = crate::edit::part_of(path);
        view! { <p class="folder-line" data-part=part>{crate::edit::field_words(path, short_line(&item))}</p> }
            .into_any()
    };
    let id = item.id;
    let more = (ctx.is_none()
        && (item.detail.media.len() > 1 || !item.detail.attachments.is_empty()))
    .then(|| {
        view! {
            <button type="button" class="attach-btn" on:click=move |_| on_open.run(ix)>
                "See more"
            </button>
        }
    });
    let turn = item.cover_turn();
    let (corner, opacity) = (item.cover_corner(), item.cover_opacity());
    view! {
        <div class="folder-page" style=format!("height:{height:.0}px")>
            {points}
            <div class="folder-main">
                {match item.cover {
                    Some(picture) => Some(view! {
                        <div class="folder-pic" data-item=editing.then(|| id.to_string())>
                            <Turned id=picture rotate=turn class="sc-img" corner=corner opacity=opacity />
                        </div>
                    }
                    .into_any()),
                    None => ctx.map(|ctx| view! {
                        <button type="button" class="folder-pic folder-slot"
                            on:click=move |e| { e.stop_propagation(); ctx.on_pick_media.run(NodePath::Item(id)) }>
                            "Add a picture"
                        </button>
                    }
                    .into_any()),
                }}
                <h2 data-part=crate::edit::part_of(NodePath::ItemField(item.id, Field::Title))>
                    {name_of(&item)}
                </h2>
                {line}
                {words}
            </div>
            <div class="folder-more">
                <Extras item=item.clone() />
                {more}
            </div>
        </div>
    }
}

// ---- The view ---------------------------------------------------------------------------------

/// The sections in the frame's style, below the heading. `size` is the room they have.
#[component]
pub(crate) fn Showcase(
    look: ShowcaseLook,
    items: Arc<Vec<Item>>,
    filter: RwSignal<Option<FilterId>>,
    on_open: Callback<usize>,
    theme: Theme,
    size: (f64, f64),
    #[prop(optional)] marked: Signal<Option<usize>>,
    /// On a screen or in Preview, not a still picture.
    #[prop(optional)]
    live: bool,
) -> impl IntoView {
    let state = use_context::<ShowState>().unwrap_or_else(ShowState::new);
    let editing = edit_ctx().is_some();
    let body = move || {
        // Strips have no filters.
        let wanted = filter.get().filter(|_| look.style != ShowcaseStyle::Strips);
        let list: Shown = items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.is_in(wanted))
            .map(|(ix, i)| (ix, i.clone()))
            .collect();
        // In the editor the selected section is brought to the middle.
        if editing {
            if let Some(pos) = marked
                .get()
                .and_then(|ix| list.iter().position(|(i, _)| *i == ix))
            {
                state.at.set(pos as f64);
            }
        }
        let theme = &theme;
        // Case studies are always a wheel.
        let drawn = match look.kind {
            ShowKind::CaseStudies => ShowcaseStyle::Wheel,
            _ => look.style,
        };
        match drawn {
            ShowcaseStyle::Wheel => wheel(list, state, theme, look, on_open, size, live),
            ShowcaseStyle::Strips => strips(list, state, theme, on_open, size),
            ShowcaseStyle::Folders => folders(list, state, theme, on_open, size, marked),
            // The grid is drawn by the main view itself.
            ShowcaseStyle::Carousel | ShowcaseStyle::Grid => {
                carousel(list, state, theme, on_open, size)
            }
        }
    };
    view! { <div class="sc-view">{body}</div> }
}

/// Filters as one button with a list, for the styles a row of chips would clutter.
#[component]
pub(crate) fn FilterMenu(
    filters: Arc<Vec<Filter>>,
    filter: RwSignal<Option<FilterId>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let current = {
        let filters = filters.clone();
        move || {
            filter
                .get()
                .and_then(|id| filters.iter().find(|f| f.id == id))
                .map_or_else(|| "All".to_string(), |f| f.label.clone())
        }
    };
    let rows = move || {
        open.get().then(|| {
            let choose = move |to: Option<FilterId>, label: String| {
                view! {
                    <button
                        type="button"
                        class="chip"
                        class:on=move || filter.get() == to
                        on:click=move |_| {
                            filter.set(to);
                            open.set(false);
                        }
                    >
                        {label}
                    </button>
                }
            };
            let others = filters
                .iter()
                .map(|f| choose(Some(f.id), f.label.clone()))
                .collect_view();
            view! { <div class="filter-list">{choose(None, "All".to_string())}{others}</div> }
        })
    };
    view! {
        <div class="chips filter-menu">
            <button type="button" class="chip" aria-haspopup="true" on:click=move |_| open.update(|o| *o = !*o)>
                {move || format!("Filter: {} ▾", current())}
            </button>
            {rows}
        </div>
    }
}

/// The "+" that adds a section at the end, in the editor.
pub(crate) fn add_button(count: usize) -> Option<impl IntoView> {
    edit_ctx().map(|ctx| {
        view! {
            <button
                type="button"
                class="sc-add"
                aria-label="Add section here"
                title="Add section here"
                on:click=move |e| {
                    e.stop_propagation();
                    ctx.on_insert_item.run(count);
                }
            >
                "+"
            </button>
        }
    })
}

/// The card in the middle of a carousel or wheel: the one drawn over the others.
pub(crate) fn middle_card(layer: &web_sys::Element) -> Option<web_sys::HtmlElement> {
    let cards = layer.query_selector_all(".sc-card").ok()?;
    (0..cards.length())
        .filter_map(|i| cards.item(i))
        .filter_map(|c| c.dyn_into::<web_sys::HtmlElement>().ok())
        .max_by_key(|c| {
            web_sys::HtmlElement::style(c)
                .get_property_value("z-index")
                .ok()
                .and_then(|z| z.parse::<i64>().ok())
        })
}

/// Turns a carousel or wheel from the remote, if `key`'s axis is the one it moves along.
pub(crate) fn turn_from_remote(layer: &web_sys::Element, horizontal: bool, forward: bool) -> bool {
    let axis = if horizontal { "x" } else { "y" };
    let find = |selector: &str| {
        layer
            .query_selector(selector)
            .ok()
            .flatten()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    };
    let Some(view) = find(&format!(".sc-turns[data-axis='{axis}']")) else {
        return false;
    };
    let Some(arrow) = find(if forward { ".sc-next" } else { ".sc-prev" }) else {
        return false;
    };
    arrow.click();
    // The ring follows the card that came to the middle.
    set_timeout(
        move || {
            if let Some(card) = middle_card(&view) {
                let _ = card.focus();
            }
        },
        Duration::from_millis(40),
    );
    true
}

pub const CSS: &str = r#"
/* Their own stacking, so cards and folders never rise over the free-hand items. */
.sc-view{position:relative;flex:1;min-height:0;isolation:isolate}
.stage .sc-card{position:absolute;display:flex;flex-direction:column;border:0;padding:0;text-align:left;
  border-radius:var(--radius);transition:transform .35s,opacity .35s,filter .35s;box-shadow:0 10px 40px rgba(0,0,0,.22)}
.sc-dragging .sc-card{transition:none}
.sc-edit{cursor:pointer}
.sc-selected{outline:6px solid var(--accent);outline-offset:6px}
.sc-pic{flex:1;min-height:0;padding:24px 24px 0}
.sc-img{width:100%;height:100%;object-fit:contain;display:block}
.sc-words{padding:calc(var(--fu,1px)*20) calc(var(--fu,1px)*28) calc(var(--fu,1px)*24);min-width:0}
.sc-title{font-family:var(--font-heading);font-size:var(--fs-card);font-weight:700;line-height:1.15;overflow-wrap:anywhere;
  display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden}
.sc-line{font-size:var(--fs-text);line-height:1.3;margin-top:6px;overflow-wrap:anywhere}
.sc-carousel{position:absolute;inset:0;touch-action:pan-y}
.sc-carousel .sc-card{left:50%;top:2%;height:94%}
.sc-wheel{position:absolute;inset:0;touch-action:none}
.sc-spokes{position:absolute;left:0;right:0;top:0;overflow:hidden}
.sc-wheel .sc-card{left:0;top:0}
/* Only the picture fades towards the ends, so the words stay readable. */
.sc-wheel .sc-pic{opacity:var(--fade,1);transition:opacity .35s}
.sc-wheel .sc-words{padding-top:10px;padding-bottom:14px}
.stage .chev{width:calc(var(--au,1px)*40);height:calc(var(--au,1px)*40);min-width:0;min-height:0;padding:0;
  border-radius:50%;border:2px solid var(--accent);background:var(--bg);color:var(--on-bg-accent);
  display:flex;align-items:center;justify-content:center}
.chev svg{display:block;width:60%;height:60%}
.stage .sc-arrow{position:absolute;top:calc(50% - 40px);z-index:200}
/* The carousel moves by dragging, swiping or tapping a side card. */
.stage .sc-carousel .sc-arrow{display:none}
.stage .sc-wheel .sc-arrow{display:none}
.sc-strips{position:absolute;left:0;right:0;top:0;bottom:calc(var(--au,1px)*100);display:flex;gap:16px}
/* No fades over the strips; the swipe hint stays clear above the progress bar. */
.sc-strips-pan .pan-fade{display:none}
.sc-strips-pan .pan-bar{bottom:calc(var(--au,1px)*16)}
.sc-strips-pan .pan-hint{bottom:calc(var(--au,1px)*40)}
.sc-strips-pan:has(.strip.open) .pan-hint{display:none}
.sc-strips.down{flex-direction:column}
.strip{position:relative;flex:0 0 auto;min-width:0;min-height:0;display:flex;overflow:hidden;border-radius:var(--radius);
  transition:flex-basis .45s ease}
.down>.strip{flex-direction:column}
.stage .strip-face{position:relative;flex:1;min-width:0;min-height:0;display:flex;flex-direction:column;border:0;padding:0;
  background:transparent;text-align:left}
.stage .down .strip-face{flex-direction:row}
.strip-head{padding:calc(var(--fu,1px)*24) calc(var(--fu,1px)*20);min-width:0}
.down .strip-head{flex:1}
.strip-number{display:block;font-family:var(--font-heading);font-size:calc(var(--au,1px)*48);font-weight:700;
  line-height:1;color:var(--label)}
.strip-head .sc-words{padding:12px 0 0}
.strip-pic{flex:1;min-height:0;min-width:0}
/* Strips alone fill their space with the picture; its focus says which part stays. */
.strip-img{width:100%;height:100%;object-fit:cover;object-position:inherit;display:block}
.strip-pic{object-position:center}
.strip-img.turned>img{object-fit:cover;object-position:inherit}
.strip.open>.strip-face{flex:0 0 calc(var(--au,1px)*130)}
/* The number and title start below the back arrow, or beside it in a row. */
.strip.open .strip-head{padding-top:calc(var(--au,1px)*88)}
.down>.strip.open .strip-head{padding-top:calc(var(--au,1px)*24);padding-left:calc(var(--au,1px)*96)}
.strip.open .strip-pic,.strip.open .sc-words{display:none}
.stage .strip-back{position:absolute;top:calc(var(--au,1px)*24);left:calc(var(--au,1px)*24);z-index:5;margin:0;
  width:calc(var(--au,1px)*56);height:calc(var(--au,1px)*56);min-width:0;min-height:0;padding:0;border:0;border-radius:50%;
  background:var(--accent);display:flex;align-items:center;justify-content:center;cursor:pointer}
.strip-back svg{display:block;width:55%;height:55%}
.strip-detail{position:relative;flex:14;min-width:0;min-height:0;background:var(--bg);color:var(--on-bg);--label:var(--on-bg-accent)}
/* An open strip is a narrow screen, so its words are a step down from a full details screen. Its
   top row held only the way back, which sits on the strip itself. */
.strip-detail{--fs-heading:calc(var(--au,1px)*40);--fs-sub:calc(var(--au,1px)*22);--fs-label:calc(var(--au,1px)*18)}
.strip-detail .detail{grid-template-columns:minmax(0,2fr) minmax(0,3fr);grid-template-rows:minmax(0,1fr);
  padding:calc(var(--au,1px)*32);column-gap:calc(var(--au,1px)*32);row-gap:calc(var(--au,1px)*20)}
.strip-detail .detail-head{display:none}
.strip-detail .detail-sub{margin-bottom:calc(var(--au,1px)*16)}
.strip-detail .detail-body{font-size:calc(var(--au,1px)*21)}
.strip-detail .facts{gap:calc(var(--au,1px)*12) calc(var(--au,1px)*28)}
.stage .strip-detail .attach-btn{font-size:calc(var(--au,1px)*20);padding:calc(var(--au,1px)*12) calc(var(--au,1px)*24)}
.sc-folders{position:absolute;inset:0;overflow:hidden}
.folder{position:absolute;left:0;right:0;height:100%;transition:top .45s ease;pointer-events:none}
.stage .folder-tab{position:absolute;top:0;width:28%;border:0;border-radius:24px 24px 0 0;padding:0 20px;z-index:1;
  display:flex;align-items:center;justify-content:center;pointer-events:auto;overflow:visible}
.down .folder-tab{width:36%}
.folder-name{font-family:var(--font-heading);font-size:var(--fs-label);font-weight:700;letter-spacing:.12em;
  text-transform:uppercase;white-space:nowrap}
.folder-body{position:absolute;left:0;right:0;bottom:0;pointer-events:auto;box-shadow:0 -4px 18px rgba(0,0,0,.25)}
.folder-page{display:flex;gap:calc(var(--fu,1px)*40);padding:calc(var(--fu,1px)*20) calc(var(--fu,1px)*40);overflow:hidden}
.down .folder-page{flex-direction:column;gap:20px}
.folder-typed,.folder-words{white-space:pre-line;min-width:8em}
.folder-points{flex:0 0 24%;margin:0;padding:0 24px 0 28px;font-size:var(--fs-sub);line-height:1.35;
  border-right:2px solid currentColor;align-self:stretch;overflow:hidden}
.down .folder-points{flex:0 0 auto;border-right:0}
.folder-points li{margin-bottom:.8em}
.folder-points li::marker{color:var(--label)}
.folder-empty{font-style:italic}
.stage .folder-slot{border:3px dashed currentColor;border-radius:var(--radius);background:transparent;color:inherit;
  font-size:var(--fs-text);cursor:pointer}
.folder-main{flex:1;min-width:0;min-height:0;display:flex;flex-direction:column;overflow-y:auto}
.folder-main h2{font-family:var(--font-heading);font-size:var(--fs-heading);line-height:1.1;margin:12px 0 4px;color:var(--label)}
.folder-main p{font-size:var(--fs-text);line-height:1.4;margin:0 0 .6em}
.folder-pic{flex:1;min-height:40%}
.folder-more{flex:0 0 22%;min-width:0;overflow-y:auto}
.folder-more:empty{display:none}
.down .folder-more{flex:0 0 auto}
.facts{margin:0 0 20px;display:flex;flex-wrap:wrap;gap:16px 40px}
.fact dt{font-size:var(--fs-label);font-weight:700;color:var(--label)}
.fact dd{margin:0;font-size:var(--fs-sub);overflow-wrap:anywhere}
.filter-menu{position:relative;z-index:40}
.filter-list{position:absolute;left:0;top:calc(100% + 8px);display:flex;flex-direction:column;align-items:stretch;gap:8px;
  padding:12px;min-width:100%;background:var(--surface);color:var(--on-surface);border-radius:var(--radius);
  box-shadow:0 10px 30px rgba(0,0,0,.25);white-space:nowrap}
.stage .sc-add{position:absolute;right:0;bottom:0;z-index:210;width:max(56px,calc(30 * var(--px,0px)));
  height:max(56px,calc(30 * var(--px,0px)));border-radius:50%;border:0;padding:0;background:var(--accent);
  color:var(--on-accent);font-size:max(36px,calc(22 * var(--px,0px)));line-height:1}
/* The selected one's bar sits above it, outside the box. */
.strip:has(.sc-selected){overflow:visible}
.stage .sc-edit.folder-tab,.stage .sc-edit.strip-face{overflow:visible}
@media (prefers-reduced-motion:reduce){.stage .sc-card,.strip,.folder{transition:none}}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_with_bullets_become_a_list() {
        assert_eq!(
            blocks("• One\n• Two\n\nThen words.\n\n- Three"),
            vec![
                Block::List(vec!["One".into(), "Two".into()]),
                Block::Words("Then words.".into()),
                Block::List(vec!["Three".into()]),
            ]
        );
        assert_eq!(
            blocks("Costs - roughly\n• mixed"),
            vec![Block::Words("Costs - roughly\n• mixed".into())]
        );
    }

    #[test]
    fn the_wheel_loops_and_curves_in_from_its_side() {
        assert_eq!(from_middle(0, 6.0, 7), 1.0);
        assert_eq!(from_middle(6, 0.0, 7), -1.0);
        let (middle, _, tilt) = on_wheel(Side::Left, 0.0, 1700.0, 800.0);
        let (end, _, _) = on_wheel(Side::Left, 2.0, 1700.0, 800.0);
        assert!(end < middle && tilt == 0.0);
        assert!(on_wheel(Side::Right, 2.0, 1700.0, 800.0).0 > 1700.0 - middle);
        assert!(on_wheel(Side::Bottom, 2.0, 900.0, 1500.0).1 > 1500.0 * 0.36);
    }

    #[test]
    fn a_wheel_with_few_cards_repeats_them_whole_rounds_at_a_time() {
        assert_eq!([1, 3, 4, 6, 7].map(places), [6, 6, 8, 6, 7]);
        assert_eq!(places(0), 0);
    }

    #[test]
    fn an_open_folder_has_the_others_above_and_below_it() {
        let top = |i, open| folder_top(i, 4, open, 800.0, 70.0);
        assert_eq!((top(1, None), top(3, None)), (200.0, 600.0));
        assert_eq!(top(1, Some(1)), 70.0);
        assert_eq!((top(2, Some(1)), top(3, Some(1))), (660.0, 730.0));
    }
}
