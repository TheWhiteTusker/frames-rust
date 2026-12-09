//! A touchpoint on a screen: its marker, and the popup it opens.

use crate::{
    icons::MarkerIcon,
    mapview::MapPicture,
    media::{media_url, MediaKinds},
    showcase::{ChevronArrow, CHEVRON_LEFT, CHEVRON_RIGHT},
    stage::{css_safe, theme_vars},
    video::SlideVideo,
};
use frames_core::{contrast_text, Theme, Touch, TouchMedia, TouchPin, TouchStyle};
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use std::time::Duration;
use uuid::Uuid;

/// A popup left alone closes by itself.
pub(crate) const LEFT_ALONE: Duration = Duration::from_secs(30);

/// Where an element's contents are on the window: left, top, width, height. A section's picture
/// is shown whole inside its space, so it is the picture itself that counts, not the space.
pub fn shown_box(el: &web_sys::Element) -> [f64; 4] {
    let rect = |e: &web_sys::Element| {
        let r = e.get_bounding_client_rect();
        [r.x(), r.y(), r.width(), r.height()]
    };
    let pic = el
        .get_attribute("data-pin")
        .is_some_and(|p| p.starts_with("pic:"));
    // A map is drawn whole too, in the shape its drawing says.
    if let Some(map) = pic
        .then(|| el.query_selector("svg.map-picture").ok().flatten())
        .flatten()
    {
        let shape = map.get_attribute("viewBox").and_then(|v| {
            let mut n = v.split_whitespace().skip(2).map(str::parse::<f64>);
            Some(n.next()?.ok()? / n.next()?.ok()?.max(1.0))
        });
        return shape.map_or_else(|| rect(&map), |ratio| contained(rect(&map), ratio));
    }
    let picture = pic
        .then(|| el.query_selector("img, video").ok().flatten())
        .flatten();
    let Some(picture) = picture else {
        return rect(el);
    };
    let natural = picture
        .dyn_ref::<web_sys::HtmlImageElement>()
        .map(|i| (i.natural_width(), i.natural_height()))
        .or_else(|| {
            picture
                .dyn_ref::<web_sys::HtmlVideoElement>()
                .map(|v| (v.video_width(), v.video_height()))
        });
    match natural {
        Some((w, h)) if w > 0 && h > 0 => {
            // Turned a quarter, it is as wide as it was tall.
            let sideways = picture.closest(".turned-side").ok().flatten().is_some();
            let (w, h) = if sideways { (h, w) } else { (w, h) };
            contained(rect(&picture), f64::from(w) / f64::from(h))
        }
        _ => rect(&picture),
    }
}

/// The part of a box a picture of this shape fills when it is shown whole.
fn contained([x, y, w, h]: [f64; 4], ratio: f64) -> [f64; 4] {
    let (cw, ch) = if w / h.max(1.0) > ratio {
        (h * ratio, h)
    } else {
        (w, w / ratio)
    };
    [x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch]
}

/// How large an element is drawn compared with its size on the screen (a side card is smaller).
fn zoomed(el: &web_sys::Element) -> f64 {
    let laid_out = el
        .dyn_ref::<web_sys::HtmlElement>()
        .map_or(0, web_sys::HtmlElement::offset_width);
    if laid_out > 0 {
        el.get_bounding_client_rect().width() / f64::from(laid_out)
    } else {
        1.0
    }
}

/// Where a pinned touchpoint is now: percent across and down `area`, and how much its element is
/// scaled. `None` when the element is not on the screen.
pub(crate) fn spot(area: &web_sys::Element, pin: &TouchPin) -> Option<(f32, f32, f32)> {
    let stage = area.closest(".stage").ok()??;
    let target = stage
        .query_selector(&format!("[data-pin=\"{}\"]", pin.to))
        .ok()??;
    let [ax, ay, aw, ah] = shown_box(area);
    let [x, y, w, h] = shown_box(&target);
    if aw <= 0.0 || ah <= 0.0 {
        return None;
    }
    let scale = zoomed(&target) / zoomed(area).max(0.001);
    Some((
        ((x + f64::from(pin.x) * w - ax) / aw * 100.0) as f32,
        ((y + f64::from(pin.y) * h - ay) / ah * 100.0) as f32,
        scale as f32,
    ))
}

/// The element under a point of `area` (in percent) for a touchpoint to stay on: the smallest one
/// there. `None` over empty space.
pub(crate) fn pin_at(area: &web_sys::Element, x: f32, y: f32, own: Uuid) -> Option<TouchPin> {
    let stage = area.closest(".stage").ok()??;
    let [ax, ay, aw, ah] = shown_box(area);
    let (px, py) = (
        ax + f64::from(x) / 100.0 * aw,
        ay + f64::from(y) / 100.0 * ah,
    );
    let own = format!("layer:{own}");
    let all = stage.query_selector_all("[data-pin]").ok()?;
    (0..all.length())
        .filter_map(|i| all.item(i)?.dyn_into::<web_sys::Element>().ok())
        .filter_map(|el| {
            let to = el.get_attribute("data-pin").filter(|p| *p != own)?;
            let [x, y, w, h] = shown_box(&el);
            let inside =
                w > 0.0 && h > 0.0 && (x..=x + w).contains(&px) && (y..=y + h).contains(&py);
            inside.then(|| {
                let pin = TouchPin {
                    to,
                    x: ((px - x) / w) as f32,
                    y: ((py - y) / h) as f32,
                };
                (w * h, pin)
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, pin)| pin)
}

/// The marker's own colours: its fill, what is drawn on it, and the outline's other tone. The two
/// tones are light and dark, so one of them stands out from whatever is behind (4.5:1).
fn marker_vars(t: &Touch, theme: &Theme, unit: f64) -> String {
    let fill = theme.ink(t.ink).unwrap_or(&theme.accent).to_string();
    let words = contrast_text(&fill);
    let ring = contrast_text(&words);
    format!(
        "--tp:{:.1}px;--tp-fill:{};--on-tp:{words};--tp-ring:{ring}",
        t.px() * unit,
        css_safe(&fill)
    )
}

/// The marker alone: what is drawn, not what is pressed.
#[component]
pub fn TouchMark(
    touch: Touch,
    /// What a Numbered one shows.
    number: usize,
    theme: Theme,
    /// Pixels per 1080 of the screen's short side.
    unit: f64,
) -> impl IntoView {
    let class = match touch.style {
        TouchStyle::Dot => "tp tp-dot",
        TouchStyle::Pulse => "tp tp-pulse",
        TouchStyle::Ring => "tp tp-ring",
        TouchStyle::Numbered => "tp tp-numbered",
        TouchStyle::Pin => "tp tp-pin",
        TouchStyle::Icon => "tp tp-icon",
    };
    let inside = match touch.style {
        TouchStyle::Numbered => view! { <b>{number}</b> }.into_any(),
        TouchStyle::Icon => view! { <MarkerIcon id=touch.icon.clone() /> }.into_any(),
        TouchStyle::Pin => view! {
            <svg viewBox="0 0 24 24" aria-hidden="true">
                <path d="M12 23C12 23 3.5 14.5 3.5 9a8.5 8.5 0 0 1 17 0c0 5.5-8.5 14-8.5 14z" />
                <circle cx="12" cy="9" r="3" />
            </svg>
        }
        .into_any(),
        _ => ().into_any(),
    };
    let label = (touch.show_label && !touch.label.trim().is_empty())
        .then(|| view! { <span class="tp-label">{touch.label.clone()}</span> });
    view! {
        <span class="tp-wrap" style=format!("{}{}", theme_vars(&theme), marker_vars(&touch, &theme, unit))>
            <span class=class>{inside}</span>
            {label}
        </span>
    }
}

/// The card a touchpoint opens, over the screen: its slides on the left, its label and words on
/// the right (underneath on a tall screen). Tapping outside it, or ×, closes it.
#[component]
pub fn TouchPopup(
    touch: Touch,
    theme: Theme,
    unit: f64,
    /// The screen is taller than it is wide.
    tall: bool,
    on_close: Callback<()>,
) -> impl IntoView {
    // Counts touches: each one starts the wait again.
    let touched = RwSignal::new(0u32);
    let close = NodeRef::<leptos::html::Button>::new();
    if cfg!(target_arch = "wasm32") {
        Effect::new(move |_| {
            let mine = touched.get();
            set_timeout(
                move || {
                    // A playing video is being watched; pausing or ending it starts the wait again.
                    let watching = close
                        .try_get_untracked()
                        .flatten()
                        .and_then(|b| b.parent_element()?.query_selector("video").ok()?)
                        .and_then(|v| v.dyn_into::<web_sys::HtmlMediaElement>().ok())
                        .is_some_and(|v| !v.paused() && !v.ended());
                    if !watching && touched.try_get_untracked() == Some(mine) {
                        on_close.run(());
                    }
                },
                LEFT_ALONE,
            );
        });
        // The keyboard goes into the popup, and back to where it was when the popup closes.
        let from = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
        Effect::new(move |_| {
            if let Some(button) = close.get() {
                let _ = button.focus();
            }
        });
        let from = send_wrapper::SendWrapper::new(from);
        on_cleanup(move || {
            if let Some(el) = from.take().filter(|el| el.is_connected()) {
                let _ = el.focus();
            }
        });
    }
    let poke = move || touched.update(|n| *n += 1);
    let words = touch.body.trim().to_string();
    let label = touch.label.trim().to_string();
    let shape = match (touch.media.is_empty(), words.is_empty()) {
        (true, _) => "tp-card tp-words-only",
        (false, true) => "tp-card tp-media-only",
        (false, false) => "tp-card tp-both",
    };
    let slides = (!touch.media.is_empty()).then(|| {
        view! { <PopupSlides media=touch.media.clone() on_turn=Callback::new(move |()| poke()) /> }
    });
    let side = view! {
        <div class="tp-side">
            {(!label.is_empty()).then(|| view! { <h3>{label}</h3> })}
            {(!words.is_empty()).then(|| view! { <p class="tp-body">{words}</p> })}
        </div>
    };
    view! {
        <div
            class="tp-veil"
            class:tp-tall=tall
            style=format!("{}--au:{unit}px;--tpu:{unit}px", theme_vars(&theme))
            on:pointerdown=move |_| poke()
            on:pause:capture=move |_| poke()
            on:ended:capture=move |_| poke()
            on:keydown=move |_| poke()
            on:wheel=move |_| poke()
            on:click=move |e| {
                e.stop_propagation();
                on_close.run(());
            }
        >
            <div class=shape role="dialog" aria-modal="true" on:click=|e| e.stop_propagation()>
                <button type="button" class="tp-close" aria-label="Close" node_ref=close
                    on:click=move |_| on_close.run(())>
                    "×"
                </button>
                {slides}
                {side}
            </div>
        </div>
    }
}

/// One slide at a time, never cropped: arrows, dots or a swipe move between them. A video starts
/// as its slide comes up.
#[component]
fn PopupSlides(media: Vec<TouchMedia>, on_turn: Callback<()>) -> impl IntoView {
    let n = media.len();
    let at = RwSignal::new(0usize);
    let from = StoredValue::new(None::<(i32, i32)>);
    let swiped = StoredValue::new(false);
    let kinds = use_context::<MediaKinds>().unwrap_or_default();
    let turn = move |by: isize| {
        at.update(|a| *a = (*a as isize + by).rem_euclid(n.max(1) as isize) as usize);
        on_turn.run(());
    };
    let shown = move || {
        media.get(at.get()).cloned().map(|m| {
            let slide = match m.map {
                Some(map) => view! { <MapPicture id=m.id map /> }.into_any(),
                None if kinds.is_video(m.id) => view! {
                    <SlideVideo id=m.id voice_over=None swiped covered=Signal::stored(false) autoplay=true />
                }
                .into_any(),
                None => view! { <img src=media_url(m.id) alt=m.caption.clone() draggable="false" /> }
                    .into_any(),
            };
            view! {
                <div class="tp-slide">{slide}</div>
                {(!m.caption.is_empty()).then(|| view! { <p class="tp-caption">{m.caption.clone()}</p> })}
            }
        })
    };
    view! {
        <div class="tp-media">
            <div
                class="tp-stage"
                on:pointerdown=move |e| {
                    swiped.set_value(false);
                    from.set_value(Some((e.client_x(), e.client_y())));
                }
                on:pointerup=move |e| {
                    if let Some((x, y)) = from.get_value() {
                        from.set_value(None);
                        let (dx, dy) = (e.client_x() - x, e.client_y() - y);
                        if n > 1 && dx.abs() >= 50 && dx.abs() > dy.abs() {
                            swiped.set_value(true);
                            turn(if dx < 0 { 1 } else { -1 });
                        }
                    }
                }
            >
                {shown}
                {(n > 1)
                    .then(|| {
                        view! {
                            <ChevronArrow path=CHEVRON_LEFT class="tp-prev" label="Previous slide"
                                on_press=Callback::new(move |()| turn(-1)) />
                            <ChevronArrow path=CHEVRON_RIGHT class="tp-next" label="Next slide"
                                on_press=Callback::new(move |()| turn(1)) />
                        }
                    })}
            </div>
            {(n > 1)
                .then(|| {
                    let dots = (0..n)
                        .map(|i| {
                            view! {
                                <button type="button" class="tp-pip" data-nostop="true"
                                    class:on=move || at.get() == i
                                    aria-label=format!("Slide {} of {n}", i + 1)
                                    on:click=move |_| {
                                        at.set(i);
                                        on_turn.run(());
                                    }></button>
                            }
                        })
                        .collect_view();
                    view! { <div class="tp-pips">{dots}</div> }
                })}
        </div>
    }
}

pub const CSS: &str = r#"
.tp-wrap{position:relative;display:flex;width:var(--tp);height:var(--tp)}
.tp{position:relative;width:100%;height:100%;border-radius:50%;display:flex;align-items:center;justify-content:center;
  background:var(--tp-fill);box-shadow:0 0 0 calc(var(--tp)*.06) var(--on-tp),0 0 0 calc(var(--tp)*.12) var(--tp-ring)}
.tp svg{width:60%;height:60%;fill:none;stroke:var(--on-tp);stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.tp b{font-size:calc(var(--tp)*.5);line-height:1;color:inherit}
.tp-numbered{color:var(--on-tp)}
.tp-pulse::after{content:"";position:absolute;inset:0;border-radius:50%;border:calc(var(--tp)*.1) solid var(--tp-fill);
  animation:tp-pulse 1.6s ease-out infinite}
@keyframes tp-pulse{from{transform:scale(1);opacity:.9}to{transform:scale(2);opacity:0}}
.tp-ring{background:transparent;border:calc(var(--tp)*.18) solid var(--tp-fill);
  box-shadow:0 0 0 calc(var(--tp)*.07) var(--tp-ring),inset 0 0 0 calc(var(--tp)*.07) var(--tp-ring)}
/* The pin's tip is on its place, so it stands above it. */
.tp-pin{background:none;box-shadow:none;border-radius:0;transform:translateY(-50%)}
.tp-pin svg{width:130%;height:130%;fill:var(--tp-fill);stroke:var(--on-tp);stroke-width:1.5;
  filter:drop-shadow(0 0 2px var(--tp-ring))}
.tp-pin circle{fill:var(--on-tp)}
.tp-label{position:absolute;top:calc(100% + var(--tp)*.25);left:50%;transform:translateX(-50%);white-space:nowrap;
  padding:.2em .6em;border-radius:999px;background:var(--bg);color:var(--on-bg);font-family:var(--font-body);
  font-size:calc(var(--tp)*.4);line-height:1.3}
.tp-veil{position:absolute;inset:0;z-index:500;display:flex;align-items:center;justify-content:center;
  background:rgba(0,0,0,.55);pointer-events:auto;cursor:default}
.tp-card{position:relative;display:grid;grid-template-columns:minmax(0,1fr);gap:calc(var(--au,1px)*32);
  width:min(90%,calc(var(--au,1px)*720));max-height:88%;padding:calc(var(--au,1px)*40);overflow:auto;
  border-radius:var(--radius);background:var(--bg);color:var(--on-bg);font-family:var(--font-body);
  box-shadow:0 24px 80px rgba(0,0,0,.4)}
.tp-both{width:min(92%,calc(var(--au,1px)*1500));grid-template-columns:minmax(0,3fr) minmax(0,2fr);align-items:center}
.tp-media-only{width:min(92%,calc(var(--au,1px)*1300))}
.tp-tall .tp-both{grid-template-columns:minmax(0,1fr)}
/* Words alone: the close button has its own corner. Media alone: the label sits above it. */
.tp-words-only .tp-side{padding-right:calc(var(--au,1px)*80)}
.tp-media-only .tp-side{order:-1;padding-right:calc(var(--au,1px)*80);min-height:calc(var(--au,1px)*64)}
.tp-both .tp-side{align-self:stretch;padding-top:calc(var(--au,1px)*72);display:flex;flex-direction:column;
  justify-content:center}
.tp-side{min-width:0}
.tp-side h3{margin:0 0 calc(var(--au,1px)*20);font-family:var(--font-heading);font-size:calc(var(--au,1px)*40);
  line-height:1.2;overflow-wrap:break-word}
.stage .tp-close{position:absolute;top:calc(var(--au,1px)*24);right:calc(var(--au,1px)*24);z-index:2;
  width:calc(var(--au,1px)*56);height:calc(var(--au,1px)*56);min-width:0;min-height:0;padding:0;border:0;
  border-radius:50%;background:var(--accent);color:var(--on-accent);font-size:calc(var(--au,1px)*36);line-height:1}
.tp-body{margin:0;font-size:calc(var(--au,1px)*28);line-height:1.5;white-space:pre-wrap;overflow-wrap:break-word}
.tp-media{min-width:0;display:flex;flex-direction:column;gap:calc(var(--au,1px)*16)}
.tp-stage{position:relative;touch-action:pan-y}
.tp-slide{position:relative;height:calc(var(--au,1px)*620);display:flex;align-items:center;justify-content:center}
.tp-slide>*{width:100%;height:100%;min-width:0}
.tp-slide img{object-fit:contain}
.tp-caption{margin:calc(var(--au,1px)*12) 0 0;text-align:center;font-size:calc(var(--au,1px)*24);overflow-wrap:break-word}
/* The arrows set their own unit, which a DIY page does not have. */
.stage .tp-stage>.chev{position:absolute;top:calc(var(--tpu,1px)*282);width:calc(var(--tpu,1px)*56);
  height:calc(var(--tpu,1px)*56);z-index:3}
.stage .tp-stage>.tp-prev{left:calc(var(--tpu,1px)*12)}
.stage .tp-stage>.tp-next{right:calc(var(--tpu,1px)*12)}
.tp-pips{display:flex;justify-content:center;gap:calc(var(--au,1px)*12)}
.stage .tp-pip{width:calc(var(--au,1px)*18);height:calc(var(--au,1px)*18);min-width:0;min-height:0;padding:0;
  border-radius:50%;border:2px solid var(--accent);background:transparent}
.stage .tp-pip.on{background:var(--accent)}
/* The ring the arrow keys move. */
.stage .tp-btn:focus-visible{outline:5px solid var(--accent);outline-offset:calc(var(--au,1px)*14 + 6px);
  box-shadow:0 0 0 calc(var(--au,1px)*14 + 14px) rgba(255,255,255,.85)}
.stage .tp-veil button:focus-visible{outline:4px solid var(--accent);outline-offset:4px}
@media (prefers-reduced-motion:reduce){.tp-pulse::after{animation:none}}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_picture_sits_in_the_middle_of_its_space() {
        assert_eq!(
            contained([0.0, 0.0, 200.0, 100.0], 1.0),
            [50.0, 0.0, 100.0, 100.0]
        );
        assert_eq!(
            contained([0.0, 0.0, 100.0, 200.0], 2.0),
            [0.0, 75.0, 100.0, 50.0]
        );
    }
}
