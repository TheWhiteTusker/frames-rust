//! The Frames gallery: filter bar, card grid and the actions on each card.

use crate::{
    api::{self, FrameItem},
    dialogs::{DeleteDialog, PushDialog, RenameDialog},
    icons::Icon,
    pickers::BrandOptions,
};
use frames_core::{FrameKind, InteractiveFrame, MainType};
use frames_render::{DesignStill, MediaKinds, Still};
use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{
    hooks::{use_navigate, use_query_map},
    NavigateOptions,
};
use std::time::Duration;
use uuid::Uuid;

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

#[derive(Clone)]
enum Load {
    Loading,
    Ready {
        items: Vec<FrameItem>,
        kinds: MediaKinds,
    },
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CardAction {
    Push,
    Rename,
    Duplicate,
    Delete,
}

#[derive(Clone)]
enum Dialog {
    Push(FrameItem),
    Rename(FrameItem),
    Delete(FrameItem),
}

fn shape_of(width: u32, height: u32) -> &'static str {
    match width.cmp(&height) {
        std::cmp::Ordering::Greater => "landscape",
        std::cmp::Ordering::Less => "portrait",
        std::cmp::Ordering::Equal => "square",
    }
}

fn shape_label(shape: &str) -> &'static str {
    match shape {
        "landscape" => "Landscape",
        "portrait" => "Portrait",
        _ => "Square",
    }
}

fn meta_line(item: &FrameItem) -> String {
    let mut parts = vec![match item.kind {
        FrameKind::Interactive => "Interactive".to_string(),
        FrameKind::Design => "Design".to_string(),
    }];
    if let Some(main) = item.main_type {
        parts.push(
            match main {
                MainType::Timeline => "Timeline",
                MainType::Showcase => "Showcase",
            }
            .to_string(),
        );
    }
    parts.push(shape_label(shape_of(item.width, item.height)).to_string());
    parts.push(format!("{}×{}", item.width, item.height));
    parts.join(" · ")
}

fn encode(s: &str) -> String {
    js_sys::encode_uri_component(s)
        .as_string()
        .unwrap_or_default()
}

/// The gallery's address, so filters and search survive a refresh.
fn gallery_url(kind: &str, shape: &str, brand: &str, q: &str) -> String {
    let mut parts = Vec::new();
    if kind == "design" {
        parts.push("type=design".to_string());
    }
    if !brand.is_empty() {
        parts.push(format!("brand={brand}"));
    }
    if !shape.is_empty() {
        parts.push(format!("shape={shape}"));
    }
    if !q.is_empty() {
        parts.push(format!("q={}", encode(q)));
    }
    if parts.is_empty() {
        "/frames".to_string()
    } else {
        format!("/frames?{}", parts.join("&"))
    }
}

#[component]
pub fn GalleryPage() -> impl IntoView {
    let query = use_query_map();
    let kind = Memo::new(move |_| {
        query
            .with(|q| q.get("type"))
            .filter(|k| k == "design")
            .unwrap_or_else(|| "interactive".to_string())
    });
    let brand = Memo::new(move |_| query.with(|q| q.get("brand")).unwrap_or_default());
    let shape = Memo::new(move |_| {
        query
            .with(|q| q.get("shape"))
            .filter(|s| s == "landscape" || s == "portrait")
            .unwrap_or_default()
    });
    let q = Memo::new(move |_| query.with(|q| q.get("q")).unwrap_or_default());

    let navigate = use_navigate();
    let go = Callback::new(
        move |(kind, shape, brand, q): (String, String, String, String)| {
            navigate(
                &gallery_url(&kind, &shape, &brand, &q),
                NavigateOptions {
                    replace: true,
                    ..Default::default()
                },
            );
        },
    );

    // ---- Data ----
    let state = RwSignal::new(Load::Loading);
    let reload = RwSignal::new(0u32);
    let latest = StoredValue::new(0u32);
    let kinds_cache = StoredValue::new(None::<MediaKinds>);
    let notice = RwSignal::new(None::<String>);

    Effect::new(move |_| {
        let (kind, q) = (kind.get(), q.get());
        reload.track();
        latest.update_value(|n| *n += 1);
        let mine = latest.get_value();
        spawn_local(async move {
            let result = api::list_frames(&kind, &q).await;
            let kinds = match kinds_cache.get_value() {
                Some(k) => k,
                None => {
                    let k = api::media_kinds().await;
                    kinds_cache.set_value(Some(k.clone()));
                    k
                }
            };
            // A newer request is already on its way; drop this answer.
            if latest.get_value() != mine {
                return;
            }
            state.set(match result {
                Ok(items) => Load::Ready { items, kinds },
                Err(e) => Load::Failed(e),
            });
        });
    });

    // ---- Actions ----
    let open_menu = RwSignal::new(None::<Uuid>);
    let dialog = RwSignal::new(None::<Dialog>);
    let keys = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" {
            open_menu.set(None);
        }
    });
    on_cleanup(move || keys.remove());

    let on_action = Callback::new(move |(action, item): (CardAction, FrameItem)| {
        open_menu.set(None);
        match action {
            CardAction::Push => dialog.set(Some(Dialog::Push(item))),
            CardAction::Rename => dialog.set(Some(Dialog::Rename(item))),
            CardAction::Delete => dialog.set(Some(Dialog::Delete(item))),
            CardAction::Duplicate => spawn_local(async move {
                match api::duplicate(item.id).await {
                    Ok(()) => reload.update(|n| *n += 1),
                    Err(e) => notice.set(Some(format!("Could not duplicate: {e}"))),
                }
            }),
        }
    });
    let close_dialog = Callback::new(move |()| dialog.set(None));
    let dialog_done = Callback::new(move |()| {
        dialog.set(None);
        reload.update(|n| *n += 1);
    });

    // ---- View ----
    let body = move || match state.get() {
        Load::Loading => view! {
            <div class="fx-grid" role="status" aria-label="Loading frames">
                {(0..8)
                    .map(|_| {
                        view! {
                            <div class="fx-card" aria-hidden="true">
                                <div class="fx-thumb fx-skel"></div>
                                <div class="fx-card-info">
                                    <div class="fx-skel fx-skel-line"></div>
                                    <div class="fx-skel fx-skel-line fx-short"></div>
                                </div>
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        }
        .into_any(),
        Load::Failed(message) => view! {
            <div class="fx-state" role="alert">
                <h2>"Couldn't load your frames"</h2>
                <p>{message}</p>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    on:click=move |_| {
                        state.set(Load::Loading);
                        reload.update(|n| *n += 1);
                    }
                >
                    "Try again"
                </crate::ui::Button>
            </div>
        }
        .into_any(),
        Load::Ready { items, kinds } => {
            let filtering =
                !q.get().is_empty() || !shape.get().is_empty() || !brand.get().is_empty();
            let wanted = shape.get();
            let wanted_brand = brand.get();
            let visible: Vec<FrameItem> = items
                .into_iter()
                .filter(|i| wanted.is_empty() || shape_of(i.width, i.height) == wanted)
                .filter(|i| {
                    wanted_brand.is_empty()
                        || i.brand_id.is_some_and(|b| b.to_string() == wanted_brand)
                        || (wanted_brand == "none" && i.brand_id.is_none())
                })
                .collect();
            if visible.is_empty() && !filtering {
                let k = kind.get();
                let (label, noun) = if k == "design" {
                    ("design", "a design page")
                } else {
                    ("interactive", "an interactive frame")
                };
                view! {
                    <div class="fx-state">
                        <h2>{format!("Create your first {label} frame")}</h2>
                        <p>{format!("Start {noun} from scratch, or begin from a template.")}</p>
                        <div class="fx-button-row">
                            <a class="fx-btn fx-btn-primary" href=format!("/new?type={k}")>
                                "+ New"
                            </a>
                            <a class="fx-btn" href="/frames/templates">
                                "Browse templates"
                            </a>
                        </div>
                    </div>
                }
                .into_any()
            } else if visible.is_empty() {
                view! {
                    <div class="fx-state">
                        <h2>"No frames match"</h2>
                        <p>"Try a different search, or clear the filters."</p>
                        <crate::ui::Button
                            on:click=move |_| {
                                go.run((
                                    kind.get_untracked(),
                                    String::new(),
                                    String::new(),
                                    String::new(),
                                ))
                            }
                        >
                            "Clear filters"
                        </crate::ui::Button>
                    </div>
                }
                .into_any()
            } else {
                view! {
                    <div class="fx-grid">
                        <For
                            each=move || visible.clone()
                            key=|item| item.id
                            children=move |item| {
                                view! { <FrameCard item kinds=kinds.clone() open_menu on_action /> }
                            }
                        />
                    </div>
                }
                .into_any()
            }
        }
    };

    let new_href = Signal::derive(move || crate::tabs::new_url(&kind.get(), None, None));
    view! {
        <crate::tabs::FramesTabs active="frames" new_href />
        <FilterBar kind shape brand q go />
        {move || {
            notice
                .get()
                .map(|message| {
                    view! {
                        <div class="fx-banner" role="alert">
                            <span>{message}</span>
                            <crate::ui::Button on:click=move |_| notice.set(None)>
                                "Dismiss"
                            </crate::ui::Button>
                        </div>
                    }
                })
        }}
        {body}
        {move || {
            dialog
                .get()
                .map(|d| match d {
                    Dialog::Push(frame) => {
                        view! { <PushDialog frame on_close=close_dialog /> }.into_any()
                    }
                    Dialog::Rename(frame) => {
                        view! { <RenameDialog frame on_close=close_dialog on_done=dialog_done /> }
                            .into_any()
                    }
                    Dialog::Delete(frame) => {
                        view! { <DeleteDialog frame on_close=close_dialog on_done=dialog_done /> }
                            .into_any()
                    }
                })
        }}
    }
}

#[component]
fn FilterBar(
    kind: Memo<String>,
    shape: Memo<String>,
    brand: Memo<String>,
    q: Memo<String>,
    go: Callback<(String, String, String, String)>,
) -> impl IntoView {
    let brands = RwSignal::new(Vec::<api::BrandGroup>::new());
    spawn_local(async move {
        if let Ok(list) = api::brand_groups().await {
            brands.set(list);
        }
    });
    let open = RwSignal::new(false);
    let active =
        move || usize::from(!shape.get().is_empty()) + usize::from(!brand.get().is_empty());
    let set_kind = move |k: &'static str| {
        go.run((
            k.to_string(),
            shape.get_untracked(),
            brand.get_untracked(),
            q.get_untracked(),
        ))
    };
    let set_shape = move |s: String| {
        go.run((
            kind.get_untracked(),
            s,
            brand.get_untracked(),
            q.get_untracked(),
        ))
    };
    let set_brand = move |b: String| {
        go.run((
            kind.get_untracked(),
            shape.get_untracked(),
            b,
            q.get_untracked(),
        ))
    };

    // The box shows what is typed right away; the address (and the search) follows after a pause.
    let text = RwSignal::new(q.get_untracked());
    Effect::new(move |_| {
        let from_url = q.get();
        if from_url != text.get_untracked() {
            text.set(from_url);
        }
    });
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let on_input = move |e: ev::Event| {
        let value = event_target_value(&e);
        text.set(value.clone());
        if let Some(previous) = timer.get_value() {
            previous.clear();
        }
        let handle = set_timeout_with_handle(
            move || {
                go.run((
                    kind.get_untracked(),
                    shape.get_untracked(),
                    brand.get_untracked(),
                    value.trim().to_string(),
                ))
            },
            SEARCH_DEBOUNCE,
        );
        timer.set_value(handle.ok());
    };

    let tab = move |label: &'static str, value: &'static str| {
        view! {
            <button
                aria-pressed=move || (kind.get() == value).to_string()
                on:click=move |_| set_kind(value)
            >
                {label}
            </button>
        }
    };

    view! {
        <div class="fx-toolbar fx-gallery-bar" role="toolbar" aria-label="Filter frames">
            <label class="fx-search">
                <Icon name="search" />
                <input
                    type="search"
                    placeholder="Search frames"
                    aria-label="Search frames"
                    prop:value=move || text.get()
                    on:input=on_input
                />
            </label>
            <div class="fx-seg fx-seg-main" role="group" aria-label="Type">
                {tab("Interactive", "interactive")} {tab("Design", "design")}
            </div>
            <div class="fx-bar-right fx-menu-wrap">
                <crate::ui::Button class="fx-filters-btn"
                    attr:aria-haspopup="true"
                    attr:aria-expanded=move || open.get().to_string()
                    on:click=move |_| open.update(|o| *o = !*o)
                >
                    "Filters"
                    {move || {
                        let n = active();
                        (n > 0).then(|| view! { <span class="fx-filters-count">{n}</span> })
                    }}
                </crate::ui::Button>
                {move || {
                    open.get()
                        .then(|| {
                            view! {
                                <crate::ui::Popover
                                    label="Filters"
                                    on_close=Callback::new(move |()| open.set(false))
                                >
                                    <crate::ui::Field label="Layout">
                                        <crate::ui::Select
                                            prop:value=move || shape.get()
                                            on:change=move |e| set_shape(event_target_value(&e))
                                        >
                                            <option value="">"All layouts"</option>
                                            <option value="landscape">"Landscape"</option>
                                            <option value="portrait">"Portrait"</option>
                                        </crate::ui::Select>
                                    </crate::ui::Field>
                                    <crate::ui::Field label="Brand">
                                        <crate::ui::Select
                                            prop:value=move || brand.get()
                                            on:change=move |e| set_brand(event_target_value(&e))
                                        >
                                            <option value="">"All brands"</option>
                                            <option value="none">"No brand"</option>
                                            <BrandOptions groups=brands selected=brand />
                                        </crate::ui::Select>
                                    </crate::ui::Field>
                                    <crate::ui::Button
                                        kind=crate::ui::Kind::Text
                                        small=true
                                        attr:disabled=move || active() == 0
                                        on:click=move |_| {
                                            go.run((
                                                kind.get_untracked(),
                                                String::new(),
                                                String::new(),
                                                q.get_untracked(),
                                            ))
                                        }
                                    >
                                        "Clear filters"
                                    </crate::ui::Button>
                                </crate::ui::Popover>
                            }
                        })
                }}
            </div>
        </div>
    }
}

#[component]
fn FrameCard(
    item: FrameItem,
    kinds: MediaKinds,
    open_menu: RwSignal<Option<Uuid>>,
    on_action: Callback<(CardAction, FrameItem)>,
) -> impl IntoView {
    let id = item.id;
    let href = format!("/edit/{}", item.slug);
    let title = if item.name.is_empty() {
        "Untitled".to_string()
    } else {
        item.name.clone()
    };

    let thumb = match (
        item.kind,
        serde_json::from_value::<InteractiveFrame>(item.preview.clone()),
    ) {
        (FrameKind::Interactive, Ok(frame)) => {
            view! { <Still frame title=item.name.clone() kinds /> }.into_any()
        }
        (FrameKind::Design, _) => {
            match serde_json::from_value::<frames_core::DesignFrame>(item.preview.clone()) {
                Ok(frame) => view! { <DesignStill frame kinds /> }.into_any(),
                Err(_) => view! {
                    <div class="fx-thumb-empty">
                        <Icon name="design" />
                        <span>"No preview yet"</span>
                    </div>
                }
                .into_any(),
            }
        }
        _ => view! {
            <div class="fx-thumb-empty">
                <Icon name="design" />
                <span>"No preview yet"</span>
            </div>
        }
        .into_any(),
    };

    let meta = meta_line(&item);
    let item_for_push = item.clone();
    let push_label = format!("Push {title} to a screen");
    let menu_label = format!("More actions for {title}");

    view! {
        <article class="fx-card" title=title.clone()>
            <a class="fx-card-link" href=href>
                <div class="fx-thumb">
                    <div class="fx-thumb-box">{thumb}</div>
                </div>
                <div class="fx-card-info">
                    <h3 class="fx-card-name">{title.clone()}</h3>
                    <p class="fx-card-meta">{meta}</p>
                    {item
                        .brand_name
                        .clone()
                        .map(|b| {
                            let outdated = item.theme_outdated;
                            view! {
                                <p class="fx-card-brand">
                                    <span class="fx-chip">{b}</span>
                                    {outdated.then(|| view! { <span class="fx-chip fx-chip-warn">"Brand updated"</span> })}
                                </p>
                            }
                        })}
                </div>
            </a>
            <div class="fx-card-actions">
                <button
                    class="fx-icon-btn"
                    aria-label=push_label
                    title="Push to screen"
                    on:click=move |_| on_action.run((CardAction::Push, item_for_push.clone()))
                >
                    <Icon name="push" />
                </button>
                <div class="fx-menu-wrap">
                    <button
                        class="fx-icon-btn"
                        aria-label=menu_label
                        aria-haspopup="menu"
                        aria-expanded=move || (open_menu.get() == Some(id)).to_string()
                        on:click=move |_| {
                            open_menu.update(|m| *m = if *m == Some(id) { None } else { Some(id) })
                        }
                    >
                        <Icon name="more" />
                    </button>
                    <Show when=move || open_menu.get() == Some(id)>
                        <CardMenu item=item.clone() on_action on_close=Callback::new(move |()| open_menu.set(None)) />
                    </Show>
                </div>
            </div>
        </article>
    }
}

#[component]
fn CardMenu(
    item: FrameItem,
    on_action: Callback<(CardAction, FrameItem)>,
    on_close: Callback<()>,
) -> impl IntoView {
    let navigate = use_navigate();
    let slug = item.slug.clone();
    let open = move |_| navigate(&format!("/edit/{slug}"), NavigateOptions::default());
    let act = move |action: CardAction| {
        let item = item.clone();
        move |_| on_action.run((action, item.clone()))
    };

    view! {
        <crate::ui::Menu on_close>
            <button role="menuitem" on:click=open>
                "Open"
            </button>
            <button role="menuitem" on:click=act(CardAction::Duplicate)>
                "Duplicate"
            </button>
            <button role="menuitem" on:click=act(CardAction::Rename)>
                "Rename"
            </button>
            <button role="menuitem" class="fx-danger" on:click=act(CardAction::Delete)>
                "Delete"
            </button>
        </crate::ui::Menu>
    }
}
