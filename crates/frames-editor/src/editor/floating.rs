//! The bar over whatever is selected: lock, duplicate, delete and the rest. It is drawn on the
//! window, not on the canvas, so it stays one size however the screen is zoomed.

use super::{
    model::{self, ScreenKey},
    state::{Editor, Sel},
    CanvasUi, Pointed,
};
use frames_render::NodePath;
use leptos::{prelude::*, wasm_bindgen::JsCast, web_sys};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Layer(Uuid),
    Card(Uuid),
    Media(Uuid, usize),
    Attach(Uuid, usize),
}

/// How tall the bar is, with the gap to what it belongs to.
const ROOM: f64 = 52.0;
/// Half its width, to keep it inside the canvas.
const HALF: f64 = 90.0;

/// The part of the window, inside `within`, taken up by everything matching `find` that can be
/// seen there, as `[left, top, right, bottom]`. A card is drawn in several pieces.
fn seen(find: &str, within: &web_sys::DomRect) -> Option<[f64; 4]> {
    let all = document().query_selector_all(find).ok()?;
    (0..all.length())
        .filter_map(|i| {
            let r = all
                .get(i)?
                .dyn_into::<web_sys::Element>()
                .ok()?
                .get_bounding_client_rect();
            let shows = r.right() > within.left()
                && r.left() < within.right()
                && r.bottom() > within.top()
                && r.top() < within.bottom();
            shows.then(|| [r.left(), r.top(), r.right(), r.bottom()])
        })
        .reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
}

/// Where the bar goes (its middle, its top): above the selection, below when there is no room.
fn place(target: Target) -> Option<(f64, f64)> {
    let covered = document()
        .query_selector(".fx-preview-over, .fx-modal")
        .ok()
        .flatten();
    if covered.is_some() {
        return None;
    }
    let stage = document()
        .query_selector(".fx-preview-stage")
        .ok()
        .flatten()?
        .get_bounding_client_rect();
    let at = match target {
        Target::Layer(id) => seen(&format!(".fx-preview-stage [data-layer=\"{id}\"]"), &stage),
        // A feedback card is dealt out several times: the bar goes with the one that was pressed.
        Target::Card(id) => seen(".fx-preview-stage .fb-here", &stage)
            .or_else(|| seen(&format!(".fx-preview-stage [data-item=\"{id}\"]"), &stage)),
        Target::Media(id, _) | Target::Attach(id, _) => {
            seen(".fx-preview-stage .car-stage", &stage)
                .or_else(|| seen(&format!(".fx-preview-stage [data-item=\"{id}\"]"), &stage))
        }
    };
    let Some(at) = at else {
        // An attachment that is not drawn still needs its bar.
        return matches!(target, Target::Attach(..))
            .then(|| (stage.left() + stage.width() / 2.0, stage.top() + 8.0));
    };
    let [left, above, right, below] = at;
    let top = if above - ROOM >= stage.top() {
        above - ROOM
    } else if below + ROOM <= stage.bottom() {
        below + 12.0
    } else {
        stage.top() + 8.0
    };
    let middle = ((left + right) / 2.0)
        .max(stage.left() + HALF)
        .min(stage.right() - HALF);
    Some((middle.round(), top.round()))
}

#[component]
pub(super) fn FloatBar(
    ed: Editor,
    ui: CanvasUi,
    #[prop(into)] screen: Signal<ScreenKey>,
    context: RwSignal<Option<([f64; 3], Pointed)>>,
    on_delete: Callback<NodePath>,
    on_duplicate: Callback<NodePath>,
) -> impl IntoView {
    // A case study's card and its screen are shown together.
    let cases = ed
        .frame
        .with_untracked(|f| f.showcase.kind == frames_core::ShowKind::CaseStudies);
    let target = Memo::new(move |_| {
        if let Some(id) = ed.layer.get() {
            if ed.frame.with(|f| model::find_layer(f, id).is_some()) {
                return Some(Target::Layer(id));
            }
        }
        match (ed.valid_sel(), screen.get()) {
            (Sel::Item(id), at) if at == ScreenKey::Main || cases => Some(Target::Card(id)),
            (Sel::Media(id, i), _) => Some(Target::Media(id, i)),
            (Sel::Attach(id, n), _) => Some(Target::Attach(id, n)),
            _ => None,
        }
    });
    let spot = RwSignal::new(None::<(f64, f64)>);
    // What is selected can move at any time (a track, a rolling wall, a zoom), so it is followed.
    // While text is typed in, the bar is out of its way.
    let follow = move || {
        let now = match (target.try_get_untracked(), ui.editing.try_get_untracked()) {
            (Some(Some(target)), Some(None)) => place(target),
            _ => None,
        };
        if spot.try_get_untracked().is_some_and(|was| was != now) {
            spot.set(now);
        }
    };
    if let Ok(handle) = set_interval_with_handle(follow, std::time::Duration::from_millis(50)) {
        on_cleanup(move || handle.clear());
    }
    let bar = move || {
        let target = target.get()?;
        let locked = Memo::new(move |_| match target {
            Target::Layer(id) => ed
                .frame
                .with(|f| model::find_layer(f, id).is_some_and(|l| l.locked)),
            _ => false,
        });
        let lock = match target {
            Target::Layer(id) => Some(view! {
                <button
                    type="button"
                    class:on=move || locked.get()
                    aria-pressed=move || locked.get().to_string()
                    title=move || if locked.get() { "Unlock" } else { "Lock" }
                    aria-label="Lock"
                    on:click=move |_| {
                        ed.edit("", |f| model::change_layer(f, id, |l| l.locked = !l.locked))
                    }
                >
                    {move || if locked.get() { "🔒" } else { "🔓" }}
                </button>
            }),
            _ => None,
        };
        let duplicate = move |_| match target {
            Target::Layer(id) => on_duplicate.run(NodePath::Layer(id)),
            Target::Card(id) => on_duplicate.run(NodePath::Item(id)),
            Target::Media(id, i) => {
                ed.edit_detail("", id, |d| {
                    if let Some(copy) = d.media.get(i).cloned() {
                        d.media.insert(i + 1, copy);
                    }
                });
                ed.select(Sel::Media(id, i + 1));
            }
            Target::Attach(id, n) => ed.edit_detail("", id, |d| {
                if let Some(copy) = d.attachments.get(n).cloned() {
                    d.attachments.insert(n + 1, copy);
                }
            }),
        };
        let delete = move |_| match target {
            Target::Layer(id) => {
                on_delete.run(NodePath::Layer(id));
                ed.layer.set(None);
            }
            Target::Card(id) => on_delete.run(NodePath::Item(id)),
            Target::Media(id, i) => {
                ed.select(Sel::Item(id));
                ed.edit_detail("", id, |d| {
                    if i < d.media.len() {
                        d.media.remove(i);
                    }
                });
            }
            Target::Attach(id, n) => on_delete.run(NodePath::Attachment(id, n)),
        };
        let pointed = match target {
            Target::Layer(id) => Some(Pointed::Layer(id)),
            Target::Card(id) => Some(Pointed::Item(id)),
            _ => None,
        };
        let more = pointed.map(|pointed| {
            view! {
                <button
                    type="button"
                    title="More"
                    aria-label="More"
                    aria-haspopup="menu"
                    on:click=move |e| {
                        let (x, y) = (e.client_x().into(), e.client_y().into());
                        context.set(Some(([x, y, y], pointed)));
                    }
                >
                    "⋯"
                </button>
            }
        });
        let style = move || match spot.get() {
            Some((x, y)) => format!("left:{x}px;top:{y}px"),
            None => "display:none".to_string(),
        };
        Some(view! {
            <div class="fx-float" role="toolbar" aria-label="Selection" style=style>
                {lock}
                <button type="button" title="Duplicate (Ctrl+D)" aria-label="Duplicate" on:click=duplicate>
                    "⧉"
                </button>
                <button
                    type="button"
                    title="Delete (Del)"
                    aria-label="Delete"
                    disabled=move || locked.get()
                    on:click=delete
                >
                    "🗑"
                </button>
                {more}
            </div>
        })
    };
    view! { {bar} }
}
