//! The frame itself: saving it, its menu (brand, settings, duplicate, template, delete, push), and
//! a table's words.

use super::{
    slider::heading,
    tools::{choice, toggle},
    SlideKind, State,
};
use crate::{
    api,
    dialogs::PushDialog,
    editor::{overlays::TemplateDialog, state},
    ui,
};
use frames_core::{ItemColors, MainType, MediaId, Table};
use leptos::{prelude::*, task::spawn_local};
use serde_json::Value;
use uuid::Uuid;

/// What the server knows the frame by.
#[derive(Clone, Copy)]
pub(super) struct Meta {
    pub id: Uuid,
    pub main_type: MainType,
}

/// The right panel opened by "Frame" in the menu bar.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Frame,
}

/// What a logo dragged out of the panel carries.
pub(super) const LOGO_DRAG: &str = "application/x-frames-logo";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Template,
    Push,
    /// Choosing an icon: for a new one, or for the element named.
    Icon(Option<Uuid>),
    /// What a timeline card's marker shows.
    Marker(Uuid),
}

fn url(state: State) -> String {
    state::doc_url(false, state.meta.get_value().id)
}

/// The saved frame: its old content as it was, with the slides beside it.
fn content(state: State, slides: bool) -> Option<Value> {
    let mut deck = state.deck.get_untracked();
    deck.original = Value::Null;
    let mut content = state.original.get_value();
    let map = content.as_object_mut()?;
    map.insert("theme".into(), serde_json::to_value(&deck.theme).ok()?);
    map.insert("width".into(), deck.width.into());
    map.insert("height".into(), deck.height.into());
    if slides {
        map.insert("deck".into(), serde_json::to_value(&deck).ok()?);
    } else {
        map.remove("deck");
    }
    Some(content)
}

/// Queues the frame to be saved.
pub(super) fn save(state: State) {
    if let Some(content) = content(state, true) {
        state::queue_content(&url(state), &content);
    }
}

fn confirm(words: &str) -> bool {
    window().confirm_with_message(words).unwrap_or(false)
}

fn go(to: &str) {
    let _ = window().location().set_href(to);
}

/// Throws the slides away: the frame is converted from its original content again.
pub(super) fn start_again(state: State, again: RwSignal<u32>) {
    if !confirm("Throw away the changes made to these slides and start again from the original?") {
        return;
    }
    if let Some(content) = content(state, false) {
        super::forget(&state.slug.get_value());
        state::queue_content(&url(state), &content);
        state::send_content(&url(state));
        set_timeout(
            move || again.update(|a| *a += 1),
            std::time::Duration::from_millis(600),
        );
    }
}

pub(super) fn duplicate(state: State) {
    let id = state.meta.get_value().id;
    state::send_content(&url(state));
    spawn_local(async move {
        match api::duplicate(id).await {
            Ok(()) => go("/frames#fx-home-frames"),
            Err(e) => state.error.set(Some(e)),
        }
    });
}

pub(super) fn delete(state: State) {
    if !confirm("Delete this frame?") {
        return;
    }
    let id = state.meta.get_value().id;
    spawn_local(async move {
        match api::delete(id).await {
            Ok(()) => go("/frames#fx-home-frames"),
            Err(e) => state.error.set(Some(e)),
        }
    });
}

/// The template, push and icon dialogs.
pub(super) fn dialogs(state: State) -> impl IntoView {
    move || {
        let close = Callback::new(move |()| state.showing.set(None));
        let meta = state.meta.get_value();
        state.showing.get().map(|which| match which {
            Dialog::Template => view! {
                <TemplateDialog
                    frame=meta.id
                    brand=state.brand.get_untracked()
                    default_name=state.name.get_value()
                    on_close=close
                />
            }
            .into_any(),
            Dialog::Icon(target) => super::tools::icon_picker(state, target, close).into_any(),
            Dialog::Marker(card) => super::cards::marker_picker(state, card, close).into_any(),
            Dialog::Push => {
                let item = api::FrameItem {
                    brand_id: None,
                    brand_name: None,
                    theme_outdated: false,
                    id: meta.id,
                    name: state.name.get_value(),
                    slug: state.slug.get_value(),
                    kind: frames_core::FrameKind::Interactive,
                    main_type: Some(meta.main_type),
                    width: 0,
                    height: 0,
                    preview: Value::Null,
                    updated_at: String::new(),
                };
                view! { <PushDialog frame=item on_close=close /> }.into_any()
            }
        })
    }
}

/// Gives the whole frame a page or highlight colour. Words pick what reads on it.
fn set_colour(state: State, page: bool, hex: String) {
    state.change(|d, at| {
        let ink = frames_core::contrast_text(&hex).to_string();
        if page {
            // The text colour tints cards and markers, so it has to stand apart from the page.
            (d.theme.background, d.theme.text) = (hex, ink);
        } else {
            (d.theme.accent, d.theme.accent_text) = (hex, ink);
        }
        at
    });
}

/// The brand: which one, its logos, colours and fonts, and how sections are coloured.
fn brand_part(state: State, brand_row: impl IntoView) -> impl IntoView {
    let logos = RwSignal::new(Vec::<(String, MediaId)>::new());
    // The brand's colours, and the page and highlight colours its own look uses.
    let palette = RwSignal::new(Vec::<String>::new());
    let own = RwSignal::new(None::<(String, String)>);
    Effect::new(move |_| {
        let mine = state.brand.get();
        spawn_local(async move {
            if let Some(id) = mine {
                if let Ok(themes) = api::themes(id).await {
                    let look = themes.into_iter().find(|t| t.is_default);
                    let _ = own.try_set(look.map(|t| (t.resolved.background, t.resolved.accent)));
                }
            }
            if let Ok(all) = api::brands().await {
                if let Some(brand) = all.into_iter().find(|b| Some(b.id) == mine) {
                    let _ = palette.try_set(brand.palette.into_iter().map(|c| c.hex).collect());
                    let _ =
                        logos.try_set(brand.logos.into_iter().map(|l| (l.name, l.media)).collect());
                }
            }
        });
    });
    let shown = move || {
        logos
            .get()
            .into_iter()
            .map(|(name, media)| {
                let place = format!("Drag {name} onto the slide, or click to place it");
                view! {
                    <button
                        type="button"
                        class="sd-logo"
                        // The slide's own background, so a light logo shows too.
                        style:background-color=move || state.deck.with(|d| d.theme.background.clone())
                        title=place
                        draggable="true"
                        on:dragstart=move |e| {
                            if let Some(data) = e.data_transfer() {
                                let _ = data.set_data(LOGO_DRAG, &media.to_string());
                            }
                        }
                        on:click=move |_| {
                            state.keep_side.set_value(true);
                            state.insert(SlideKind::Image { media: Some(media) }, 14.0, 9.0);
                        }
                    >
                        <img src=frames_render::api_url(&format!("/media/{media}")) alt=name draggable="false" />
                    </button>
                }
            })
            .collect_view()
    };
    // A row of the brand's colours; `page` says which of the two it sets.
    let colours = move |page: bool| {
        let now = state.deck.with(|d| {
            let t = &d.theme;
            if page { &t.background } else { &t.accent }.clone()
        });
        let first = own
            .get()
            .map(|(back, accent)| if page { back } else { accent });
        let mut all: Vec<String> = Vec::new();
        for hex in first.into_iter().chain(palette.get()) {
            if !all.iter().any(|h| h.eq_ignore_ascii_case(&hex)) {
                all.push(hex);
            }
        }
        all.into_iter()
            .map(|hex| {
                let to = hex.clone();
                view! {
                    <button
                        type="button"
                        class="sd-swatch"
                        class:on=hex.eq_ignore_ascii_case(&now)
                        style=format!("background:{hex}")
                        title=hex.clone()
                        aria-label=hex.clone()
                        on:click=move |_| set_colour(state, page, to.clone())
                    ></button>
                }
            })
            .collect_view()
    };
    let fonts = move || {
        state.deck.with(|d| {
            format!(
                "Headings: {} · Text: {}",
                d.theme.heading_font, d.theme.body_font
            )
        })
    };
    let now = state.deck.with_untracked(|d| d.item_colors);
    view! {
        <h3 class="fx-props-sub">"Brand"</h3>
        {brand_row}
        <h3 class="fx-props-sub">"Logos"</h3>
        <div class="sd-logos">{shown}</div>
        <h3 class="fx-props-sub">"Page colour"</h3>
        <div class="sd-colours">{move || colours(true)}</div>
        <h3 class="fx-props-sub">"Highlight colour"</h3>
        <div class="sd-colours">{move || colours(false)}</div>
        <h3 class="fx-props-sub">"Fonts"</h3>
        <p class="fx-hint">{fonts}</p>
        <h3 class="fx-props-sub">"Section colours"</h3>
        {choice(
            "",
            vec![
                (ItemColors::Single, "Single colour"),
                (ItemColors::Palette, "Brand palette"),
                (ItemColors::Tints, "Accent tints"),
                (ItemColors::Accent, "Accent"),
            ],
            now,
            move |v| {
                state
                    .change(|d, at| {
                        d.item_colors = v;
                        at
                    })
            },
        )}
    }
}

const SIZES: [(u32, u32); 4] = [(1920, 1080), (1080, 1920), (3840, 2160), (2160, 3840)];

/// Everything about the frame: its brand first, then its settings and what can be done with it.
fn frame_panel(state: State) -> impl IntoView {
    let close = move || state.side.set(None);
    let brands = RwSignal::new(Vec::<(Uuid, String)>::new());
    spawn_local(async move {
        if let Ok(all) = api::brands().await {
            let mine = state.brand.try_get_untracked().flatten();
            let company = all
                .iter()
                .find(|b| Some(b.id) == mine)
                .and_then(|b| b.company_id);
            let _ = brands.try_set(
                all.into_iter()
                    .filter(|b| company.is_none() || b.company_id == company)
                    .map(|b| (b.id, b.name))
                    .collect(),
            );
        }
    });
    let change_brand = move |to: Uuid| {
        let id = state.meta.get_value().id;
        spawn_local(async move {
            let found = api::themes(to).await.and_then(|all| {
                all.into_iter()
                    .find(|t| t.is_default)
                    .ok_or_else(|| "That brand has no look yet.".to_string())
            });
            let result = match found {
                Ok(theme) => api::set_frame_theme(id, theme.id)
                    .await
                    .map(|()| theme.resolved),
                Err(e) => Err(e),
            };
            match result {
                Ok(look) => {
                    state.brand.set(Some(to));
                    state.change(|d, at| {
                        d.theme = look;
                        at
                    });
                }
                Err(e) => state.error.set(Some(e)),
            }
        });
    };
    let brand_row = move || {
        let all = brands.get();
        let now = state.brand.get();
        let at = all.iter().position(|b| Some(b.0) == now);
        let rows = all
            .iter()
            .enumerate()
            .map(|(i, (_, name))| {
                view! { <option value=i.to_string() selected=Some(i) == at>{name.clone()}</option> }
            })
            .collect_view();
        view! {
            <label class="sd-tool">
                "Brand"
                <select
                    class="fx-input fx-select"
                    on:change=move |e| {
                        if let Some(to) = event_target_value(&e)
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| all.get(i))
                        {
                            change_brand(to.0);
                        }
                    }
                >
                    {rows}
                </select>
            </label>
        }
    };
    let (size, idle, welcome) = state
        .deck
        .with_untracked(|d| ((d.width, d.height), d.idle_secs, !d.welcome_off));
    let mut sizes: Vec<((u32, u32), String)> = SIZES
        .into_iter()
        .map(|(w, h)| {
            let way = if w > h { "Landscape" } else { "Portrait" };
            ((w, h), format!("{w} × {h} · {way}"))
        })
        .collect();
    if !sizes.iter().any(|s| s.0 == size) {
        sizes.push((size, format!("{} × {}", size.0, size.1)));
    }
    let rows = sizes
        .iter()
        .enumerate()
        .map(|(i, (value, words))| {
            view! { <option value=i.to_string() selected=*value == size>{words.clone()}</option> }
        })
        .collect_view();
    let waits = vec![
        (30, "30 seconds"),
        (60, "1 minute"),
        (120, "2 minutes"),
        (300, "5 minutes"),
    ];
    view! {
        <aside class="sd-panel sd-frame" aria-label="Frame">
            {heading("Frame", close)}
            {brand_part(state, brand_row)}
            <h3 class="fx-props-sub">"Settings"</h3>
            <label class="sd-tool">
                "Screen size"
                <select
                    class="fx-input fx-select"
                    on:change=move |e| {
                        let Some(((w, h), _)) = event_target_value(&e)
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| sizes.get(i))
                        else {
                            return;
                        };
                        let (w, h) = (*w, *h);
                        if confirm(
                            "Change the screen size? Things you placed yourself may need moving.",
                        ) {
                            state
                                .change(|d, at| {
                                    (d.width, d.height) = (w, h);
                                    at
                                });
                        } else {
                            state.side.set(None);
                        }
                    }
                >
                    {rows}
                </select>
            </label>
            {choice("Start over after", waits, idle, move |v| {
                state
                    .change(|d, at| {
                        d.idle_secs = v;
                        at
                    })
            })}
            {frames_core::SHOW_WELCOME_LOOP.then(|| toggle("Welcome loop", welcome, move || {
                state
                    .change(|d, at| {
                        d.welcome_off = welcome;
                        at
                    });
                state.side.set(None);
            }))}
            <h3 class="fx-props-sub">"This frame"</h3>
            <div class="sd-frame-actions">
                <ui::Button small=true on:click=move |_| duplicate(state)>"Duplicate frame"</ui::Button>
                <ui::Button small=true on:click=move |_| state.showing.set(Some(Dialog::Template))>
                    "Save as template"
                </ui::Button>
                <ui::Button small=true on:click=move |_| delete(state)>"Delete frame"</ui::Button>
            </div>
        </aside>
    }
}

pub(super) fn side_panel(state: State, side: Side) -> AnyView {
    match side {
        Side::Frame => frame_panel(state).into_any(),
    }
}

/// A table's cells as boxes to type in, over the table. The words are kept when typing ends.
pub(super) fn table_typing(state: State, table: &Table) -> impl IntoView {
    let words: Vec<String> = serde_json::from_str(&state.draft.get_untracked()).unwrap_or_default();
    let tracks = |all: &[f32]| {
        all.iter()
            .map(|t| format!("minmax(0,{t}fr)"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let grid = format!(
        "grid-template-columns:{};grid-template-rows:{}",
        tracks(&table.cols),
        tracks(&table.rows)
    );
    let across = table.cols.len();
    let cells = table
        .shown()
        .into_iter()
        .filter_map(|(r, c)| table.cell(r, c).map(|cell| (r, c, cell)))
        .map(|(r, c, cell)| {
            let n = r * across + c;
            let place = format!(
                "grid-row:{} / span {};grid-column:{} / span {}",
                r + 1,
                cell.down,
                c + 1,
                cell.across
            );
            view! {
                <textarea
                    style=place
                    aria-label=format!("Row {}, column {}", r + 1, c + 1)
                    prop:value=words.get(n).cloned().unwrap_or_default()
                    on:input=move |e| {
                        let typed = event_target_value(&e);
                        state
                            .draft
                            .update(|d| {
                                let mut words: Vec<String> = serde_json::from_str(d)
                                    .unwrap_or_default();
                                if let Some(word) = words.get_mut(n) {
                                    *word = typed;
                                }
                                *d = serde_json::to_string(&words).unwrap_or_default();
                            });
                    }
                    on:keydown=move |e| {
                        if e.key() == "Escape" {
                            e.prevent_default();
                            e.stop_propagation();
                            state.finish_typing();
                        }
                    }
                ></textarea>
            }
        })
        .collect_view();
    view! {
        <div class="sd-table-typing" style=grid on:pointerdown=|e| e.stop_propagation()>
            {cells}
        </div>
    }
}

/// The frame's name in the header, to be typed over. An emptied box keeps the old name.
pub(super) fn name_box(state: State) -> impl IntoView {
    let node = NodeRef::<leptos::html::Input>::new();
    view! {
        <input
            node_ref=node
            type="text"
            class="sd-name"
            aria-label="Frame name"
            title="Rename"
            maxlength="120"
            prop:value=state.name.get_value()
            on:input=move |e| {
                let typed = event_target_value(&e);
                state::queue_name(&url(state), &typed);
                if !typed.trim().is_empty() {
                    state.name.set_value(typed.trim().to_string());
                    state.keep_here();
                }
            }
            on:change=move |_| state::send_name(&url(state))
            on:blur=move |_| {
                if let Some(input) = node.get() {
                    input.set_value(&state.name.get_value());
                }
            }
            on:keydown=move |e| {
                if matches!(e.key().as_str(), "Enter" | "Escape") {
                    if let Some(input) = node.get() {
                        let _ = input.blur();
                    }
                }
            }
        />
    }
}

/// "Save", as the header says it.
pub(super) fn status(state: State) -> impl IntoView {
    view! {
        <span role="status" class:fx-error=move || state.error.with(Option::is_some)>
            {move || {
                state
                    .error
                    .get()
                    .unwrap_or_else(|| crate::editor::save_label(state.save.get()).to_string())
            }}
        </span>
    }
}

pub(super) fn open_button(state: State) -> impl IntoView {
    view! {
        <ui::Button kind=ui::Kind::Primary on:click=move |_| {
            state::send_content(&url(state));
            state.showing.set(Some(Dialog::Push));
        }>"Push to screen"</ui::Button>
    }
}
