//! The grid of template cards and the template dialogs, shared by the home page and the creation
//! wizard. Every thumbnail is drawn live, in the template's own brand unless another is chosen to
//! preview in, and at the size chosen above it.

use crate::editor::PreviewFrame;
use crate::{
    api::{self, BrandItem, TemplateItem, ThemeItem},
    dialogs::Modal,
    icons::Icon,
    pickers::BrandOptions,
    wizard::{presets::PRESETS, preview::themed},
};
use frames_core::Interaction;
use frames_core::{DesignFrame, InteractiveFrame, MainType, MainView, Theme};
use frames_render::{DesignStill, MediaKinds, Still, STEP_NEXT, STEP_PREVIOUS};
use leptos::wasm_bindgen::JsCast;
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{hooks::use_navigate, NavigateOptions};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TplAction {
    Preview,
    Rename,
    Edit,
    Delete,
}

pub(crate) fn main_of(item: &TemplateItem) -> Option<MainType> {
    match item.main_type.as_deref() {
        Some("timeline") => Some(MainType::Timeline),
        Some("showcase") => Some(MainType::Showcase),
        _ => None,
    }
}

/// What templates are drawn in: one look for all of them, or each its own.
#[derive(Clone, Default)]
pub struct Looks {
    pub preview_in: Option<Theme>,
    /// The themes of the brands the templates belong to.
    pub themes: Vec<ThemeItem>,
}

impl Looks {
    pub(crate) fn of(&self, item: &TemplateItem) -> Theme {
        self.preview_in.clone().unwrap_or_else(|| {
            let own = self
                .themes
                .iter()
                .find(|t| Some(t.id) == item.theme_id)
                .or_else(|| {
                    self.themes
                        .iter()
                        .find(|t| Some(t.brand_id) == item.brand_id && t.is_default)
                });
            own.map(|t| t.resolved.clone()).unwrap_or_default()
        })
    }
}

/// The themes of every brand these templates belong to.
pub async fn own_themes(items: &[TemplateItem]) -> Vec<ThemeItem> {
    let mut brands: Vec<Uuid> = items.iter().filter_map(|t| t.brand_id).collect();
    brands.sort();
    brands.dedup();
    let mut themes = Vec::new();
    for brand in brands {
        if let Ok(list) = api::themes(brand).await {
            themes.extend(list);
        }
    }
    themes
}

/// A template's frame in a look. A built-in's filter colours come from the theme, so they follow it.
fn restyled(
    item: &TemplateItem,
    main: MainType,
    size: (u32, u32),
    theme: Theme,
) -> InteractiveFrame {
    let mut frame = themed(Some(&item.content), main, size.0, size.1, theme);
    if item.builtin {
        if let MainView::Showcase { filters, .. } = &mut frame.main {
            let colours = frame.theme.sequence(filters.len());
            filters
                .iter_mut()
                .zip(colours)
                .for_each(|(f, c)| f.color = c);
        }
    }
    frame
}

/// A template drawn in the given look and size.
#[component]
pub fn TemplateThumb(item: TemplateItem, theme: Theme, size: (u32, u32)) -> impl IntoView {
    let (width, height) = size;
    if item.kind == "design" {
        return match serde_json::from_value::<DesignFrame>(item.content.clone()) {
            Ok(mut frame) => {
                frame.width = width;
                frame.height = height;
                frame.theme = theme;
                view! { <DesignStill frame kinds=MediaKinds::default() /> }.into_any()
            }
            Err(_) => ().into_any(),
        };
    }
    let Some(main) = main_of(&item) else {
        return ().into_any();
    };
    let frame = restyled(&item, main, size, theme);
    view! { <Still frame title=item.name kinds=MediaKinds::default() /> }.into_any()
}

/// Cards for templates. Without `on_action` the cards are choices (the wizard); with it, a click
/// opens its preview (which has "Use template"), and templates saved by a user get a ⋯ menu. Where
/// a template can be previewed, its card has an eye at the top right.
#[component]
pub fn TemplateGrid(
    #[prop(into)] items: Signal<Vec<TemplateItem>>,
    #[prop(into)] looks: Signal<Looks>,
    #[prop(into)] size: Signal<(u32, u32)>,
    #[prop(optional, into)] selected: Signal<Option<Uuid>>,
    #[prop(optional)] on_select: Option<Callback<Uuid>>,
    /// What the eye does where the cards are choices: shows the template larger.
    #[prop(optional)]
    on_preview: Option<Callback<TemplateItem>>,
    #[prop(optional)] on_action: Option<Callback<(TplAction, TemplateItem)>>,
    #[prop(optional, into)] brands: Signal<Vec<BrandItem>>,
) -> impl IntoView {
    let open_menu = RwSignal::new(None::<Uuid>);
    view! {
        <div class="fx-tpl-grid">
            <For
                each=move || items.get()
                key=|t| t.id
                children=move |t: TemplateItem| {
                    let id = t.id;
                    let owner = t.brand_id;
                    let brand_chip = move || {
                        brands
                            .with(|l| {
                                l.iter().find(|x| Some(x.id) == owner).map(|x| x.name.clone())
                            })
                            .map(|name| view! { <span class="fx-tpl-brand">{name}</span> })
                    };
                    let tag = t.builtin.then_some("Built in");
                    let thumb_item = t.clone();
                    let seen = t.clone();
                    let eye_label = format!("Preview {}", t.name);
                    let name = t.name.clone();
                    let editable = !t.builtin;
                    let t_open = t.clone();
                    let t_menu = t.clone();
                    let body = move || {
                        view! {
                            <span class="fx-tpl-thumb">
                                {move || {
                                    view! {
                                        <TemplateThumb
                                            item=thumb_item.clone()
                                            theme=looks.with(|l| l.of(&thumb_item))
                                            size=size.get()
                                        />
                                    }
                                }}
                            </span>
                        }
                    };
                    let eye = (on_preview.is_some() || on_action.is_some())
                        .then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="fx-icon-btn fx-tpl-eye"
                                    aria-label=eye_label
                                    title="Preview"
                                    on:click=move |_| {
                                        if let Some(show) = on_preview {
                                            show.run(seen.clone());
                                        } else if let Some(act) = on_action {
                                            act.run((TplAction::Preview, seen.clone()));
                                        }
                                    }
                                >
                                    <Icon name="eye" />
                                </button>
                            }
                        });
                    view! {
                        <article class="fx-tpl" class:fx-tpl-on=move || selected.get() == Some(id)>
                            <button
                                type="button"
                                class="fx-tpl-main"
                                aria-pressed=move || {
                                    on_select.map(|_| (selected.get() == Some(id)).to_string())
                                }
                                on:click=move |_| {
                                    if let Some(s) = on_select {
                                        s.run(id);
                                    } else if let Some(act) = on_action {
                                        act.run((TplAction::Preview, t_open.clone()));
                                    }
                                }
                            >
                                {body()}
                                <span class="fx-tpl-name">{name}</span>
                                <span class="fx-tpl-tag">{brand_chip} {tag}</span>
                            </button>
                            {eye}
                            {on_action
                                .map(|act| {
                                    view! {
                                        {editable
                                            .then(|| {
                                                let menu_label = format!("More actions for {}", t_menu.name);
                                                let t_menu = t_menu.clone();
                                                let item = move |label: &'static str, a: TplAction| {
                                                    let t = t_menu.clone();
                                                    view! {
                                                        <button
                                                            type="button"
                                                            role="menuitem"
                                                            class:fx-danger=(a == TplAction::Delete)
                                                            on:click=move |_| {
                                                                open_menu.set(None);
                                                                act.run((a, t.clone()));
                                                            }
                                                        >
                                                            {label}
                                                        </button>
                                                    }
                                                };
                                                view! {
                                                    <div class="fx-tpl-more fx-menu-wrap">
                                                        <button
                                                            type="button"
                                                            class="fx-icon-btn"
                                                            aria-label=menu_label
                                                            aria-haspopup="menu"
                                                            on:click=move |_| {
                                                                open_menu
                                                                    .update(|m| {
                                                                        *m = if *m == Some(id) { None } else { Some(id) }
                                                                    })
                                                            }
                                                        >
                                                            <Icon name="more" />
                                                        </button>
                                                        {move || {
                                                            (open_menu.get() == Some(id))
                                                                .then(|| {
                                                                    let rows = (
                                                                        item("Rename", TplAction::Rename),
                                                                        item("Edit", TplAction::Edit),
                                                                        item("Delete", TplAction::Delete),
                                                                    );
                                                                    view! {
                                                                        <crate::ui::Menu on_close=Callback::new(move |()| open_menu.set(None))>
                                                                            {rows.0}
                                                                            {rows.1}
                                                                            {rows.2}
                                                                        </crate::ui::Menu>
                                                                    }
                                                                })
                                                        }}
                                                    </div>
                                                }
                                            })}
                                    }
                                })}
                        </article>
                    }
                }
            />
        </div>
    }
}

pub(crate) fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.split_once('x')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// "Use template": name, screen size and brand (the template's own to start with), then a new
/// frame is made from a copy.
#[component]
pub(crate) fn UseDialog(
    item: TemplateItem,
    groups: RwSignal<Vec<api::BrandGroup>>,
    size: (u32, u32),
    on_close: Callback<()>,
) -> impl IntoView {
    let name = RwSignal::new(item.name.clone());
    // The template's theme only applies while its own brand is chosen.
    let (brand, theme) = (item.brand_id, item.theme_id);
    let chosen_brand = RwSignal::new(brand.map(|b| b.to_string()).unwrap_or_default());
    let chosen_size = RwSignal::new(format!("{}x{}", size.0, size.1));
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let navigate = use_navigate();
    let (kind, main_type, template_id) = (item.kind.clone(), item.main_type.clone(), item.id);

    let create = move || {
        if busy.get_untracked() {
            return;
        }
        let Some((width, height)) = parse_size(&chosen_size.get_untracked()) else {
            return;
        };
        busy.set(true);
        error.set(None);
        let body = serde_json::json!({
            "name": name.get_untracked().trim(),
            "kind": kind,
            "main_type": main_type,
            "brand_id": chosen_brand.get_untracked().parse::<Uuid>().ok(),
            "no_brand": chosen_brand.get_untracked().is_empty(),
            "theme_id": theme.filter(|_| chosen_brand.get_untracked().parse::<Uuid>().ok() == brand),
            "width": width,
            "height": height,
            "template_id": template_id,
        });
        let navigate = navigate.clone();
        spawn_local(async move {
            match api::create_frame(&body).await {
                Ok(slug) => navigate(&format!("/edit/{slug}"), NavigateOptions::default()),
                Err(e) => {
                    error.set(Some(e));
                    busy.set(false);
                }
            }
        });
    };

    let on_enter = create.clone();
    let (w0, h0) = size;
    let mut sizes: Vec<(String, String)> = PRESETS
        .iter()
        .map(|p| {
            (
                format!("{}x{}", p.width, p.height),
                format!("{} × {} · {}", p.width, p.height, p.name),
            )
        })
        .collect();
    if !PRESETS.iter().any(|p| p.width == w0 && p.height == h0) {
        sizes.insert(0, (format!("{w0}x{h0}"), format!("{w0} × {h0}")));
    }

    view! {
        <Modal title="Use template" on_close>
            <div class="fx-form">
                <crate::ui::Field label="Name">
                    <crate::ui::Input
                        prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e)) {..} type="text"
                        on:keydown=move |e: leptos::ev::KeyboardEvent| {
                            if e.key() == "Enter" {
                                e.prevent_default();
                                on_enter();
                            }
                        } />
                </crate::ui::Field>
                <crate::ui::Field label="Screen size">
                    <crate::ui::Select
                        prop:value=move || chosen_size.get()
                        on:change=move |e| chosen_size.set(event_target_value(&e))
                    >
                        {sizes
                            .into_iter()
                            .map(|(v, l)| view! { <option value=v>{l}</option> })
                            .collect_view()}
                    </crate::ui::Select>
                </crate::ui::Field>
                <crate::ui::Field label="Brand">
                    <crate::ui::Select
                        prop:value=move || {
                            groups.track();
                            chosen_brand.get()
                        }
                        on:change=move |e| chosen_brand.set(event_target_value(&e))
                    >
                        <option value="">"No brand"</option>
                        <BrandOptions groups selected=chosen_brand />
                    </crate::ui::Select>
                </crate::ui::Field>
            </div>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "Cancel"
                </crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    attr:disabled=move || busy.get()
                    on:click=move |_| create()
                >
                    {move || if busy.get() { "Creating…" } else { "Create frame" }}
                </crate::ui::Button>
            </div>
        </Modal>
    }
}

/// Hands a template, as it is drawn here, to the player. False if it can't be played.
fn leave_draft(item: &TemplateItem, theme: Theme, size: (u32, u32)) -> bool {
    let Some(main) = main_of(item).filter(|_| item.kind != "design") else {
        return false;
    };
    let mut frame = restyled(item, main, size, theme);
    // Looked through by hand: no auto-play and no welcome loop.
    frame.interaction = Interaction::Touch;
    frame.idle.off = true;
    let body = serde_json::json!({ "name": item.name, "kind": "interactive", "content": frame });
    web_sys::window()
        .and_then(|w| w.session_storage().ok().flatten())
        .is_some_and(|s| s.set_item("frames-draft", &body.to_string()).is_ok())
}

/// Opens a template, running, in a window of its own: the wizard's preview. Call it from the click
/// itself, or the browser blocks the window. Nothing is saved: the new window takes a copy of the
/// draft left here.
pub(crate) fn open_preview_window(item: &TemplateItem, theme: Theme, size: (u32, u32)) {
    if !leave_draft(item, theme, size) {
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let (width, height) = size;
    // The screen's shape, as large as fits in 1280 by 800.
    let fit = (1280.0 / f64::from(width)).min(800.0 / f64::from(height));
    let features = format!(
        "popup,width={:.0},height={:.0}",
        f64::from(width) * fit,
        f64::from(height) * fit
    );
    // Without "noopener", which would leave the new window without the draft.
    let _ = window.open_with_url_and_target_and_features(
        &format!("/play/preview?size={width}x{height}"),
        "_blank",
        &features,
    );
}

/// Asks the player inside the preview to move a screen.
fn step_player(message: &str) {
    let player = document()
        .query_selector(".fx-tpl-preview iframe")
        .ok()
        .flatten()
        .and_then(|f| f.dyn_into::<web_sys::HtmlIFrameElement>().ok())
        .and_then(|f| f.content_window());
    if let Some(player) = player {
        let origin = web_sys::window().and_then(|w| w.location().origin().ok());
        let _ = player.post_message(&message.into(), &origin.unwrap_or_else(|| "/".into()));
    }
}

/// A large preview of one template, running as on a screen: tapping a section opens it, and
/// Previous and Next move through its screens.
#[component]
pub(crate) fn PreviewModal(
    items: Signal<Vec<TemplateItem>>,
    start: usize,
    looks: Signal<Looks>,
    size: Signal<(u32, u32)>,
    on_use: Callback<TemplateItem>,
    on_close: Callback<()>,
) -> impl IntoView {
    // Fixed for as long as the popup is open.
    let chosen = items.with_untracked(|l| l.get(start).cloned());
    let name = chosen.as_ref().map(|t| t.name.clone()).unwrap_or_default();
    let stage = chosen.clone().map(|t| {
        let theme = looks.with_untracked(|l| l.of(&t));
        let size = size.get_untracked();
        if leave_draft(&t, theme.clone(), size) {
            view! { <PreviewFrame slug="draft".to_string() on_close /> }.into_any()
        } else {
            view! { <TemplatePlayer item=t theme size /> }.into_any()
        }
    });
    view! {
        <Modal title="Preview" on_close>
            <div class="fx-tpl-preview">{stage}</div>
            <div class="fx-tpl-preview-bar">
                <crate::ui::Button attr:aria-label="Previous screen" on:click=move |_| step_player(STEP_PREVIOUS)>
                    "‹ Previous"
                </crate::ui::Button>
                <strong>{name}</strong>
                <crate::ui::Button attr:aria-label="Next screen" on:click=move |_| step_player(STEP_NEXT)>
                    "Next ›"
                </crate::ui::Button>
                <span class="fx-bar-spacer"></span>
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>"Close"</crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    on:click=move |_| {
                        if let Some(t) = chosen.clone() {
                            on_use.run(t);
                        }
                    }
                >
                    "Use template"
                </crate::ui::Button>
            </div>
        </Modal>
    }
}

/// The template running as it would on a screen: scrolling and dragging work.
#[component]
pub(crate) fn TemplatePlayer(item: TemplateItem, theme: Theme, size: (u32, u32)) -> impl IntoView {
    let (width, height) = size;
    if item.kind == "design" {
        return view! { <TemplateThumb item theme size /> }.into_any();
    }
    let Some(main) = main_of(&item) else {
        return ().into_any();
    };
    let frame = restyled(&item, main, (width, height), theme);
    // A no-op pick callback makes the picture live instead of inert.
    view! {
        <Still
            frame
            title=item.name
            kinds=MediaKinds::default()
            on_pick=Callback::new(|_: usize| {})
        />
    }
    .into_any()
}

#[component]
pub(crate) fn RenameTemplate(
    item: TemplateItem,
    on_close: Callback<()>,
    on_done: Callback<()>,
) -> impl IntoView {
    let name = RwSignal::new(item.name.clone());
    let error = RwSignal::new(None::<String>);
    let id = item.id;
    let save = move |_| {
        let value = name.get_untracked().trim().to_string();
        if value.is_empty() {
            return;
        }
        spawn_local(async move {
            match api::rename_template(id, &value).await {
                Ok(()) => on_done.run(()),
                Err(e) => error.set(Some(e)),
            }
        });
    };
    view! {
        <Modal title="Rename template" on_close>
            <crate::ui::Input
                attr:aria-label="Template name"
                prop:value=move || name.get()
                on:input=move |e| name.set(event_target_value(&e)) {..} type="text" />
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "Cancel"
                </crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary on:click=save>
                    "Rename"
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
