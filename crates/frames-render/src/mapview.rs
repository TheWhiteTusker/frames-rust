//! A saved map on screen: the picture taken when it was saved, with the pin drawn on top. Nothing
//! here loads map tiles, so it works offline and on any screen.

use crate::media::{media_url, MediaView};
use frames_core::{MapView, MediaId};
use leptos::{ev, prelude::*};
use std::collections::HashMap;

const CREDIT: &str = "© OpenStreetMap contributors";
/// Pin and text sizes are drawn for a view this wide, and scale with it.
const DRAWN_FOR: f64 = 960.0;
const MAX_ZOOM: f64 = 2.0;

/// A map turned by `rotate` degrees and with rounded edges (`corner` is a CSS length), still whole.
/// It takes the shape of the map, so the edges rounded are the map's own.
#[component]
pub fn MapTurned(
    id: MediaId,
    map: MapView,
    rotate: u16,
    #[prop(optional, into)] corner: String,
    /// Width over height of the space it fills, so a slanted map stays whole.
    #[prop(optional)]
    aspect: Option<f64>,
) -> impl IntoView {
    let a = f64::from(map.width.max(1)) / f64::from(map.height.max(1));
    let fit = crate::media::fit_scale(rotate, aspect.unwrap_or(1.0));
    let mut style = format!("--turn:{rotate}deg;--fit:{fit:.4};--a:{a:.5}");
    if !corner.is_empty() {
        style.push_str(&format!(";--corner:{corner}"));
    }
    let class = if rotate % 180 == 90 {
        "dk-mapbox dk-mapside"
    } else {
        "dk-mapbox"
    };
    view! {
        <div class=class>
            <div class="dk-mapin" style=style>
                <MapPicture id map class="dk-fit" />
            </div>
        </div>
    }
}

/// The picture and its pins, whole and never cropped. Several pins are numbered.
#[component]
pub fn MapPicture(
    id: MediaId,
    map: MapView,
    #[prop(optional, into)] class: String,
    /// A thumbnail: no pin name and no credit, which could not be read at that size.
    #[prop(optional)]
    small: bool,
    /// Left out where the credit is shown in a corner of its own.
    #[prop(optional)]
    no_credit: bool,
    /// A pin was tapped: its place in the list.
    #[prop(optional)]
    on_pin: Option<Callback<usize>>,
    /// The pin to draw larger.
    #[prop(optional, into)]
    chosen: Signal<Option<usize>>,
) -> impl IntoView {
    let (w, h) = (f64::from(map.width.max(1)), f64::from(map.height.max(1)));
    let scale = w / DRAWN_FOR * if small { 2.5 } else { 1.0 };
    let pins = map.pins();
    let many = pins.len() > 1;
    let drawn = pins
        .into_iter()
        .enumerate()
        .map(|(i, pin)| {
            let (x, y) = map.position_of(pin.lat, pin.lon);
            // The name goes on the side with room for it.
            let left = x > w * 0.65;
            let label = (!small && !pin.label.trim().is_empty()).then(|| {
                view! {
                    <text
                        class="map-label"
                        x=if left { "-20" } else { "20" }
                        y="-22"
                        text-anchor=if left { "end" } else { "start" }
                    >
                        {pin.label.clone()}
                    </text>
                }
            });
            let middle = if many {
                view! {
                    <text class="map-number" x="0" y="-23.5" text-anchor="middle">
                        {i + 1}
                    </text>
                }
                .into_any()
            } else {
                view! { <circle class="map-dot" cx="0" cy="-29" r="5.5" /> }.into_any()
            };
            let place = move || {
                let grown = if chosen.get() == Some(i) { 1.35 } else { 1.0 };
                format!("translate({x:.1},{y:.1}) scale({:.3})", scale * grown)
            };
            view! {
                <g
                    class="map-pin"
                    transform=place
                    on:click=move |e| {
                        if let Some(open) = on_pin {
                            e.stop_propagation();
                            open.run(i);
                        }
                    }
                >
                    // A wider, unseen circle so a finger can hit it.
                    {on_pin.map(|_| view! { <circle cx="0" cy="-22" r="40" fill="transparent" /> })}
                    <path d="M0 0C-4-10-15-17-15-29a15 15 0 1 1 30 0C15-17 4-10 0 0Z" />
                    {middle}
                    {label}
                </g>
            }
        })
        .collect_view();
    let credit = (!small && !no_credit).then(|| {
        view! {
            <text
                class="map-credit"
                text-anchor="end"
                transform=format!("translate({:.1},{:.1}) scale({:.3})", w, h, w / DRAWN_FOR)
                x="-8"
                y="-8"
            >
                {CREDIT}
            </text>
        }
    });
    view! {
        <svg
            class=format!("map-picture {class}")
            viewBox=format!("0 0 {w} {h}")
            preserveAspectRatio="xMidYMid meet"
            role="img"
            aria-label=format!("Map: {}", map.heading)
        >
            <image href=media_url(id) width=w.to_string() height=h.to_string() />
            {drawn}
            {credit}
        </svg>
    }
}

/// How far the picture is enlarged, and moved from the middle.
#[derive(Clone, Copy, PartialEq)]
struct Look {
    zoom: f64,
    x: f64,
    y: f64,
}

const WHOLE: Look = Look {
    zoom: 1.0,
    x: 0.0,
    y: 0.0,
};

impl Look {
    /// Zoom between 1 and 2, and never moved further than the enlargement allows.
    fn held(self, width: f64, height: f64) -> Look {
        let zoom = self.zoom.clamp(1.0, MAX_ZOOM);
        let (mx, my) = (width * (zoom - 1.0) / 2.0, height * (zoom - 1.0) / 2.0);
        Look {
            zoom,
            x: self.x.clamp(-mx, mx),
            y: self.y.clamp(-my, my),
        }
    }
}

/// The pin `by` steps from the one shown, going round; with none shown, the first or last.
fn next_pin(shown: Option<usize>, by: isize, count: usize) -> usize {
    match shown {
        Some(i) => (i as isize + by).rem_euclid(count.max(1) as isize) as usize,
        None if by > 0 => 0,
        None => count.saturating_sub(1),
    }
}

/// The map over the whole screen: its heading, the map, a pin's card, and a close button.
#[component]
pub fn MapFull(id: MediaId, map: MapView, on_close: Callback<()>) -> impl IntoView {
    // The pin whose card is open.
    let card = RwSignal::new(None::<usize>);
    let look = RwSignal::new(WHOLE);
    // Fingers (or the mouse button) held down, at their last position on the screen.
    let held = StoredValue::new(HashMap::<i32, (f64, f64)>::new());
    // Set once the picture was dragged, so letting go is not read as a tap.
    let moved = StoredValue::new(false);
    let area = NodeRef::<leptos::html::Div>::new();
    let pins = map.pins();
    let count = pins.len();

    let back = move || {
        if card.get_untracked().is_some() {
            card.set(None);
        } else {
            on_close.run(());
        }
    };
    let keys = window_event_listener(ev::keydown, move |e| {
        if crate::remote::is_back(&e) {
            e.prevent_default();
            back();
            return;
        }
        let by = match e.key().as_str() {
            "ArrowLeft" => -1,
            "ArrowRight" => 1,
            _ => return,
        };
        if count > 1 {
            e.prevent_default();
            card.update(|c| *c = Some(next_pin(*c, by, count)));
        }
    });
    on_cleanup(move || keys.remove());

    // The size of the area, and how many screen pixels one of its own pixels covers (the whole
    // screen is scaled to fit the window).
    let measure = move || {
        let el = area.get_untracked()?;
        let (w, h) = (f64::from(el.offset_width()), f64::from(el.offset_height()));
        let shown = el.get_bounding_client_rect().width();
        let per = if w > 0.0 && shown > 0.0 {
            shown / w
        } else {
            1.0
        };
        Some((w, h, per))
    };
    let change = move |f: &dyn Fn(Look, f64) -> Look| {
        if let Some((w, h, per)) = measure() {
            look.update(|l| *l = f(*l, per).held(w, h));
        }
    };

    let title = map.heading.clone();
    let pin_card = move || {
        let i = card.get()?;
        let pin = pins.get(i)?.clone();
        let name = if pin.label.trim().is_empty() {
            title.clone()
        } else {
            pin.label.clone()
        };
        let name = if count > 1 {
            format!("{}. {name}", i + 1)
        } else {
            name
        };
        Some(view! {
            <div class="map-card" role="dialog" on:click=|e| e.stop_propagation()>
                <button class="map-x" aria-label="Close" on:click=move |_| card.set(None)>
                    "×"
                </button>
                {pin.photo.map(|id| view! { <MediaView id class="map-card-photo" /> })}
                <h3>{name}</h3>
                <p class="map-card-address">{pin.address}</p>
                <p>{pin.line}</p>
            </div>
        })
    };
    let heading = map.heading.clone();
    let subheading = map.subheading.clone();
    let picture = map.clone();

    view! {
        <div class="map-full" on:click=move |_| card.set(None)>
            <div class="map-full-head">
                <div>
                    <h2>{heading}</h2>
                    <div class="detail-sub">{subheading}</div>
                </div>
                <button class="map-x map-full-close" aria-label="Close" on:click=move |_| on_close.run(())>
                    "×"
                </button>
            </div>
            <div
                class="map-area"
                node_ref=area
                on:wheel=move |e| {
                    e.prevent_default();
                    e.stop_propagation();
                    let factor = (-e.delta_y() * 0.0015).exp();
                    change(&|l, _| Look { zoom: l.zoom * factor, ..l });
                }
                on:pointerdown=move |e| {
                    held.update_value(|h| {
                        if h.is_empty() {
                            moved.set_value(false);
                        }
                        h.insert(e.pointer_id(), (f64::from(e.client_x()), f64::from(e.client_y())));
                    });
                }
                on:pointermove=move |e| {
                    let id = e.pointer_id();
                    let now = (f64::from(e.client_x()), f64::from(e.client_y()));
                    let before = held.get_value();
                    let Some(&was) = before.get(&id) else { return };
                    // A mouse moved with no button down is not dragging.
                    if e.buttons() == 0 {
                        held.update_value(|h| h.clear());
                        return;
                    }
                    let (dx, dy) = (now.0 - was.0, now.1 - was.1);
                    if dx.abs() + dy.abs() < 3.0 && !moved.get_value() {
                        return;
                    }
                    moved.set_value(true);
                    held.update_value(|h| {
                        h.insert(id, now);
                    });
                    let other = before.iter().find(|(k, _)| **k != id).map(|(_, p)| *p);
                    match other {
                        // Pinch: the distance between two fingers.
                        Some(o) => {
                            let apart = |a: (f64, f64)| (a.0 - o.0).hypot(a.1 - o.1).max(1.0);
                            let factor = apart(now) / apart(was);
                            change(&|l, _| Look { zoom: l.zoom * factor, ..l });
                        }
                        None => change(&|l, per| Look { x: l.x + dx / per, y: l.y + dy / per, ..l }),
                    }
                }
                on:pointerup=move |e| {
                    held.update_value(|h| {
                        h.remove(&e.pointer_id());
                    })
                }
                on:pointercancel=move |e| {
                    held.update_value(|h| {
                        h.remove(&e.pointer_id());
                    })
                }
                on:click=move |e| {
                    if moved.get_value() {
                        e.stop_propagation();
                    }
                }
            >
                <div
                    class="map-move"
                    style=move || {
                        let l = look.get();
                        format!("transform:translate({:.1}px,{:.1}px) scale({:.3})", l.x, l.y, l.zoom)
                    }
                >
                    <MapPicture
                        id
                        map=picture
                        class="fill"
                        no_credit=true
                        chosen=card
                        on_pin=Callback::new(move |i| {
                            if !moved.get_value() {
                                card.update(|c| *c = (*c != Some(i)).then_some(i));
                            }
                        })
                    />
                </div>
                <span class="map-corner-credit">{CREDIT}</span>
            </div>
            {pin_card}
        </div>
    }
}

pub const CSS: &str = r#"
.map-picture{display:block;overflow:hidden}
.map-pin path{fill:var(--accent);stroke:var(--bg);stroke-width:2}
.map-pin .map-dot{fill:var(--accent-text,var(--bg))}
.map-number{fill:var(--on-accent,var(--bg));font-size:17px;font-weight:700}
.map-label{fill:var(--on-bg);stroke:var(--bg);stroke-width:5px;paint-order:stroke;stroke-linejoin:round;font-size:20px;font-weight:700}
.map-credit{fill:var(--on-bg);stroke:var(--bg);stroke-width:3px;paint-order:stroke;font-size:12px}
button.hero.map-open{border:0;cursor:pointer;display:flex}
.map-open .map-picture,.hero-edit .map-picture{width:100%;height:100%;flex:1;min-height:0}
.map-full{position:absolute;inset:0;z-index:30;display:flex;flex-direction:column;gap:24px;padding:40px 56px;background:var(--bg);color:var(--on-bg)}
.map-full-head{display:flex;align-items:flex-start;justify-content:space-between;gap:32px}
.map-full-head h2{font-family:var(--font-heading);font-size:64px;line-height:1.1;margin:0}
.map-x{flex:none;width:72px;height:72px;border-radius:50%;border:3px solid var(--accent);background:var(--bg);color:var(--on-bg);font-size:40px!important;line-height:1;cursor:pointer}
.map-area{position:relative;flex:1;min-height:0;overflow:hidden;touch-action:none;border-radius:var(--radius);cursor:grab}
.map-move{width:100%;height:100%;transform-origin:center}
.map-move .map-picture{width:100%;height:100%}
.map-move .map-pin{cursor:pointer}
.map-corner-credit{position:absolute;right:8px;bottom:8px;padding:2px 10px;border-radius:6px;background:var(--bg);color:var(--on-bg);font-size:16px;pointer-events:none}
.map-card{position:absolute;left:56px;bottom:40px;width:min(480px,42%);max-height:70%;overflow:auto;padding:24px;border:2px solid var(--accent);border-radius:var(--radius);background:var(--bg);color:var(--on-bg);box-shadow:0 20px 60px rgba(0,0,0,.35)}
.map-card h3{font-family:var(--font-heading);margin:0 0 8px;padding-right:64px;font-size:32px}
.map-card p{margin:8px 0 0;font-size:22px}
.map-card .map-x{position:absolute;top:12px;right:12px;width:56px;height:56px}
.map-card-photo{display:block;width:100%;max-height:240px;object-fit:contain;margin:56px 0 16px}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_go_round_the_pins() {
        assert_eq!(next_pin(None, 1, 3), 0);
        assert_eq!(next_pin(None, -1, 3), 2);
        assert_eq!(next_pin(Some(2), 1, 3), 0);
        assert_eq!(next_pin(Some(0), -1, 3), 2);
    }
}
