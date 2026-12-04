//! The left rail and its panels: Elements, Text, Media, Brand, Pages.

use super::{
    canvas::DRAGGED_PRESET,
    carries, ops,
    state::{DEd, Preset},
};
use crate::{
    api,
    editor::fields::{Accept, MediaLibrary, Pick},
    icons::Icon,
};
use frames_core::{ElementKind, Ink, Interaction};
use frames_render::MarkerIcon;
use leptos::{ev, prelude::*, task::spawn_local};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Elements,
    Text,
    Media,
    Brand,
    Pages,
    Layers,
}

impl Panel {
    const ALL: [Panel; 6] = [
        Panel::Elements,
        Panel::Text,
        Panel::Media,
        Panel::Brand,
        Panel::Pages,
        Panel::Layers,
    ];

    fn label(self) -> &'static str {
        match self {
            Panel::Elements => "Elements",
            Panel::Text => "Text",
            Panel::Media => "Media",
            Panel::Brand => "Brand",
            Panel::Pages => "Pages",
            Panel::Layers => "Layers",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Panel::Elements => "shapes",
            Panel::Text => "text",
            Panel::Media => "media",
            Panel::Brand => "brands",
            Panel::Pages => "pages",
            Panel::Layers => "layers",
        }
    }
}

/// Clicking an icon shows its panel; clicking it again closes it.
#[component]
pub fn Rail(open: RwSignal<Option<Panel>>) -> impl IntoView {
    let buttons = Panel::ALL
        .into_iter()
        .map(|p| {
            view! {
                <button
                    type="button"
                    class="fx-rail-btn"
                    class:on=move || open.get() == Some(p)
                    aria-pressed=move || (open.get() == Some(p)).to_string()
                    title=p.label()
                    on:click=move |_| {
                        open.update(|o| *o = if *o == Some(p) { None } else { Some(p) })
                    }
                >
                    <Icon name=p.icon() />
                    <span>{p.label()}</span>
                </button>
            }
        })
        .collect_view();
    view! { <nav class="fx-rail" aria-label="Panels">{buttons}</nav> }
}

#[component]
pub fn RailPanel(ed: DEd, panel: Panel) -> impl IntoView {
    let body = match panel {
        Panel::Elements => view! { <Elements ed /> }.into_any(),
        Panel::Text => view! { <TextPanel ed /> }.into_any(),
        Panel::Media => view! { <MediaPanel ed /> }.into_any(),
        Panel::Layers => view! { <LayersPanel ed /> }.into_any(),
        Panel::Brand => view! { <BrandPanel ed /> }.into_any(),
        Panel::Pages => view! { <PagesPanel ed /> }.into_any(),
    };
    view! {
        <aside class="fx-pane fx-pane-rail" aria-label=panel.label()>
            <h2 class="fx-props-title">{panel.label()}</h2>
            {body}
        </aside>
    }
}

/// A thing to click onto the middle of the page, or drag to a place on it.
const DRAGGED_LAYER: &str = "application/x-frames-layer";

/// Everything on the page, front first: pick, reorder, lock and hide.
#[component]
fn LayersPanel(ed: DEd) -> impl IntoView {
    let ids = Memo::new(move |_| {
        ed.page_with(|_, p| p.elements.iter().rev().map(|e| e.id).collect::<Vec<_>>())
    });
    let row = move |id: Uuid| {
        let element = Memo::new(move |_| ed.element(id));
        let locked = move || element.get().is_some_and(|e| e.locked);
        let hidden = move || element.get().is_some_and(|e| e.hidden);
        let selected = move || ed.sel.with(|s| s.contains(&id));
        let pick = move |e: ev::MouseEvent| {
            let these = ed.page_now(|_, p| ops::with_groups(p, &[id]));
            let mut sel = ed.sel.get_untracked();
            if e.shift_key() {
                ops::toggle(&mut sel, &these);
                ed.select(sel);
            } else {
                ed.select(these);
            }
        };
        view! {
            <li
                class="fx-tree-row dc-layer-row"
                class:fx-tree-selected=selected
                draggable="true"
                on:dragstart=move |e: ev::DragEvent| {
                    if let Some(data) = e.data_transfer() {
                        let _ = data.set_data(DRAGGED_LAYER, &id.to_string());
                    }
                }
                on:dragover=move |e: ev::DragEvent| {
                    if carries(&e, DRAGGED_LAYER) {
                        e.prevent_default();
                    }
                }
                on:drop=move |e: ev::DragEvent| {
                    e.prevent_default();
                    let moving = e
                        .data_transfer()
                        .and_then(|d| d.get_data(DRAGGED_LAYER).ok())
                        .and_then(|d| d.parse::<Uuid>().ok());
                    if let Some(moving) = moving {
                        ed.reorder(moving, id);
                    }
                }
            >
                <span class="fx-drag" aria-hidden="true">
                    <Icon name="drag" />
                </span>
                <button type="button" class="fx-tree-main" class:dc-off=hidden on:click=pick>
                    {move || element.get().map(|e| e.label())}
                </button>
                <span class="fx-tree-actions">
                    <button
                        type="button"
                        class="fx-mini"
                        class:on=hidden
                        aria-label=move || if hidden() { "Show" } else { "Hide" }
                        title=move || {
                            if hidden() { "Show (Ctrl+Shift+H)" } else { "Hide (Ctrl+Shift+H)" }
                        }
                        on:click=move |_| ed.edit_elements("", &[id], |e| e.hidden = !e.hidden)
                    >
                        {move || {
                            let icon = if hidden() { "eye-off" } else { "eye" };
                            view! { <Icon name=icon /> }
                        }}
                    </button>
                    <button
                        type="button"
                        class="fx-mini"
                        class:on=locked
                        aria-label=move || if locked() { "Unlock" } else { "Lock" }
                        title=move || if locked() { "Unlock (Ctrl+L)" } else { "Lock (Ctrl+L)" }
                        on:click=move |_| ed.edit_elements("", &[id], |e| e.locked = !e.locked)
                    >
                        {move || {
                            let icon = if locked() { "lock" } else { "unlock" };
                            view! { <Icon name=icon /> }
                        }}
                    </button>
                </span>
            </li>
        }
    };
    view! {
        <p class="fx-hint">
            {move || {
                if ids.with(Vec::is_empty) {
                    "Nothing on this page yet."
                } else {
                    "The top of the list is in front. Drag to change the order."
                }
            }}
        </p>
        <ul class="fx-tree-list">
            <For each=move || ids.get() key=|id| *id children=row />
        </ul>
    }
}

fn offer(ed: DEd, preset: Preset, class: &'static str, picture: AnyView) -> impl IntoView {
    view! {
        <button
            type="button"
            class=class
            draggable="true"
            title=format!("{}: click or drag onto the page", preset.words())
            on:dragstart=move |e: ev::DragEvent| {
                if let Some(data) = e.data_transfer() {
                    let _ = data.set_data(DRAGGED_PRESET, preset.words());
                }
            }
            on:click=move |_| ed.add_preset(preset, None)
        >
            {picture}
        </button>
    }
}

fn tile(ed: DEd, preset: Preset, drawing: &'static str) -> impl IntoView {
    let picture = view! {
        <span class=format!("dc-sample {drawing}")></span>
        <span class="dc-tile-name">{preset.words()}</span>
    }
    .into_any();
    offer(ed, preset, "dc-tile", picture)
}

#[component]
fn Elements(ed: DEd) -> impl IntoView {
    view! {
        <h3 class="fx-props-sub">"Shapes"</h3>
        <div class="dc-tiles">
            {tile(ed, Preset::Rectangle, "dc-s-rect")}
            {tile(ed, Preset::Circle, "dc-s-circle")}
            {tile(ed, Preset::Line, "dc-s-line")}
            {tile(ed, Preset::Arrow, "dc-s-arrow")}
        </div>
        <h3 class="fx-props-sub">"Touchpoint"</h3>
        <crate::ui::Button on:click=move |_| ed.add_touch()>"Touchpoint"</crate::ui::Button>
        <h3 class="fx-props-sub">"Table"</h3>
        <super::table::Picker ed />
        <h3 class="fx-props-sub">"Picture frames"</h3>
        <div class="dc-tiles">
            {tile(ed, Preset::Frame, "dc-s-frame")}
            {tile(ed, Preset::RoundFrame, "dc-s-frame dc-s-circle")}
        </div>
        <p class="fx-hint">"Drag a photo onto a frame to fill it."</p>
        <Icons ed />
        <TemplateAssets ed />
    }
}

/// "bulb" as "Bulb", "arrow-up" as "Arrow up".
fn readable(id: &str) -> String {
    let words = id.replace(['-', '_'], " ");
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

#[component]
fn Icons(ed: DEd) -> impl IntoView {
    let search = RwSignal::new(String::new());
    let found = move || {
        let wanted = search.get().trim().to_lowercase();
        frames_core::ICON_IDS
            .iter()
            .filter(|id| readable(id).to_lowercase().contains(&wanted))
            .map(|&id| {
                let add = move |_| {
                    ed.add_icon(id);
                };
                view! {
                    <button type="button" class="dc-icon" title=readable(id) aria-label=readable(id) on:click=add>
                        <MarkerIcon id=id />
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <h3 class="fx-props-sub">"Icons"</h3>
        <input
            type="search"
            class="dc-search"
            placeholder="Search icons"
            aria-label="Search icons"
            on:input=move |e| search.set(event_target_value(&e))
        />
        <div class="dc-icons">{found}</div>
    }
}

/// Pictures that came in with imported templates: logos, arrows and decorations.
#[component]
fn TemplateAssets(ed: DEd) -> impl IntoView {
    let files = RwSignal::new(Vec::<api::MediaFile>::new());
    spawn_local(async move {
        if let Ok(list) = api::media_files().await {
            files.set(list);
        }
    });
    let tiles = move || {
        files
            .get()
            .into_iter()
            .filter(|m| m.template_asset && !m.filename.contains(" preview."))
            .map(|m| {
                let id = m.id;
                view! {
                    <button
                        type="button"
                        class="dc-asset"
                        aria-label="Add this template picture"
                        title="Click to add to the page"
                        on:click=move |_| ed.add_media(id, false, None)
                    >
                        <img src=format!("/media/{id}") alt="" loading="lazy" />
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <Show when=move || files.with(|l| l.iter().any(|m| m.template_asset))>
            <h3 class="fx-props-sub">"From templates"</h3>
        </Show>
        <div class="dc-icons dc-assets">{tiles}</div>
    }
}

#[component]
fn TextPanel(ed: DEd) -> impl IntoView {
    let theme = ed.frame.with_untracked(|f| f.theme.clone());
    let one = |preset: Preset, font: &str, class: &'static str| {
        let face = crate::ui::typeface(font);
        let picture = view! { <span style=face>{preset.words()}</span> }.into_any();
        offer(ed, preset, class, picture)
    };
    view! {
        <div class="dc-texts">
            {one(Preset::Heading, &theme.heading_font, "dc-text-offer dc-h1")}
            {one(Preset::Subheading, &theme.heading_font, "dc-text-offer dc-h2")}
            {one(Preset::Body, &theme.body_font, "dc-text-offer")}
        </div>
        <p class="fx-hint">"Double-click text on the page to change its words."</p>
    }
}

#[component]
fn MediaPanel(ed: DEd) -> impl IntoView {
    let over = RwSignal::new(false);
    let pick = Callback::new(move |media: Uuid| {
        spawn_local(async move {
            // A file just uploaded is not in the list of kinds yet.
            if !ed.kinds.with_untracked(|k| k.0.contains_key(&media)) {
                ed.kinds.set(api::media_kinds().await);
            }
            let video = ed.kinds.with_untracked(|k| k.is_video(media));
            ed.add_media(media, video, None);
        });
    });
    view! {
        <p class="fx-hint">"Click or drag onto the page. Files from your computer can be dropped here."</p>
        <div
            class="dc-drop"
            class:dc-drop-on=move || over.get()
            on:dragover=move |e: ev::DragEvent| {
                if e.data_transfer().is_some_and(|d| d.types().includes(&"Files".into(), 0)) {
                    e.prevent_default();
                    over.set(true);
                }
            }
            on:dragleave=move |_| over.set(false)
            on:drop=move |e: ev::DragEvent| {
                e.prevent_default();
                over.set(false);
                let files = e
                    .data_transfer()
                    .and_then(|d| d.files())
                    .map(|list| (0..list.length()).filter_map(|i| list.get(i)).collect::<Vec<_>>())
                    .unwrap_or_default();
                ed.upload(files, None);
            }
        >
            {move || {
                ed.uploads.track();
                view! { <MediaLibrary kinds=ed.kinds accept=Accept::Any on_pick=pick drag_videos=true /> }
            }}
        </div>
        {move || ed.upload_error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
    }
}

/// A brand colour clicked in the panel: it goes to what is selected, or else behind the page.
fn paint(ed: DEd, ink: Ink) {
    if ed.sel.with_untracked(Vec::is_empty) {
        ed.edit_page("", |p| {
            p.background_ink = Some(ink);
            p.background = None;
        });
        return;
    }
    ed.edit_selected("", |e| match &mut e.kind {
        ElementKind::Text {
            ink: now, color, ..
        } => {
            *now = Some(ink);
            *color = None;
        }
        ElementKind::Icon { ink: now, .. } => *now = Some(ink),
        ElementKind::Shape {
            ink: now,
            fill,
            hollow,
            ..
        } => {
            *now = Some(ink);
            *hollow = false;
            fill.clear();
        }
        _ => {}
    });
}

#[component]
fn BrandPanel(ed: DEd) -> impl IntoView {
    let theme = ed.frame.with_untracked(|f| f.theme.clone());
    let logo = match theme.logo {
        Some(id) => {
            let picture = view! { <img src=format!("/media/{id}") alt="Brand logo" /> }.into_any();
            offer(ed, Preset::Logo, "dc-logo-offer", picture).into_any()
        }
        None => view! { <p class="fx-hint">"This brand has no logo."</p> }.into_any(),
    };
    let swatches = theme
        .inks()
        .into_iter()
        .enumerate()
        .map(|(n, (ink, hex))| {
            let name = format!("Brand colour {}", n + 1);
            view! {
                <button
                    type="button"
                    class="fx-ink"
                    style=format!("background:{hex}")
                    title=name.clone()
                    aria-label=name
                    on:click=move |_| paint(ed, ink)
                ></button>
            }
        })
        .collect_view();
    let font = |preset: Preset, name: String, role: &'static str| {
        let face = crate::ui::typeface(&name);
        let picture = view! {
            <span style=face>{name}</span>
            <span class="dc-tile-name">{role}</span>
        }
        .into_any();
        offer(ed, preset, "dc-text-offer", picture)
    };
    view! {
        <h3 class="fx-props-sub">"Logo"</h3>
        {logo}
        <h3 class="fx-props-sub">"Colours"</h3>
        <div class="fx-inks">{swatches}</div>
        <p class="fx-hint">"Colours what is selected, or the page when nothing is."</p>
        <h3 class="fx-props-sub">"Fonts"</h3>
        <div class="dc-texts">
            {font(Preset::Heading, theme.heading_font.clone(), "Headings")}
            {font(Preset::Body, theme.body_font.clone(), "Body text")}
        </div>
    }
}

#[component]
fn PagesPanel(ed: DEd) -> impl IntoView {
    let count = Memo::new(move |_| ed.frame.with(|f| f.pages.len()));
    let pages = move || {
        (0..count.get())
            .map(|i| {
                view! {
                    <li class="fx-tree-row" class:fx-tree-selected=move || ed.page_ix() == i>
                        <button type="button" class="fx-tree-main" on:click=move |_| ed.show_page(i)>
                            {format!("Page {}", i + 1)}
                        </button>
                        <span class="fx-tree-actions">
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Move page up"
                                title="Move page up"
                                disabled=i == 0
                                on:click=move |_| {
                                    ed.move_page(i, i - 1);
                                }
                            >
                                "↑"
                            </button>
                            <button
                                type="button"
                                class="fx-mini"
                                aria-label="Move page down"
                                title="Move page down"
                                disabled=move || { i + 1 >= count.get() }
                                on:click=move |_| {
                                    ed.move_page(i, i + 1);
                                }
                            >
                                "↓"
                            </button>
                        </span>
                    </li>
                }
            })
            .collect_view()
    };
    let mode = Signal::derive(move || {
        match ed.frame.with(|f| f.interaction) {
            Interaction::Touch => "touch",
            Interaction::AutoPlay => "auto_play",
            Interaction::Remote => "remote",
        }
        .to_string()
    });
    view! {
        <ul class="fx-tree-list">{pages}</ul>
        <div class="fx-button-row">
            <crate::ui::Button attr:title="Add page (Ctrl+M)" on:click=move |_| ed.add_page()>
                "Add page"
            </crate::ui::Button>
            <crate::ui::Button
                attr:title="Duplicate page (Ctrl+Shift+D)"
                on:click=move |_| ed.duplicate_page()
            >
                "Duplicate"
            </crate::ui::Button>
            <crate::ui::Button
                attr:title="Delete page (Ctrl+Delete)"
                attr:disabled=move || count.get() == 1
                on:click=move |_| ed.delete_page()
            >
                "Delete page"
            </crate::ui::Button>
        </div>
        <h3 class="fx-props-sub">"On the screen"</h3>
        <Pick
            label="How it is used"
            value=mode
            options=vec![
                ("touch".to_string(), "Touch (tap arrows or swipe)".to_string()),
                ("auto_play".to_string(), "Auto-play (changes page by itself)".to_string()),
                ("remote".to_string(), "Remote (arrow keys)".to_string()),
            ]
            on_set=Callback::new(move |v: String| {
                ed.edit("", |f| {
                    f.interaction = match v.as_str() {
                        "auto_play" => Interaction::AutoPlay,
                        "remote" => Interaction::Remote,
                        _ => Interaction::Touch,
                    }
                })
            })
        />
        <p class="fx-hint">"In Auto-play, set each page's seconds under the page."</p>
    }
}

/// The settings of the selected touchpoint, in the panel on the right.
#[component]
pub fn TouchPane(ed: DEd, id: Uuid) -> impl IntoView {
    let value = Signal::derive(move || {
        ed.element(id).and_then(|e| match e.kind {
            ElementKind::Touch(t) => Some(*t),
            _ => None,
        })
    });
    let places = Signal::derive(move || {
        ed.page_with(|_, p| {
            p.elements
                .iter()
                .filter(|e| !e.hidden && !matches!(e.kind, ElementKind::Touch(_)))
                .map(|e| (e.id.to_string(), e.label()))
                .collect::<Vec<_>>()
        })
    });
    let set = move |key: &'static str, change: &dyn Fn(&mut frames_core::Touch)| {
        ed.edit_page(key, |p| {
            if let Some(ElementKind::Touch(t)) = p
                .elements
                .iter_mut()
                .find(|e| e.id == id)
                .map(|e| &mut e.kind)
            {
                change(t);
            }
        })
    };
    view! {
        <h2 class="fx-props-title">"Touchpoint"</h2>
        <crate::editor::touch::TouchSettings
            value
            places
            size=ed.frame.with_untracked(|f| (f.width, f.height))
            kinds=ed.kinds
            theme=Signal::derive(move || ed.frame.with(|f| f.theme.clone()))
            on_change=Callback::new(move |(key, touch): (&'static str, frames_core::Touch)| {
                set(key, &|t| *t = touch.clone())
            })
            on_pin=Callback::new(move |to: Option<String>| {
                set("", &|t| {
                    t.pin = to.clone().map(|to| frames_core::TouchPin { to, x: 0.5, y: 0.5 })
                })
            })
        />
    }
}
