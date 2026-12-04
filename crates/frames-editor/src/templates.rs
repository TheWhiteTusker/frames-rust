//! The Templates tab (/frames/templates) and the grid of template cards the creation wizard
//! shares. Every thumbnail is drawn live, in the template's own brand unless another is chosen to
//! preview in, and at the size chosen above it.

use crate::{
    api::{self, BrandItem, TemplateItem, ThemeItem},
    dialogs::Modal,
    icons::Icon,
    pickers::BrandOptions,
    tabs::{new_url, FramesTabs},
    wizard::{presets::PRESETS, preview::themed},
};
use frames_core::{DesignFrame, InteractiveFrame, MainType, MainView, ShowKind, Theme};
use frames_render::{DesignStill, MediaKinds, Still};
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{
    hooks::{use_navigate, use_query_map},
    NavigateOptions,
};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TplAction {
    Use,
    Preview,
    Rename,
    Edit,
    Delete,
}

fn main_of(item: &TemplateItem) -> Option<MainType> {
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

/// Cards for templates. Without `on_action` the cards are choices (the wizard); with it, hovering
/// shows "Use template" and "Preview", and templates saved by a user get a ⋯ menu.
#[component]
pub fn TemplateGrid(
    #[prop(into)] items: Signal<Vec<TemplateItem>>,
    #[prop(into)] looks: Signal<Looks>,
    #[prop(into)] size: Signal<(u32, u32)>,
    #[prop(optional, into)] selected: Signal<Option<Uuid>>,
    #[prop(optional)] on_select: Option<Callback<Uuid>>,
    /// A click on the picture shows the template larger instead of choosing it.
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
                    let large = t.clone();
                    let name = t.name.clone();
                    let editable = !t.builtin;
                    let t_use = t.clone();
                    let t_prev = t.clone();
                    let t_menu = t.clone();
                    let body = move || {
                        let large = large.clone();
                        view! {
                            <span
                                class="fx-tpl-thumb"
                                title=on_preview.map(|_| "Look at it larger")
                                on:click=move |e| {
                                    if let Some(show) = on_preview {
                                        e.stop_propagation();
                                        show.run(large.clone());
                                    }
                                }
                            >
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
                                    }
                                }
                            >
                                {body()}
                                <span class="fx-tpl-name">{name}</span>
                                <span class="fx-tpl-tag">{brand_chip} {tag}</span>
                            </button>
                            {on_action
                                .map(|act| {
                                    view! {
                                        <div class="fx-tpl-hover">
                                            <crate::ui::Button small=true kind=crate::ui::Kind::Primary
                                                on:click={
                                                    let t = t_use.clone();
                                                    move |_| act.run((TplAction::Use, t.clone()))
                                                }
                                            >
                                                "Use template"
                                            </crate::ui::Button>
                                            <crate::ui::Button small=true
                                                on:click={
                                                    let t = t_prev.clone();
                                                    move |_| act.run((TplAction::Preview, t.clone()))
                                                }
                                            >
                                                "Preview"
                                            </crate::ui::Button>
                                        </div>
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

enum Dialog {
    Use(TemplateItem),
    Preview(usize),
    Rename(TemplateItem),
    Delete(TemplateItem),
}

fn parse_size(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.split_once('x')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

#[component]
pub fn TemplatesTab() -> impl IntoView {
    let query = use_query_map();
    let navigate = use_navigate();
    let kind = Memo::new(move |_| {
        query
            .with(|q| q.get("type"))
            .filter(|k| k == "design")
            .unwrap_or_else(|| "interactive".to_string())
    });
    let brand_param = Memo::new(move |_| query.with(|q| q.get("brand")).unwrap_or_default());
    let theme_param = Memo::new(move |_| query.with(|q| q.get("theme")).unwrap_or_default());
    let size = Memo::new(move |_| {
        query
            .with(|q| q.get("size"))
            .and_then(|s| parse_size(&s))
            .unwrap_or((PRESETS[0].width, PRESETS[0].height))
    });

    let brands = RwSignal::new(Vec::<BrandItem>::new());
    let templates = RwSignal::new(None::<Result<Vec<TemplateItem>, String>>);
    let reload = RwSignal::new(0u32);
    let dialog = RwSignal::new(None::<Dialog>);
    let notice = RwSignal::new(None::<String>);
    let groups = RwSignal::new(Vec::<api::BrandGroup>::new());
    spawn_local(async move {
        if let Ok(list) = api::brands().await {
            brands.set(list);
        }
        if let Ok(list) = api::brand_groups().await {
            groups.set(list);
        }
    });
    Effect::new(move |_| {
        let kind = kind.get();
        reload.track();
        spawn_local(async move { templates.set(Some(api::all_templates(&kind).await)) });
    });

    // The brand to preview every template in; none shows each in its own.
    let brand = Memo::new(move |_| {
        brand_param
            .get()
            .parse::<Uuid>()
            .ok()
            .filter(|id| brands.with(|l| l.iter().any(|b| b.id == *id)))
    });
    // That brand's themes; the chosen one, else its default theme.
    let themes = RwSignal::new(Vec::<api::ThemeItem>::new());
    Effect::new(move |_| {
        let Some(id) = brand.get() else {
            themes.set(Vec::new());
            return;
        };
        spawn_local(async move {
            if let Ok(list) = api::themes(id).await {
                if brand.get_untracked() == Some(id) {
                    themes.set(list);
                }
            }
        });
    });
    let theme_id = Memo::new(move |_| {
        let wanted = theme_param.get().parse::<Uuid>().ok();
        themes.with(|l| {
            wanted
                .filter(|id| l.iter().any(|t| t.id == *id))
                .or_else(|| l.iter().find(|t| t.is_default).map(|t| t.id))
        })
    });
    // The themes the templates themselves belong to.
    let own = RwSignal::new(Vec::<ThemeItem>::new());
    Effect::new(move |_| {
        let Some(Ok(list)) = templates.get() else {
            return;
        };
        spawn_local(async move {
            own.set(own_themes(&list).await);
        });
    });
    let looks = Signal::derive(move || Looks {
        preview_in: brand.get().and_then(|id| {
            theme_id
                .get()
                .and_then(|t| {
                    themes.with(|l| l.iter().find(|x| x.id == t).map(|x| x.resolved.clone()))
                })
                .or_else(|| brands.with(|l| l.iter().find(|b| b.id == id).map(BrandItem::theme)))
        }),
        themes: own.get(),
    });
    let size_sig = Signal::derive(move || size.get());

    let go = {
        let navigate = navigate.clone();
        Callback::new(
            move |(kind, brand, theme, size): (String, String, String, (u32, u32))| {
                let mut parts = Vec::new();
                if kind == "design" {
                    parts.push("type=design".to_string());
                }
                if !brand.is_empty() {
                    parts.push(format!("brand={brand}"));
                }
                if !theme.is_empty() {
                    parts.push(format!("theme={theme}"));
                }
                parts.push(format!("size={}x{}", size.0, size.1));
                navigate(
                    &format!("/frames/templates?{}", parts.join("&")),
                    NavigateOptions {
                        replace: true,
                        ..Default::default()
                    },
                );
            },
        )
    };
    // How many of the choices differ from what the tab starts with.
    let active = move || {
        usize::from(brand.get().is_some())
            + usize::from(size.get() != (PRESETS[0].width, PRESETS[0].height))
    };

    let new_href = Signal::derive(move || {
        let picked = brand_param.get().parse::<Uuid>().ok();
        new_url(&kind.get(), picked, Some(size.get()))
    });

    let ordered = Signal::derive(move || match templates.get() {
        // Your own come first, as the server orders them: the last used one leading.
        Some(Ok(mut list)) => {
            list.sort_by_key(|t| t.builtin);
            list
        }
        _ => Vec::new(),
    });
    let section = move |title: &'static str, pick: fn(&TemplateItem) -> bool| {
        let items = Signal::derive(move || {
            ordered.with(|l| l.iter().filter(|t| pick(t)).cloned().collect::<Vec<_>>())
        });
        (!items.with(Vec::is_empty)).then(|| {
            let n = items.with(Vec::len);
            view! {
                <section class="fx-tpl-section">
                    <h2 class="fx-tpl-title">
                        {title}
                        <span class="fx-tpl-count">
                            {format!(" · {n} template{}", if n == 1 { "" } else { "s" })}
                        </span>
                    </h2>
                    <TemplateGrid
                        items
                        looks
                        size=size_sig
                        brands
                        on_action=Callback::new(move |(action, t): (TplAction, TemplateItem)| match action {
                            TplAction::Use => dialog.set(Some(Dialog::Use(t))),
                            TplAction::Preview => {
                                let at = ordered
                                    .with(|l| l.iter().position(|x| x.id == t.id))
                                    .unwrap_or(0);
                                dialog.set(Some(Dialog::Preview(at)));
                            }
                            TplAction::Rename => dialog.set(Some(Dialog::Rename(t))),
                            TplAction::Delete => dialog.set(Some(Dialog::Delete(t))),
                            TplAction::Edit => {
                                use_navigate()(
                                    &format!("/frames/templates/{}/edit", t.id),
                                    NavigateOptions::default(),
                                );
                            }
                        })
                    />
                </section>
            }
        })
    };

    let body = move || match templates.get() {
        None => view! { <p class="fx-hint" role="status">"Loading templates…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(list)) => {
            let user_any = list.iter().any(|t| !t.builtin);
            view! {
                {section("Your templates", |t| !t.builtin)}
                {section("Timeline", |t| t.builtin && t.main_type.as_deref() == Some("timeline"))}
                {section("Product showcase", |t| {
                    t.builtin && t.main_type.as_deref() == Some("showcase") && t.show_kind() == ShowKind::Products
                })}
                {section("Case studies", |t| t.builtin && t.show_kind() == ShowKind::CaseStudies)}
                {section("Feedback", |t| t.builtin && t.show_kind() == ShowKind::Feedback)}
                {section("Welcome screens", |t| t.builtin && t.show_kind() == ShowKind::Welcome)}
                {(!user_any)
                    .then(|| {
                        view! {
                            <p class="fx-hint">
                                "Templates you save from a frame (editor menu, Save as template) appear here."
                            </p>
                        }
                    })}
            }
            .into_any()
        }
    };

    let size_options = move || {
        let (w, h) = size.get();
        let mut opts: Vec<(String, String)> = PRESETS
            .iter()
            .map(|p| {
                (
                    format!("{}x{}", p.width, p.height),
                    format!("{} × {} · {}", p.width, p.height, p.name),
                )
            })
            .collect();
        if !PRESETS.iter().any(|p| p.width == w && p.height == h) {
            opts.insert(0, (format!("{w}x{h}"), format!("{w} × {h}")));
        }
        opts
    };

    view! {
        <FramesTabs active="templates" new_href />
        <div class="fx-toolbar fx-gallery-bar fx-tpl-bar">
            <div class="fx-seg fx-seg-main" role="group" aria-label="Type">
                {["interactive", "design"]
                    .into_iter()
                    .map(|k| {
                        view! {
                            <button
                                aria-pressed=move || (kind.get() == k).to_string()
                                on:click=move |_| go.run((k.to_string(), brand_param.get_untracked(), theme_param.get_untracked(), size.get_untracked()))
                            >
                                {if k == "design" { "DIY" } else { "Interactive" }}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
        <div class="fx-toolbar fx-tpl-filters" role="group" aria-label="Preview settings">
            <crate::ui::Field inline=true label="Preview in">
                                        <crate::ui::Select
                                            attr:aria-label="Brand to preview in"
                                            prop:value=move || {
                                                groups.track();
                                                brand.get().map_or_else(String::new, |b| b.to_string())
                                            }
                                            on:change=move |e| go.run((kind.get_untracked(), event_target_value(&e), String::new(), size.get_untracked()))
                                        >
                                            <option value="" selected=move || brand.get().is_none()>"Template's brand"</option>
                                            <BrandOptions
                                                groups
                                                selected=Signal::derive(move || brand.get().map(|b| b.to_string()).unwrap_or_default())
                                            />
                                        </crate::ui::Select>
                                    </crate::ui::Field>
                                    {move || {
                                        (crate::pickers::SHOW_THEMES && themes.with(Vec::len) > 1)
                                            .then(|| {
                                                view! {
                                                    <crate::ui::Field inline=true label="Theme">
                                                        <crate::ui::Select
                                                            attr:aria-label="Theme to preview in"
                                                            on:change=move |e| {
                                                                go.run((
                                                                    kind.get_untracked(),
                                                                    brand_param.get_untracked(),
                                                                    event_target_value(&e),
                                                                    size.get_untracked(),
                                                                ))
                                                            }
                                                        >
                                                            {themes
                                                                .get()
                                                                .into_iter()
                                                                .map(|t| {
                                                                    let on = theme_id.get_untracked() == Some(t.id);
                                                                    view! { <option value=t.id.to_string() selected=on>{t.name}</option> }
                                                                })
                                                                .collect_view()}
                                                        </crate::ui::Select>
                                                    </crate::ui::Field>
                                                }
                                            })
                                    }}
                                    <crate::ui::Field inline=true label="Size">
                                        <crate::ui::Select
                                            attr:aria-label="Size to preview at"
                                            on:change=move |e| {
                                                if let Some(s) = parse_size(&event_target_value(&e)) {
                                                    go.run((kind.get_untracked(), brand_param.get_untracked(), theme_param.get_untracked(), s));
                                                }
                                            }
                                        >
                                            {move || {
                                                let (w, h) = size.get();
                                                let current = format!("{w}x{h}");
                                                size_options()
                                                    .into_iter()
                                                    .map(|(v, l)| {
                                                        let on = v == current;
                                                        view! { <option value=v selected=on>{l}</option> }
                                                    })
                                                    .collect_view()
                                            }}
                                        </crate::ui::Select>
                                    </crate::ui::Field>
            <crate::ui::Button
                kind=crate::ui::Kind::Text
                attr:disabled=move || active() == 0
                on:click=move |_| {
                    go.run((
                        kind.get_untracked(),
                        String::new(),
                        String::new(),
                        (PRESETS[0].width, PRESETS[0].height),
                    ))
                }
            >
                "Clear"
            </crate::ui::Button>
        </div>
        {move || notice.get().map(|m| view! { <p class="fx-error" role="alert">{m}</p> })}
        {body}
        {move || {
            dialog
                .with(|d| match d {
                    None => None,
                    Some(Dialog::Use(t)) => {
                        Some(
                            view! {
                                <UseDialog
                                    item=t.clone()
                                    groups
                                    size=size.get_untracked()
                                    on_close=Callback::new(move |()| dialog.set(None))
                                />
                            }
                                .into_any(),
                        )
                    }
                    Some(Dialog::Preview(at)) => {
                        Some(
                            view! {
                                <PreviewModal
                                    items=ordered
                                    start=*at
                                    looks
                                    size=size_sig
                                    on_use=Callback::new(move |t: TemplateItem| dialog.set(Some(Dialog::Use(t))))
                                    on_close=Callback::new(move |()| dialog.set(None))
                                />
                            }
                                .into_any(),
                        )
                    }
                    Some(Dialog::Rename(t)) => {
                        Some(
                            view! {
                                <RenameTemplate
                                    item=t.clone()
                                    on_close=Callback::new(move |()| dialog.set(None))
                                    on_done=Callback::new(move |()| {
                                        dialog.set(None);
                                        reload.update(|n| *n += 1);
                                    })
                                />
                            }
                                .into_any(),
                        )
                    }
                    Some(Dialog::Delete(t)) => {
                        let id = t.id;
                        let name = t.name.clone();
                        Some(
                            view! {
                                <Modal title="Delete this template?" on_close=Callback::new(move |()| dialog.set(None))>
                                    <p>
                                        {format!("“{name}” will be removed. Frames already made from it are not affected.")}
                                    </p>
                                    <div class="fx-actions">
                                        <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| dialog.set(None)>
                                            "Cancel"
                                        </crate::ui::Button>
                                        <crate::ui::Button danger=true attr:data-confirm=""
                                            on:click=move |_| {
                                                spawn_local(async move {
                                                    match api::delete_template(id).await {
                                                        Ok(()) => reload.update(|n| *n += 1),
                                                        Err(e) => notice.set(Some(e)),
                                                    }
                                                    dialog.set(None);
                                                });
                                            }
                                        >
                                            "Delete"
                                        </crate::ui::Button>
                                    </div>
                                </Modal>
                            }
                                .into_any(),
                        )
                    }
                })
        }}
    }
}

/// "Use template": name, screen size and brand (the template's own to start with), then a new
/// frame is made from a copy.
#[component]
fn UseDialog(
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

    let create = move |_| {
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
                        on:input=move |e| name.set(event_target_value(&e)) {..} type="text" />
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
                    on:click=create
                >
                    {move || if busy.get() { "Creating…" } else { "Create frame" }}
                </crate::ui::Button>
            </div>
        </Modal>
    }
}

/// A large preview, with next and previous through the templates.
#[component]
fn PreviewModal(
    items: Signal<Vec<TemplateItem>>,
    start: usize,
    looks: Signal<Looks>,
    size: Signal<(u32, u32)>,
    on_use: Callback<TemplateItem>,
    on_close: Callback<()>,
) -> impl IntoView {
    let at = RwSignal::new(start);
    let count = move || items.with(Vec::len).max(1);
    let current = move || items.with(|l| l.get(at.get()).cloned());
    let step = move |delta: isize| {
        at.update(|a| *a = (*a as isize + delta).rem_euclid(count() as isize) as usize)
    };
    view! {
        <Modal title="Preview" on_close>
            <div class="fx-tpl-preview">
                {move || {
                    current()
                        .map(|t| {
                            let theme = looks.with(|l| l.of(&t));
                            view! { <TemplatePlayer item=t theme size=size.get() /> }
                        })
                }}
            </div>
            <div class="fx-tpl-preview-bar">
                <crate::ui::Button attr:aria-label="Previous template" on:click=move |_| step(-1)>
                    "‹ Previous"
                </crate::ui::Button>
                <strong>{move || current().map(|t| t.name).unwrap_or_default()}</strong>
                <crate::ui::Button attr:aria-label="Next template" on:click=move |_| step(1)>
                    "Next ›"
                </crate::ui::Button>
                <span class="fx-bar-spacer"></span>
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>"Close"</crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    on:click=move |_| {
                        if let Some(t) = current() {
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
fn RenameTemplate(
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
