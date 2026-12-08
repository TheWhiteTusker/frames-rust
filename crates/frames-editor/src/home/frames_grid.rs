//! The grid of frame cards and the actions on each card: "Your frames" with search and filters,
//! or the Dashboard's "Recent frames".

use super::{use_set_query, SetQuery};
use crate::{
    api::{self, FrameItem},
    dialogs::{DeleteDialog, PushDialog, RenameDialog},
    icons::Icon,
    pickers::BrandOptions,
};
use frames_core::{FrameKind, InteractiveFrame, MainType};
use frames_render::{DesignStill, MediaKinds, SmallPictures, Still};
use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{
    hooks::{use_navigate, use_query_map},
    NavigateOptions,
};
use std::time::Duration;
use uuid::Uuid;

/// How many frames the Dashboard shows.
const RECENT: usize = 8;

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
        FrameKind::Design => "DIY".to_string(),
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

/// How long ago something was, in the words a card uses.
fn edited(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor().max(0.0) as u64;
    let (n, unit) = match minutes {
        0 => return "Edited just now".to_string(),
        1..60 => (minutes, "minute"),
        60..1440 => (minutes / 60, "hour"),
        1440..43_200 => (minutes / 1440, "day"),
        43_200..525_600 => (minutes / 43_200, "month"),
        _ => (minutes / 525_600, "year"),
    };
    let s = if n == 1 { "" } else { "s" };
    format!("Edited {n} {unit}{s} ago")
}

/// "Edited …" for a time the server sent; nothing if it can't be read.
fn edited_line(updated_at: &str) -> Option<String> {
    let at = js_sys::Date::parse(updated_at);
    at.is_finite()
        .then(|| edited((js_sys::Date::now() - at) / 1000.0))
}

#[component]
pub fn FramesGrid(
    groups: RwSignal<Vec<api::BrandGroup>>,
    /// Only the most recently edited, without search or filters.
    #[prop(optional)]
    recent: bool,
) -> impl IntoView {
    let query = use_query_map();
    // Empty means both kinds.
    let kind = Memo::new(move |_| {
        query
            .with(|q| q.get("type"))
            .filter(|k| crate::pickers::SHOW_DIY && (k == "design" || k == "interactive"))
            .unwrap_or_default()
    });
    let brand = Memo::new(move |_| query.with(|q| q.get("brand")).unwrap_or_default());
    let shape = Memo::new(move |_| {
        query
            .with(|q| q.get("shape"))
            .filter(|s| s == "landscape" || s == "portrait")
            .unwrap_or_default()
    });
    let q = Memo::new(move |_| query.with(|q| q.get("q")).unwrap_or_default());
    let set = use_set_query();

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
            let filtering = !q.get().is_empty()
                || !kind.get().is_empty()
                || !shape.get().is_empty()
                || !brand.get().is_empty();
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
                // The server sends the most recently edited first.
                .take(if recent { RECENT } else { usize::MAX })
                .collect();
            if visible.is_empty() && recent {
                view! {
                    <div class="fx-state">
                        <h2>"No frames yet"</h2>
                        <div class="fx-button-row">
                            <a class="fx-btn fx-btn-primary" href="/new">
                                "+ Create"
                            </a>
                        </div>
                    </div>
                }
                .into_any()
            } else if visible.is_empty() && !filtering {
                view! {
                    <div class="fx-state">
                        <h2>"Create your first frame"</h2>
                        <p>"Use Create in the menu, or start from a template."</p>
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
                                set.run(vec![
                                    ("type", String::new()),
                                    ("shape", String::new()),
                                    ("brand", String::new()),
                                    ("q", String::new()),
                                ])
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

    view! {
        <section class="fx-home-section" class:fx-home-recent=recent aria-label=if recent { "Recent frames" } else { "Your frames" }>
        {if recent {
            view! { <div class="fx-home-head"><h2 class="fx-home-title">"Recent frames"</h2></div> }
                .into_any()
        } else {
            view! { <div class="fx-home-head"><FilterBar kind shape brand q set groups /></div> }
                .into_any()
        }}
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
        <SmallPictures>{body}</SmallPictures>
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
        </section>
    }
}

#[component]
fn FilterBar(
    kind: Memo<String>,
    shape: Memo<String>,
    brand: Memo<String>,
    q: Memo<String>,
    set: SetQuery,
    groups: RwSignal<Vec<api::BrandGroup>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let active = move || {
        usize::from(!kind.get().is_empty())
            + usize::from(!shape.get().is_empty())
            + usize::from(!brand.get().is_empty())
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
            move || set.run(vec![("q", value.trim().to_string())]),
            SEARCH_DEBOUNCE,
        );
        timer.set_value(handle.ok());
    };

    view! {
        <div class="fx-home-controls" role="toolbar" aria-label="Filter frames">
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
                                    {crate::pickers::SHOW_DIY.then(|| view! {
                                        <crate::ui::Field label="Type">
                                            <crate::ui::Select
                                                prop:value=move || kind.get()
                                                on:change=move |e| set.run(vec![("type", event_target_value(&e))])
                                            >
                                                <option value="">"All types"</option>
                                                <option value="interactive">"Interactive"</option>
                                                <option value="design">"DIY"</option>
                                            </crate::ui::Select>
                                        </crate::ui::Field>
                                    })}
                                    <crate::ui::Field label="Layout">
                                        <crate::ui::Select
                                            prop:value=move || shape.get()
                                            on:change=move |e| set.run(vec![("shape", event_target_value(&e))])
                                        >
                                            <option value="">"All layouts"</option>
                                            <option value="landscape">"Landscape"</option>
                                            <option value="portrait">"Portrait"</option>
                                        </crate::ui::Select>
                                    </crate::ui::Field>
                                    <crate::ui::Field label="Brand">
                                        <crate::ui::Select
                                            prop:value=move || brand.get()
                                            on:change=move |e| set.run(vec![("brand", event_target_value(&e))])
                                        >
                                            <option value="">"All brands"</option>
                                            <option value="none">"No brand"</option>
                                            <BrandOptions groups selected=brand />
                                        </crate::ui::Select>
                                    </crate::ui::Field>
                                    <crate::ui::Button
                                        kind=crate::ui::Kind::Text
                                        small=true
                                        attr:disabled=move || active() == 0
                                        on:click=move |_| {
                                            set.run(vec![
                                                ("type", String::new()),
                                                ("shape", String::new()),
                                                ("brand", String::new()),
                                            ])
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
    let when = edited_line(&item.updated_at);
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
                    {when.map(|when| view! { <p class="fx-card-meta">{when}</p> })}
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_times_read_as_words() {
        assert_eq!(edited(-5.0), "Edited just now");
        assert_eq!(edited(60.0), "Edited 1 minute ago");
        assert_eq!(edited(2.0 * 3600.0), "Edited 2 hours ago");
        assert_eq!(edited(3.0 * 86_400.0), "Edited 3 days ago");
        assert_eq!(edited(65.0 * 86_400.0), "Edited 2 months ago");
        assert_eq!(edited(800.0 * 86_400.0), "Edited 2 years ago");
    }
}
