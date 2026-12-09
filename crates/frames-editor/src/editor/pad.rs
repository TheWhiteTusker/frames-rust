//! A picture with numbered markers you can drag (pins, touchpoints, region corners).
//! Click empty space to add a marker. Arrow keys nudge the focused marker.

use frames_core::Point;
use leptos::{html, prelude::*};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Join {
    /// Markers stand alone.
    None,
    /// A line through the markers in order (a journey).
    Line,
    /// A closed outline (a region).
    Outline,
}

fn clamp(v: f32) -> f32 {
    v.clamp(0.0, 100.0)
}

#[component]
pub fn PointPad(
    #[prop(into)] image: Signal<Option<Uuid>>,
    #[prop(into)] points: Signal<Vec<Point>>,
    join: Join,
    on_move: Callback<(usize, Point)>,
    on_add: Callback<Point>,
) -> impl IntoView {
    let area = NodeRef::<html::Div>::new();
    let dragging = RwSignal::new(None::<usize>);

    let at = move |x: i32, y: i32| -> Option<Point> {
        let rect = area.get_untracked()?.get_bounding_client_rect();
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return None;
        }
        Some(Point {
            x: clamp(((f64::from(x) - rect.left()) / rect.width() * 100.0) as f32),
            y: clamp(((f64::from(y) - rect.top()) / rect.height() * 100.0) as f32),
        })
    };

    let markers = move || {
        points
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                view! {
                    <button
                        type="button"
                        class="fx-marker"
                        style=format!("left:{}%;top:{}%", p.x, p.y)
                        aria-label=format!("Marker {}", i + 1)
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            e.prevent_default();
                            dragging.set(Some(i));
                            if let Some(a) = area.get_untracked() {
                                let _ = a.set_pointer_capture(e.pointer_id());
                            }
                        }
                        on:keydown=move |e| {
                            let (dx, dy) = match e.key().as_str() {
                                "ArrowLeft" => (-1.0, 0.0),
                                "ArrowRight" => (1.0, 0.0),
                                "ArrowUp" => (0.0, -1.0),
                                "ArrowDown" => (0.0, 1.0),
                                _ => return,
                            };
                            e.prevent_default();
                            on_move
                                .run((
                                    i,
                                    Point {
                                        x: clamp(p.x + dx),
                                        y: clamp(p.y + dy),
                                    },
                                ));
                        }
                    >
                        {i + 1}
                    </button>
                }
            })
            .collect_view()
    };

    let outline = move || {
        let pts = points.get();
        if join == Join::None || pts.len() < 2 {
            return None;
        }
        let list = pts
            .iter()
            .map(|p| format!("{},{}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        Some(if join == Join::Outline {
            view! { <polygon points=list class="fx-pad-shape fx-pad-fill" /> }.into_any()
        } else {
            view! { <polyline points=list class="fx-pad-shape" /> }.into_any()
        })
    };

    view! {
        <div
            class="fx-pad"
            node_ref=area
            on:pointerdown=move |e| {
                if let Some(p) = at(e.client_x(), e.client_y()) {
                    on_add.run(p);
                }
            }
            on:pointermove=move |e| {
                if let Some(i) = dragging.get_untracked() {
                    if let Some(p) = at(e.client_x(), e.client_y()) {
                        on_move.run((i, p));
                    }
                }
            }
            on:pointerup=move |_| dragging.set(None)
            on:pointercancel=move |_| dragging.set(None)
        >
            {move || {
                match image.get().filter(|i| !i.is_nil()) {
                    Some(id) => {
                        view! { <img class="fx-pad-img" src=frames_render::api_url(&format!("/media/{id}")) alt="" draggable="false" /> }
                            .into_any()
                    }
                    None => {
                        view! { <div class="fx-pad-empty">"Choose an image first"</div> }.into_any()
                    }
                }
            }}
            <svg class="fx-pad-svg" viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
                {outline}
            </svg> {markers}
        </div>
    }
}
