//! The new editor, being built: a frame as a deck of slides. It works on a trial copy kept in
//! this browser; the saved frame is never written. So far: the layout and the slide list.

use super::overlays::PreviewFrame;
use crate::{
    api::{self, FrameDoc},
    icons::Icon,
    ui,
};
use frames_core::{Deck, InteractiveFrame};
use frames_render::{MediaKinds, SlideStill};
use leptos::{ev, prelude::*, task::spawn_local, wasm_bindgen::JsCast, web_sys};
use leptos_router::hooks::use_params_map;
use serde::{Deserialize, Serialize};

/// How many changes can be undone.
const UNDO_MAX: usize = 50;

#[derive(Serialize, Deserialize)]
struct Trial {
    name: String,
    deck: Deck,
}

fn key(slug: &str) -> String {
    format!("frames-deck:{slug}")
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[derive(Clone)]
struct Opened {
    slug: String,
    name: String,
    deck: Deck,
    kinds: MediaKinds,
}

/// The trial copy where there is one, else the saved frame converted.
async fn open(slug: String) -> Result<Opened, String> {
    let kinds = api::media_kinds().await;
    let kept = storage()
        .and_then(|s| s.get_item(&key(&slug)).ok().flatten())
        .and_then(|text| serde_json::from_str::<Trial>(&text).ok());
    let trial = match kept {
        Some(trial) => trial,
        None => fresh(&slug, &kinds).await?,
    };
    Ok(Opened {
        slug,
        name: trial.name,
        deck: trial.deck,
        kinds,
    })
}

async fn fresh(slug: &str, kinds: &MediaKinds) -> Result<Trial, String> {
    let doc: FrameDoc = api::frame_by_slug(slug).await?;
    let frame: InteractiveFrame = serde_json::from_value(doc.content.clone())
        .map_err(|e| format!("This frame cannot be opened here: {e}"))?;
    let (deck, _) = Deck::from_frame(&frame, doc.content, &|id| kinds.is_video(id))?;
    Ok(Trial {
        name: doc.name,
        deck,
    })
}

#[component]
pub fn SlidesPage() -> impl IntoView {
    let params = use_params_map();
    let loaded = RwSignal::new(None::<Result<Opened, String>>);
    // Raised to open the frame again from what is saved.
    let again = RwSignal::new(0u32);
    Effect::new(move |_| {
        again.track();
        let slug = params.with(|p| p.get("slug")).unwrap_or_default();
        loaded.set(None);
        spawn_local(async move { loaded.set(Some(open(slug).await)) });
    });
    move || match loaded.get() {
        None => view! { <p class="sd-note">"Loading…"</p> }.into_any(),
        Some(Err(e)) => view! {
            <p class="sd-note">{e} " " <a href="/frames">"Back to frames"</a></p>
        }
        .into_any(),
        Some(Ok(opened)) => view! { <SlidesEditor opened again /> }.into_any(),
    }
}

#[derive(Clone, Copy)]
struct State {
    /// The deck without its original content, which is only carried along.
    deck: RwSignal<Deck>,
    original: StoredValue<serde_json::Value>,
    at: RwSignal<usize>,
    undo: RwSignal<Vec<(Deck, usize)>>,
    redo: RwSignal<Vec<(Deck, usize)>>,
    failed: RwSignal<bool>,
    slug: StoredValue<String>,
    name: StoredValue<String>,
}

impl State {
    fn keep(self) {
        let mut deck = self.deck.get_untracked();
        deck.original = self.original.get_value();
        let trial = Trial {
            name: self.name.get_value(),
            deck,
        };
        let ok = serde_json::to_string(&trial).ok().is_some_and(|text| {
            storage().is_some_and(|s| s.set_item(&key(&self.slug.get_value()), &text).is_ok())
        });
        self.failed.set(!ok);
    }

    /// One change to the slides; the change says which slide to show after it.
    fn change(self, f: impl FnOnce(&mut Deck, usize) -> usize) {
        let before = (self.deck.get_untracked(), self.at.get_untracked());
        let mut deck = before.0.clone();
        let to = f(&mut deck, before.1);
        self.undo.update(|u| {
            u.push(before);
            if u.len() > UNDO_MAX {
                u.remove(0);
            }
        });
        self.redo.update(Vec::clear);
        self.at.set(to);
        self.deck.set(deck);
        self.keep();
    }

    fn step(self, from: RwSignal<Vec<(Deck, usize)>>, to: RwSignal<Vec<(Deck, usize)>>) {
        let Some((deck, at)) = from.try_update(Vec::pop).flatten() else {
            return;
        };
        to.update(|t| t.push((self.deck.get_untracked(), self.at.get_untracked())));
        self.at.set(at);
        self.deck.set(deck);
        self.keep();
    }

    fn undo(self) {
        self.step(self.undo, self.redo);
    }

    fn redo(self) {
        self.step(self.redo, self.undo);
    }

    fn add(self) {
        self.change(|d, at| d.add_slide(at));
    }

    fn duplicate(self) {
        self.change(|d, at| d.duplicate_slide(at));
    }

    fn delete(self) {
        if self
            .deck
            .with_untracked(|d| d.can_delete(self.at.get_untracked()))
        {
            self.change(|d, at| d.delete_slide(at));
        }
    }

    fn in_welcome(self) -> bool {
        self.deck
            .with(|d| d.slides.get(self.at.get()).is_some_and(|s| s.welcome_loop))
    }

    fn toggle_welcome(self) {
        let on = !self.in_welcome();
        self.change(|d, at| d.set_welcome(at, on));
    }
}

/// A row of a menu. Without something to run it is greyed out: it comes in a later stage.
fn row(
    open: RwSignal<Option<&'static str>>,
    words: &'static str,
    run: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="menuitem"
            disabled=run.is_none()
            on:click=move |_| {
                open.set(None);
                run.into_iter().for_each(|r| r.run(()));
            }
        >
            {words}
        </button>
    }
}

fn menu_rows(state: State, open: RwSignal<Option<&'static str>>, menu: &str) -> impl IntoView {
    let on = |f: fn(State)| Some(Callback::new(move |()| f(state)));
    let later =
        |words: &'static [&'static str]| words.iter().map(|w| row(open, w, None)).collect_view();
    let delete = state
        .deck
        .with_untracked(|d| d.can_delete(state.at.get_untracked()))
        .then(|| Callback::new(move |()| state.delete()));
    match menu {
        "Frame" => later(&[
            "Brand…",
            "Settings…",
            "Duplicate frame",
            "Save as template",
            "Delete frame",
        ])
        .into_any(),
        "Edit" => view! {
            {row(open, "Undo (Ctrl+Z)", on(State::undo))}
            {row(open, "Redo (Ctrl+Y)", on(State::redo))}
            {later(&["Cut", "Copy", "Paste", "Duplicate", "Delete", "Select all"])}
        }
        .into_any(),
        "Insert" => later(&[
            "Text",
            "Picture",
            "Video",
            "Shape",
            "Line",
            "Table",
            "Icon",
            "Logo",
            "QR",
            "Media slider",
            "Link",
        ])
        .into_any(),
        "Slide" => {
            let welcome = if state.in_welcome() {
                "Remove from welcome loop"
            } else {
                "Add to welcome loop"
            };
            view! {
                {row(open, "New slide", on(State::add))}
                {row(open, "Duplicate slide (Ctrl+D)", on(State::duplicate))}
                {row(open, "Delete slide (Del)", delete)}
                {later(&["Background", "Transition", "Layout"])}
                {row(open, welcome, on(State::toggle_welcome))}
            }
            .into_any()
        }
        _ => later(&[
            "Bring forward",
            "Bring to front",
            "Send backward",
            "Send to back",
            "Align",
            "Group",
            "Ungroup",
            "Lock / Unlock",
        ])
        .into_any(),
    }
}

#[component]
fn SlidesEditor(opened: Opened, again: RwSignal<u32>) -> impl IntoView {
    let Opened {
        slug,
        name,
        mut deck,
        kinds,
    } = opened;
    let original = std::mem::take(&mut deck.original);
    let start = deck.start();
    let state = State {
        deck: RwSignal::new(deck),
        original: StoredValue::new(original),
        at: RwSignal::new(start),
        undo: RwSignal::new(Vec::new()),
        redo: RwSignal::new(Vec::new()),
        failed: RwSignal::new(false),
        slug: StoredValue::new(slug.clone()),
        name: StoredValue::new(name.clone()),
    };
    state.keep();
    let kinds = StoredValue::new(kinds);
    let menu = RwSignal::new(None::<&'static str>);
    let narrow = RwSignal::new(false);
    let zoom = RwSignal::new(0.0f64);
    let previewing = RwSignal::new(false);
    let dragging = RwSignal::new(None::<usize>);
    let context = RwSignal::new(None::<[f64; 3]>);
    let close_menu = Callback::new(move |()| menu.set(None));

    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"));
        if e.key() == "Escape" && previewing.get_untracked() {
            previewing.set(false);
            return;
        }
        if typing || previewing.get_untracked() || menu.get_untracked().is_some() {
            return;
        }
        let ctrl = e.ctrl_key() || e.meta_key();
        match (ctrl, e.key().to_lowercase().as_str()) {
            (true, "z") if e.shift_key() => state.redo(),
            (true, "z") => state.undo(),
            (true, "y") => state.redo(),
            (true, "d") => state.duplicate(),
            (false, "delete") => state.delete(),
            (false, "arrowup") => state.at.update(|a| *a = a.saturating_sub(1)),
            (false, "arrowdown") => {
                let last = state.deck.with_untracked(|d| d.slides.len()) - 1;
                state.at.update(|a| *a = (*a + 1).min(last));
            }
            _ => return,
        }
        e.prevent_default();
    });
    on_cleanup(move || keys.remove());

    let history = move |label: &'static str,
                        icon: &'static str,
                        stack: RwSignal<Vec<(Deck, usize)>>,
                        run: fn(State)| {
        view! {
            <button
                type="button"
                class="fx-icon-btn"
                title=label
                aria-label=label
                disabled=move || stack.with(Vec::is_empty)
                on:click=move |_| run(state)
            >
                <Icon name=icon />
            </button>
        }
    };
    let dropdown = move |id: &'static str, rows: Callback<(), AnyView>| {
        view! {
            {move || {
                (menu.get() == Some(id))
                    .then(|| view! { <ui::Menu on_close=close_menu>{rows.run(())}</ui::Menu> })
            }}
        }
    };
    let bar = ["Frame", "Edit", "Insert", "Slide", "Arrange"]
        .into_iter()
        .map(|id| {
            let rows = Callback::new(move |()| menu_rows(state, menu, id).into_any());
            view! {
                <div class="fx-menu-wrap">
                    <button
                        type="button"
                        class="sd-menu"
                        aria-haspopup="menu"
                        on:click=move |_| {
                            menu.update(|m| *m = if *m == Some(id) { None } else { Some(id) })
                        }
                    >
                        {id}
                    </button>
                    {dropdown(id, rows)}
                </div>
            }
        })
        .collect_view();
    let more_rows = Callback::new(move |()| {
        let reset = Callback::new(move |()| {
            if let Some(s) = storage() {
                let _ = s.remove_item(&key(&state.slug.get_value()));
            }
            again.update(|a| *a += 1);
        });
        row(menu, "Throw away this trial copy", Some(reset)).into_any()
    });

    // The slide list, drawn again when the slides change.
    let title = StoredValue::new(name.clone());
    let list = move || {
        let deck = state.deck.get();
        let linked = deck.card_targets();
        let welcomes = deck.start();
        deck.slides
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let heading = if welcomes > 0 && i == 0 {
                    Some("Welcome loop")
                } else if welcomes > 0 && i == welcomes {
                    Some("Slides")
                } else {
                    None
                };
                let inset = linked.contains(&s.id);
                let label = format!("{} · {}", i + 1, s.name);
                let picture = (!narrow.get_untracked()).then(|| {
                    view! {
                        <div
                            class="sd-thumb"
                            style=format!("aspect-ratio:{}/{}", deck.width, deck.height)
                        >
                            <SlideStill
                                deck=deck.clone()
                                index=i
                                title=title.get_value()
                                kinds=kinds.get_value()
                            />
                        </div>
                    }
                });
                view! {
                    {heading.map(|h| view! { <p class="sd-group">{h}</p> })}
                    <button
                        type="button"
                        class="sd-slide"
                        class:on=move || state.at.get() == i
                        class:inset=inset
                        title=label.clone()
                        draggable="true"
                        on:click=move |_| state.at.set(i)
                        on:contextmenu=move |e| {
                            e.prevent_default();
                            state.at.set(i);
                            let (x, y) = (e.client_x().into(), e.client_y().into());
                            context.set(Some([x, y, y]));
                        }
                        on:dragstart=move |e| {
                            dragging.set(Some(i));
                            // Firefox starts a drag only with something in it.
                            if let Some(data) = e.data_transfer() {
                                let _ = data.set_data("text/plain", &i.to_string());
                            }
                        }
                        on:dragover=move |e| {
                            if dragging.get_untracked().is_some() {
                                e.prevent_default();
                            }
                        }
                        on:drop=move |e| {
                            e.prevent_default();
                            if let Some(from) = dragging.get_untracked().filter(|f| *f != i) {
                                state.change(|d, _| d.move_slide(from, i));
                            }
                            dragging.set(None);
                        }
                    >
                        {picture}
                        <span>{label.clone()}</span>
                    </button>
                }
            })
            .collect_view()
    };
    let canvas = move || {
        let deck = state.deck.get();
        view! {
            <SlideStill
                deck
                index=state.at.get()
                title=title.get_value()
                kinds=kinds.get_value()
                zoom=zoom.get()
            />
        }
    };
    let context_menu = move || {
        context.get().map(|at| {
            let close = Callback::new(move |()| context.set(None));
            let shut = RwSignal::new(None::<&'static str>);
            let run = move |f: fn(State)| {
                Some(Callback::new(move |()| {
                    context.set(None);
                    f(state);
                }))
            };
            view! {
                <ui::Menu on_close=close at>
                    {row(shut, "New slide", run(State::add))}
                    {row(shut, "Duplicate", run(State::duplicate))}
                    {row(shut, "Delete", run(State::delete))}
                </ui::Menu>
            }
        })
    };
    let zooms = [("Fit", 0.0), ("50%", 0.5), ("100%", 1.0)]
        .into_iter()
        .map(|(words, to)| {
            view! {
                <button type="button" class:on=move || zoom.get() == to on:click=move |_| zoom.set(to)>
                    {words}
                </button>
            }
        })
        .collect_view();
    let preview = StoredValue::new(format!("slides/trial/{slug}"));

    view! {
        <div class="sd">
            <header class="sd-header">
                <div>
                    <a class="fx-icon-btn" href="/frames" title="Back to frames" aria-label="Back to frames">
                        <Icon name="back" />
                    </a>
                    <strong>{name}</strong>
                    {history("Undo (Ctrl+Z)", "undo", state.undo, State::undo)}
                    {history("Redo (Ctrl+Y)", "redo", state.redo, State::redo)}
                </div>
                <span role="status" class:fx-error=move || state.failed.get()>
                    {move || {
                        if state.failed.get() {
                            "Could not keep the trial copy"
                        } else {
                            "Trial copy, kept in this browser only"
                        }
                    }}
                </span>
                <div class="sd-end">
                    <div class="fx-menu-wrap">
                        <button
                            type="button"
                            class="fx-icon-btn"
                            aria-label="More actions"
                            aria-haspopup="menu"
                            on:click=move |_| {
                                menu.update(|m| *m = if *m == Some("more") { None } else { Some("more") })
                            }
                        >
                            <Icon name="more" />
                        </button>
                        {dropdown("more", more_rows)}
                    </div>
                    <ui::Button on:click=move |_| previewing.set(true)>"Preview"</ui::Button>
                    <ui::Button
                        kind=ui::Kind::Primary
                        attr:disabled=true
                        attr:title="Comes when the new editor is switched on"
                    >
                        "Push to screen"
                    </ui::Button>
                </div>
            </header>
            <nav class="sd-menubar" aria-label="Menus">{bar}</nav>
            <div class="sd-tools">"Selecting and editing what is on a slide comes next."</div>
            <div class="sd-body">
                <aside class="sd-list" class:narrow=move || narrow.get() aria-label="Slides">
                    <button
                        type="button"
                        class="sd-fold"
                        title=move || if narrow.get() { "Show slides" } else { "Hide slides" }
                        on:click=move |_| {
                            narrow.update(|n| *n = !*n);
                            // Redraws the list with or without its pictures.
                            state.deck.update(|_| {});
                        }
                    >
                        {move || if narrow.get() { "»" } else { "«" }}
                    </button>
                    <div class="sd-slides">{list}</div>
                    <button type="button" class="sd-add" title="New slide" on:click=move |_| state.add()>
                        "+"
                    </button>
                </aside>
                <main class="sd-canvas">
                    <div class="sd-stage">{canvas}</div>
                    <div class="sd-zoom" role="group" aria-label="Zoom">{zooms}</div>
                </main>
            </div>
            {context_menu}
            {move || {
                previewing
                    .get()
                    .then(|| {
                        view! {
                            <div class="fx-preview-over sd-preview">
                                <div class="fx-preview-top fx-preview-close">
                                    <button
                                        type="button"
                                        class="fx-icon-btn"
                                        title="Close preview (Esc)"
                                        aria-label="Close preview"
                                        on:click=move |_| previewing.set(false)
                                    >
                                        "×"
                                    </button>
                                </div>
                                <PreviewFrame
                                    slug=preview.get_value()
                                    on_close=Callback::new(move |()| previewing.set(false))
                                />
                            </div>
                        }
                    })
            }}
        </div>
    }
}
