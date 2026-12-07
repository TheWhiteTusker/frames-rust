//! Dragging a long timeline. One component used by every timeline style, in the player, the editor
//! and (standing still at the start) in thumbnails. The track is moved with a transform rather than
//! the browser's own scrolling, so mouse, touch and screens all get the same momentum and soft ends.

use crate::edit::{edit_ctx, NodePath};
use frames_core::ItemId;
use leptos::{html, prelude::*, wasm_bindgen::JsCast};
use std::time::Duration;

/// Provided by the player around the frame, so the position survives a visit to an item.
#[derive(Clone, Copy)]
pub(crate) struct Playing {
    /// How far along the track the view is, in design pixels.
    pub pos: RwSignal<f64>,
    /// Someone has already dragged: the "Drag to explore" hint stays away.
    pub dragged: RwSignal<bool>,
    /// Auto-play is running (a touch stops it).
    pub auto: Signal<bool>,
    /// Arrow keys move the focus, and the view follows it.
    pub remote: bool,
    /// The item Auto-play is going to next, when it opens each item's details.
    pub target: Signal<Option<ItemId>>,
    /// Auto-play has arrived at `target`, or (without one) has shown the whole track.
    pub done: Callback<()>,
}

/// A press that moves further than this (screen pixels) is a drag, not a tap.
pub const DRAG_THRESHOLD: f64 = 8.0;
/// Auto-play: design pixels per second on a 1080 frame, and the rest on each item.
const AUTO_SPEED: f64 = 220.0;
const AUTO_DWELL: f64 = 3.0;
const FRAME_SECS: f64 = 0.016;

/// Where a drag to `raw` actually puts the view: it gives way only a little past either end.
pub fn rubber(raw: f64, max: f64) -> f64 {
    if raw < 0.0 {
        raw * 0.35
    } else if raw > max {
        max + (raw - max) * 0.35
    } else {
        raw
    }
}

/// One step of the glide after a drag is let go: friction inside the track, a spring back outside
/// it. Returns the new position and velocity.
pub fn fling_step(pos: f64, vel: f64, max: f64, dt: f64) -> (f64, f64) {
    let end = pos.clamp(0.0, max);
    if (pos - end).abs() > 0.5 {
        let vel = vel * (-dt * 22.0).exp();
        let pos = pos + vel * dt;
        let end = pos.clamp(0.0, max);
        (pos + (end - pos) * (1.0 - (-dt * 12.0).exp()), vel)
    } else {
        (pos + vel * dt, vel * (-dt * 3.2).exp())
    }
}

/// Where Auto-play rests: the start, then each item centred, without repeats.
pub fn auto_stops(centres: &[f64], view: f64, max: f64) -> Vec<f64> {
    let mut stops = vec![0.0];
    for c in centres {
        let at = (c - view / 2.0).clamp(0.0, max);
        if stops.last().is_some_and(|last| at - last > 1.0) {
            stops.push(at);
        }
    }
    stops
}

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Rest,
    Fling(f64),
    Glide(f64),
}

#[derive(Clone, Copy)]
struct Press {
    from: f64,
    start: f64,
    last: f64,
    last_ms: f64,
    vel: f64,
    moved: bool,
}

/// The size of one design pixel on screen.
fn scale_of(el: &web_sys::Element) -> f64 {
    let laid_out = el
        .dyn_ref::<web_sys::HtmlElement>()
        .map_or(0, web_sys::HtmlElement::offset_width);
    let shown = el.get_bounding_client_rect().width();
    if laid_out > 0 && shown > 0.0 {
        shown / f64::from(laid_out)
    } else {
        1.0
    }
}

/// Where a drag puts the track, in design pixels. The pointer moves in screen pixels, and `scale`
/// is the size of one design pixel on screen (Fit, 50% and 100% each have their own).
fn dragged_to(start: f64, from: f64, at: f64, scale: f64) -> f64 {
    start + (from - at) / scale
}

fn wanted(playing: Option<Playing>) -> Option<ItemId> {
    playing.and_then(|p| p.target.try_get_untracked().flatten())
}

/// Where a track reports how far it can move, its visible length, and whether it runs downwards,
/// so the editor can draw a scroll bar for it.
#[derive(Clone, Copy)]
pub(crate) struct TrackReach(pub RwSignal<(f64, f64, bool)>);

#[component]
pub(crate) fn Panner(
    vertical: bool,
    /// Visible length and full length of the track, in design pixels.
    view_len: f64,
    track_len: f64,
    /// Design pixels per 1080 of the frame's short side.
    unit: f64,
    /// Each item and where its centre is along the visible track.
    marks: Vec<(ItemId, f64)>,
    class: &'static str,
    style: String,
    /// Extra length the track has just now, such as an opened strip.
    #[prop(optional)]
    grow: Option<Signal<f64>>,
    children: Children,
) -> impl IntoView {
    let edit = edit_ctx();
    let playing = if edit.is_none() {
        use_context::<Playing>()
    } else {
        None
    };
    // How far the track can be moved.
    let limit = move || (track_len + grow.map_or(0.0, |g| g.get_untracked()) - view_len).max(0.0);
    // The same, for what has to be redrawn when the track grows.
    let shown_limit = move || {
        if let Some(g) = grow {
            g.track();
        }
        limit()
    };
    let pos = match (edit, playing) {
        (Some(ctx), _) => ctx.scroll,
        (None, Some(p)) => p.pos,
        _ => RwSignal::new(0.0),
    };
    if pos.get_untracked() > limit() {
        pos.set(limit());
    }
    let dragged = playing.map_or_else(|| RwSignal::new(false), |p| p.dragged);

    let el = NodeRef::<html::Div>::new();
    let motion = StoredValue::new(Motion::Rest);
    let press = StoredValue::new(None::<Press>);
    let swallow_click = StoredValue::new(false);
    let grabbing = RwSignal::new(false);
    let centres: Vec<f64> = marks.iter().map(|m| m.1).collect();

    if let Some(ctx) = edit {
        ctx.extent.set((limit(), view_len));
        // Bring an item chosen elsewhere (the tree, a new item) into view, once per choice.
        let marks = marks.clone();
        Effect::new(move |_| {
            let id = ctx.selected.get().and_then(NodePath::item);
            if ctx.revealed.get_untracked() == id {
                return;
            }
            ctx.revealed.set(id);
            let Some(c) = id.and_then(|id| marks.iter().find(|m| m.0 == id).map(|m| m.1)) else {
                return;
            };
            let now = pos.get_untracked();
            let margin = 180.0 * unit;
            if c < now + margin || c > now + view_len - margin {
                pos.set((c - view_len / 2.0).clamp(0.0, limit()));
            }
        });
    }

    if let Some(TrackReach(report)) = use_context::<TrackReach>() {
        Effect::new(move |_| report.set((shown_limit(), view_len, vertical)));
    }

    // The clock behind momentum, gliding to a focused item, and Auto-play.
    if edit.is_some() || playing.is_some() {
        let stops = auto_stops(&centres, view_len, limit());
        let short_wait = (centres.len() as f64 * 2.0).max(8.0);
        // Which stop Auto-play is heading for or resting on, and the rest left there.
        let tour = StoredValue::new((0usize, AUTO_DWELL));
        let marks_for_clock = marks.clone();
        let arrived = StoredValue::new(None::<ItemId>);
        let handle = set_interval_with_handle(
            move || {
                if press.try_get_value().flatten().is_some() {
                    return;
                }
                let (Some(now), Some(state)) = (pos.try_get_untracked(), motion.try_get_value())
                else {
                    return;
                };
                let auto = playing.is_some_and(|p| p.auto.try_get_untracked() == Some(true));
                match state {
                    Motion::Fling(vel) => {
                        let (next, vel) = fling_step(now, vel, limit(), FRAME_SECS);
                        pos.set(next);
                        let inside = next >= -0.5 && next <= limit() + 0.5;
                        if inside && vel.abs() < 8.0 {
                            pos.set(next.clamp(0.0, limit()));
                            motion.set_value(Motion::Rest);
                        } else {
                            motion.set_value(Motion::Fling(vel));
                        }
                    }
                    Motion::Glide(to) => {
                        let next = now + (to - now) * (1.0 - (-FRAME_SECS * 10.0).exp());
                        if (to - next).abs() < 1.0 {
                            pos.set(to);
                            motion.set_value(Motion::Rest);
                        } else {
                            pos.set(next);
                        }
                    }
                    Motion::Rest if auto && wanted(playing).is_some() => {
                        let Some(id) = wanted(playing) else { return };
                        let to = marks_for_clock
                            .iter()
                            .find(|m| m.0 == id)
                            .map_or(0.0, |m| (m.1 - view_len / 2.0).clamp(0.0, limit()));
                        if (to - now).abs() > 0.5 {
                            let step = AUTO_SPEED * unit * FRAME_SECS;
                            pos.set(if to > now {
                                (now + step).min(to)
                            } else {
                                (now - step).max(to)
                            });
                        } else if arrived.get_value() != Some(id) {
                            arrived.set_value(Some(id));
                            if let Some(p) = playing {
                                p.done.run(());
                            }
                        }
                    }
                    Motion::Rest if auto => {
                        let (at, rest) = tour.get_value();
                        let to = stops.get(at).copied().unwrap_or(0.0);
                        if (to - now).abs() > 0.5 {
                            let step = AUTO_SPEED * unit * FRAME_SECS;
                            pos.set(if to > now {
                                (now + step).min(to)
                            } else {
                                (now - step).max(to)
                            });
                        } else if rest > 0.0 {
                            let rest = if limit() <= 0.0 && rest == AUTO_DWELL {
                                short_wait
                            } else {
                                rest
                            };
                            tour.set_value((at, rest - FRAME_SECS));
                        } else if at + 1 < stops.len() {
                            tour.set_value((at + 1, AUTO_DWELL));
                        } else {
                            tour.set_value((0, AUTO_DWELL));
                            motion.set_value(Motion::Glide(0.0));
                            if let Some(p) = playing {
                                p.done.run(());
                            }
                        }
                    }
                    Motion::Rest => {}
                }
            },
            Duration::from_millis(16),
        );
        if let Ok(handle) = handle {
            on_cleanup(move || handle.clear());
        }
    }

    let end_press = move |at_ms: f64| {
        let Some(p) = press.get_value() else { return };
        press.set_value(None);
        grabbing.set(false);
        if p.moved {
            // A pause before letting go means no throw.
            let still = at_ms - p.last_ms > 90.0;
            motion.set_value(Motion::Fling(if still { 0.0 } else { p.vel }));
        }
    };
    let along = move |e: &leptos::ev::PointerEvent| {
        f64::from(if vertical { e.client_y() } else { e.client_x() })
    };

    let track_style = move || {
        let at = pos.get();
        if vertical {
            format!("transform:translate3d(0,{:.1}px,0)", -at)
        } else {
            format!("transform:translate3d({:.1}px,0,0)", -at)
        }
    };
    let hints = playing.is_some() && (limit() > 0.0 || grow.is_some());
    let before = move || hints && shown_limit() > 0.0 && pos.get() > 2.0;
    let after = move || hints && pos.get() < shown_limit() - 2.0;
    let thumb = move || {
        let max = shown_limit();
        let share = (view_len / (view_len + max).max(1.0)).clamp(0.08, 1.0);
        let at = (pos.get() / max.max(1.0)).clamp(0.0, 1.0);
        format!(
            "width:{:.2}%;left:{:.2}%;opacity:{}",
            share * 100.0,
            at * (1.0 - share) * 100.0,
            u8::from(max > 0.0)
        )
    };

    view! {
        <div
            node_ref=el
            class=format!("pan {class}")
            class:pan-vertical=vertical
            class:pan-can=move || { shown_limit() > 0.0 }
            class:pan-grabbing=move || grabbing.get()
            style=style
            on:pointerdown=move |e| {
                swallow_click.set_value(false);
                motion.set_value(Motion::Rest);
                if limit() <= 0.0 || (e.pointer_type() == "mouse" && e.button() != 0) {
                    return;
                }
                let on_control = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|t| {
                        t.closest(".tl2-typing, .tl2-toolbar, .tlx-tb, .tl2-plus, .tlx-add, .strip-detail, input")
                            .ok()
                            .flatten()
                            .is_some()
                    });
                if on_control {
                    return;
                }
                let at = along(&e);
                press
                    .set_value(
                        Some(Press {
                            from: at,
                            start: pos.get_untracked(),
                            last: at,
                            last_ms: e.time_stamp(),
                            vel: 0.0,
                            moved: false,
                        }),
                    );
            }
            on:pointermove=move |e| {
                let (Some(mut p), Some(view)) = (press.get_value(), el.get_untracked()) else {
                    return;
                };
                if e.buttons() == 0 {
                    end_press(e.time_stamp());
                    return;
                }
                let at = along(&e);
                if !p.moved {
                    if (at - p.from).abs() <= DRAG_THRESHOLD {
                        return;
                    }
                    p.moved = true;
                    swallow_click.set_value(true);
                    grabbing.set(true);
                    dragged.set(true);
                    let _ = view.set_pointer_capture(e.pointer_id());
                }
                let scale = scale_of(&view);
                let now = e.time_stamp();
                let dt = ((now - p.last_ms) / 1000.0).max(0.008);
                p.vel = p.vel * 0.3 + (p.last - at) / scale / dt * 0.7;
                p.last = at;
                p.last_ms = now;
                press.set_value(Some(p));
                pos.set(rubber(dragged_to(p.start, p.from, at, scale), limit()));
            }
            on:pointerup=move |e| end_press(e.time_stamp())
            on:pointercancel=move |e| end_press(e.time_stamp())
            // The click that ends a drag must not open or select anything.
            on:click:capture=move |e| {
                if swallow_click.get_value() {
                    swallow_click.set_value(false);
                    e.stop_propagation();
                    e.prevent_default();
                }
            }
            on:click=move |_| {
                if let Some(ctx) = edit {
                    ctx.editing.set(None);
                    ctx.on_select.run(None);
                }
            }
            on:wheel=move |e| {
                let Some(view) = el.get_untracked() else { return };
                if limit() <= 0.0 || (edit.is_none() && playing.is_none()) {
                    return;
                }
                // An opened strip scrolls its own words.
                if e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|t| t.closest(".strip-detail").ok().flatten().is_some())
                {
                    return;
                }
                let (dx, dy) = (e.delta_x(), e.delta_y());
                let delta = if vertical || dy.abs() > dx.abs() { dy } else { dx };
                e.prevent_default();
                motion.set_value(Motion::Rest);
                dragged.set(true);
                pos.set((pos.get_untracked() + delta / scale_of(&view)).clamp(0.0, limit()));
            }
            on:focusin=move |e| {
                if !playing.is_some_and(|p| p.remote) || limit() <= 0.0 {
                    return;
                }
                let (Some(view), Some(target)) = (
                    el.get_untracked(),
                    e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()),
                ) else {
                    return;
                };
                let (v, t) = (view.get_bounding_client_rect(), target.get_bounding_client_rect());
                let off = if vertical {
                    (t.y() + t.height() / 2.0) - (v.y() + v.height() / 2.0)
                } else {
                    (t.x() + t.width() / 2.0) - (v.x() + v.width() / 2.0)
                };
                let to = pos.get_untracked() + off / scale_of(&view);
                motion.set_value(Motion::Glide(to.clamp(0.0, limit())));
            }
        >
            <div class="pan-track" style=track_style>
                {children()}
            </div>
            {hints
                .then(|| {
                    view! {
                        <div class="pan-fade pan-fade-start" class:on=before></div>
                        <div class="pan-fade pan-fade-end" class:on=after></div>
                        <div class="pan-bar">
                            <i style=thumb></i>
                        </div>
                        {move || {
                            (!dragged.get())
                                .then(|| view! { <div class="pan-hint">"Drag to explore"</div> })
                        }}
                    }
                })}
        </div>
    }
}

pub const CSS: &str = r#"
.pan{position:absolute;left:0;right:0;bottom:0;overflow:hidden;overflow:clip;touch-action:none;pointer-events:auto}
.pan-can{cursor:grab}
.pan-can:not(:has(.tl2-typing)){user-select:none;-webkit-user-select:none}
.pan-can img,.pan-can video{-webkit-user-drag:none}
.pan-grabbing,.pan-grabbing *{cursor:grabbing!important}
.pan-track{position:absolute;inset:0;will-change:transform}
.pan-fade{position:absolute;top:0;bottom:0;width:7%;opacity:0;transition:opacity .25s;pointer-events:none;z-index:9}
.pan-fade.on{opacity:1}
.pan-fade-start{left:0;background:linear-gradient(to right,var(--bg),transparent)}
.pan-fade-end{right:0;background:linear-gradient(to left,var(--bg),transparent)}
.pan-vertical .pan-fade{left:0;right:0;width:auto;height:7%}
.pan-vertical .pan-fade-start{bottom:auto;background:linear-gradient(to bottom,var(--bg),transparent)}
.pan-vertical .pan-fade-end{top:auto;background:linear-gradient(to top,var(--bg),transparent)}
.pan-bar{position:absolute;left:30%;right:30%;bottom:14px;height:6px;border-radius:3px;pointer-events:none;z-index:10;
  background:color-mix(in srgb,var(--muted) 30%,transparent)}
.pan-bar>i{position:absolute;top:0;bottom:0;border-radius:3px;background:var(--accent)}
.pan-hint{position:absolute;left:50%;bottom:36px;transform:translateX(-50%);padding:10px 24px;border-radius:999px;
  background:rgba(16,18,22,.9);color:#fff;font-family:var(--font-body);font-size:24px;pointer-events:none;z-index:10;
  box-shadow:0 8px 24px rgba(0,0,0,.35)}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_moves_the_track_with_the_pointer_at_every_zoom() {
        // A 3840 px wide frame shown at Fit (a quarter), 50% and 100%.
        for scale in [0.25, 0.5, 1.0] {
            // The pointer crosses a tenth of the picture: the track moves a tenth of the frame.
            let across = 3840.0 * scale / 10.0;
            let to = dragged_to(100.0, 900.0, 900.0 - across, scale);
            assert!((to - 484.0).abs() < 1e-9, "{scale}: {to}");
        }
    }

    #[test]
    fn dragging_past_an_end_gives_way_only_a_little() {
        assert_eq!(rubber(50.0, 100.0), 50.0);
        assert!(rubber(-100.0, 100.0) > -40.0);
        assert!(rubber(200.0, 100.0) < 140.0);
    }

    #[test]
    fn a_throw_settles_inside_the_track() {
        for throw in [6000.0, -6000.0, 300.0] {
            let (mut pos, mut vel) = (400.0, throw);
            for _ in 0..600 {
                (pos, vel) = fling_step(pos, vel, 1000.0, 0.016);
                assert!(pos > -200.0 && pos < 1200.0, "no wild overshoot: {pos}");
            }
            assert!((-0.5..=1000.5).contains(&pos), "{throw}: {pos}");
            assert!(vel.abs() < 8.0);
        }
    }

    #[test]
    fn auto_play_stops_at_the_start_then_on_each_item_reachable() {
        let stops = auto_stops(&[100.0, 500.0, 900.0, 1300.0, 1700.0], 1000.0, 800.0);
        assert_eq!(stops, vec![0.0, 400.0, 800.0]);
        assert_eq!(auto_stops(&[100.0, 200.0], 1000.0, 0.0), vec![0.0]);
    }
}
