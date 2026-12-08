//! The Templates page (and the Dashboard's "Start from a template"): a card for each type of template (DIY templates are shown
//! themselves), with the choices of what to preview them in. Each card opens its type's own page,
//! which is the same section showing that type's templates.

use super::use_set_query;
use crate::{
    api::{self, BrandItem, TemplateItem, ThemeItem},
    dialogs::Modal,
    pickers::BrandOptions,
    templates::{
        own_themes, parse_size, Looks, PreviewModal, RenameTemplate, TemplateGrid, TemplateThumb,
        TplAction, UseDialog,
    },
    wizard::presets::PRESETS,
};
use frames_core::ShowKind;
use frames_render::SmallPictures;
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{
    hooks::{use_location, use_navigate, use_query_map},
    NavigateOptions,
};
use uuid::Uuid;

/// The types of interactive template, in the order they are shown.
const CATEGORIES: [&str; 5] = [
    "Welcome Screen",
    "Timeline",
    "Product Showcase",
    "Case Studies",
    "Feedback",
];

/// Each type's page is `/frames/templates/{slug}`, in the order of `CATEGORIES`.
const SLUGS: [&str; 5] = [
    "welcome-screen",
    "timeline",
    "product-showcase",
    "case-studies",
    "feedback",
];

/// The type a page's address names, as a place in `CATEGORIES`.
pub fn type_of_slug(slug: &str) -> Option<usize> {
    SLUGS.iter().position(|s| *s == slug)
}

/// The name of the type a page's address names.
pub fn type_name(slug: &str) -> Option<&'static str> {
    type_of_slug(slug).map(|at| CATEGORIES[at])
}

/// Which of `CATEGORIES` a template belongs to.
fn category(item: &TemplateItem) -> Option<usize> {
    if item.kind == "design" {
        return None;
    }
    match item.main_type.as_deref() {
        Some("timeline") => Some(1),
        Some("showcase") => Some(match item.show_kind() {
            ShowKind::Welcome => 0,
            ShowKind::Products => 2,
            ShowKind::CaseStudies => 3,
            ShowKind::Feedback => 4,
        }),
        _ => None,
    }
}

/// The template pictured on a type's card (a built-in with something in it, if there is one), and
/// how many templates the type has. None when it has none.
fn cover(list: &[TemplateItem], at: usize) -> Option<(TemplateItem, usize)> {
    let of_type = || list.iter().filter(|t| category(t) == Some(at));
    let shown = of_type()
        .find(|t| t.builtin && !t.plain)
        .or_else(|| of_type().next())?;
    Some((shown.clone(), of_type().count()))
}

/// One type of template.
#[component]
fn TemplateCard(
    label: &'static str,
    count: usize,
    item: TemplateItem,
    looks: Signal<Looks>,
    size: Signal<(u32, u32)>,
    on_open: Callback<()>,
) -> impl IntoView {
    let templates = format!("{count} template{}", if count == 1 { "" } else { "s" });
    view! {
        <button type="button" class="fx-home-type" on:click=move |_| on_open.run(())>
            <span class="fx-home-type-thumb" aria-hidden="true">
                {move || {
                    view! {
                        <TemplateThumb item=item.clone() theme=looks.with(|l| l.of(&item)) size=size.get() />
                    }
                }}
            </span>
            <span class="fx-home-type-name">{label}</span>
            <span class="fx-home-type-count">{templates}</span>
        </button>
    }
}

/// How many templates the Dashboard offers.
const STARTERS: usize = 6;

/// "Start from a template": the first few; choosing one opens the wizard with it chosen.
#[component]
pub fn StarterTemplates(groups: RwSignal<Vec<api::BrandGroup>>) -> impl IntoView {
    let templates = RwSignal::new(None::<Result<Vec<TemplateItem>, String>>);
    let own = RwSignal::new(Vec::<ThemeItem>::new());
    spawn_local(async move {
        let result = api::all_templates("interactive").await.map(|mut list| {
            // The same order as the Templates page: your own first.
            list.sort_by_key(|t| t.builtin);
            list.retain(|t| category(t).is_some());
            list.truncate(STARTERS);
            list
        });
        let list = result.clone().unwrap_or_default();
        templates.set(Some(result));
        own.set(own_themes(&list).await);
    });
    let items = Signal::derive(move || templates.get().and_then(Result::ok).unwrap_or_default());
    let looks = Signal::derive(move || Looks {
        preview_in: None,
        themes: own.get(),
    });
    let size = Signal::derive(|| (PRESETS[0].width, PRESETS[0].height));
    let brands = Signal::derive(move || {
        groups.with(|l| {
            l.iter()
                .flat_map(|g| g.brands.clone())
                .collect::<Vec<BrandItem>>()
        })
    });
    let navigate = use_navigate();
    let on_select = Callback::new(move |id: Uuid| {
        let brand = items.with_untracked(|l| l.iter().find(|t| t.id == id)?.brand_id);
        let brand = brand.map_or_else(String::new, |b| format!("&brand={b}"));
        navigate(
            &format!("/new?type=interactive&template={id}{brand}"),
            NavigateOptions::default(),
        )
    });
    view! {
        <section class="fx-home-section fx-home-starters" aria-label="Start from a template">
            <div class="fx-home-head">
                <h2 class="fx-home-title">"Start from a template"</h2>
            </div>
            {move || {
                templates
                    .with(|t| t.as_ref().and_then(|r| r.as_ref().err().cloned()))
                    .map(|e| view! { <p class="fx-error" role="alert">{e}</p> })
            }}
            <SmallPictures>
                <TemplateGrid items looks size brands on_select />
            </SmallPictures>
        </section>
    }
}

enum Dialog {
    Use(TemplateItem),
    Preview(usize),
    Rename(TemplateItem),
    Delete(TemplateItem),
}

#[component]
pub fn TemplatesSection(
    groups: RwSignal<Vec<api::BrandGroup>>,
    /// On a type's own page: show only that type's templates.
    #[prop(optional)]
    only: Option<usize>,
) -> impl IntoView {
    let query = use_query_map();
    let set = use_set_query();
    let kind = Memo::new(move |_| {
        query
            .with(|q| q.get("tpl"))
            .filter(|k| crate::pickers::SHOW_DIY && k == "design")
            .unwrap_or_else(|| "interactive".to_string())
    });
    let brand_param = Memo::new(move |_| query.with(|q| q.get("in")).unwrap_or_default());
    let theme_param = Memo::new(move |_| query.with(|q| q.get("theme")).unwrap_or_default());
    let size = Memo::new(move |_| {
        query
            .with(|q| q.get("size"))
            .and_then(|s| parse_size(&s))
            .unwrap_or((PRESETS[0].width, PRESETS[0].height))
    });

    let brands = Memo::new(move |_| {
        groups.with(|l| {
            l.iter()
                .flat_map(|g| g.brands.clone())
                .collect::<Vec<BrandItem>>()
        })
    });
    let templates = RwSignal::new(None::<Result<Vec<TemplateItem>, String>>);
    let reload = RwSignal::new(0u32);
    let dialog = RwSignal::new(None::<Dialog>);
    let notice = RwSignal::new(None::<String>);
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

    let default_size = (PRESETS[0].width, PRESETS[0].height);
    // How many of the choices differ from what the section starts with.
    let active =
        move || usize::from(brand.get().is_some()) + usize::from(size.get() != default_size);

    let ordered = Signal::derive(move || match templates.get() {
        // Your own come first, as the server orders them: the last used one leading.
        Some(Ok(mut list)) => {
            list.sort_by_key(|t| t.builtin);
            list.retain(|t| only.is_none_or(|at| category(t) == Some(at)));
            list
        }
        _ => Vec::new(),
    });
    let navigate = use_navigate();
    let search = use_location().search;
    // The choices made here go along to a type's page and back.
    let with_choices = move |path: String| {
        let query = search.get_untracked();
        let query = query.trim_start_matches('?');
        if query.is_empty() {
            path
        } else {
            format!("{path}?{query}")
        }
    };
    let open_type = {
        let navigate = use_navigate();
        Callback::new(move |at: usize| {
            navigate(
                &with_choices(format!("/frames/templates/{}", SLUGS[at])),
                NavigateOptions::default(),
            )
        })
    };
    let on_action = Callback::new(move |(action, t): (TplAction, TemplateItem)| match action {
        TplAction::Preview => {
            let at = ordered
                .with(|l| l.iter().position(|x| x.id == t.id))
                .unwrap_or(0);
            dialog.set(Some(Dialog::Preview(at)));
        }
        TplAction::Rename => dialog.set(Some(Dialog::Rename(t))),
        TplAction::Delete => dialog.set(Some(Dialog::Delete(t))),
        TplAction::Edit => navigate(
            &format!("/frames/templates/{}/edit", t.id),
            NavigateOptions::default(),
        ),
    });

    let body = move || {
        match templates.get() {
            None => view! {
                <div class="fx-home-row" role="status" aria-label="Loading templates">
                    {CATEGORIES
                        .iter()
                        .map(|_| {
                            view! {
                                <div class="fx-home-type" aria-hidden="true">
                                    <div class="fx-home-type-thumb fx-skel"></div>
                                    <div class="fx-skel fx-skel-line"></div>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            }
            .into_any(),
            Some(Err(e)) => view! {
                <p class="fx-error" role="alert">{e}</p>
                <crate::ui::Button on:click=move |_| {
                    templates.set(None);
                    reload.update(|n| *n += 1);
                }>"Try again"</crate::ui::Button>
            }
            .into_any(),
            Some(Ok(_)) if only.is_some() => {
                if ordered.with(Vec::is_empty) {
                    view! { <p class="fx-hint">"No templates of this type yet."</p> }.into_any()
                } else {
                    view! {
                        <SmallPictures>
                            <TemplateGrid items=ordered looks size=size_sig brands on_action />
                        </SmallPictures>
                    }
                    .into_any()
                }
            }
            // DIY templates have no types, so they are shown themselves.
            Some(Ok(list)) if kind.get() == "design" => {
                if list.is_empty() {
                    view! {
                    <p class="fx-hint">
                        "No DIY templates yet. Save one from a frame (editor menu, Save as template)."
                    </p>
                }
                .into_any()
                } else {
                    view! {
                        <div class="fx-home-diy">
                            <SmallPictures>
                                <TemplateGrid items=ordered looks size=size_sig brands on_action />
                            </SmallPictures>
                        </div>
                    }
                    .into_any()
                }
            }
            Some(Ok(_)) => view! {
                <div class="fx-home-row">
                    <SmallPictures>
                        {CATEGORIES
                            .into_iter()
                            .enumerate()
                            .filter_map(|(at, label)| {
                                let (item, count) = ordered.with(|l| cover(l, at))?;
                                Some(view! {
                                    <TemplateCard
                                        label
                                        count
                                        item
                                        looks
                                        size=size_sig
                                        on_open=Callback::new(move |()| open_type.run(at))
                                    />
                                })
                            })
                            .collect_view()}
                    </SmallPictures>
                </div>
            }
            .into_any(),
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

    let segment = move |value: &'static str, label: &'static str| {
        view! {
            <button
                aria-pressed=move || (kind.get() == value).to_string()
                on:click=move |_| {
                    let chosen = if value == "design" { value } else { "" };
                    set.run(vec![("tpl", chosen.to_string())])
                }
            >
                {label}
            </button>
        }
    };

    view! {
        <section class="fx-home-section" aria-label=only.map_or("Templates", |at| CATEGORIES[at])>
        <div class="fx-home-head">
        <div class="fx-home-heading">
            {only.map(|_| view! {
                <a class="fx-btn fx-btn-primary" href=move || with_choices("/frames/templates".to_string())>
                    <crate::icons::Icon name="back" />
                    "Back"
                </a>
            })}
        </div>
        <div class="fx-home-controls" role="group" aria-label="Template choices">
            {crate::pickers::SHOW_DIY.then(|| view! {
                <div class="fx-seg" role="group" aria-label="Type">
                    {segment("interactive", "Interactive")} {segment("design", "DIY")}
                </div>
            })}
            <crate::ui::Field inline=true label="Preview in">
                                        <crate::ui::Select
                                            attr:aria-label="Brand to preview in"
                                            prop:value=move || {
                                                groups.track();
                                                brand.get().map_or_else(String::new, |b| b.to_string())
                                            }
                                            on:change=move |e| set.run(vec![("in", event_target_value(&e)), ("theme", String::new())])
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
                                                            on:change=move |e| set.run(vec![("theme", event_target_value(&e))])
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
                                                let value = event_target_value(&e);
                                                if parse_size(&value).is_some() {
                                                    set.run(vec![("size", value)]);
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
                    set.run(vec![
                        ("in", String::new()),
                        ("theme", String::new()),
                        ("size", String::new()),
                    ])
                }
            >
                "Clear"
            </crate::ui::Button>
        </div>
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
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, main: &str, kind: &str, builtin: bool, plain: bool) -> TemplateItem {
        serde_json::from_value(serde_json::json!({
            "id": Uuid::nil(), "brand_id": null, "name": name, "kind": "interactive",
            "main_type": main, "builtin": builtin, "plain": plain,
            "content": { "showcase": { "kind": kind } },
        }))
        .unwrap()
    }

    #[test]
    fn templates_are_grouped_by_type() {
        let list = [
            item("Mine", "timeline", "products", false, false),
            item("Plain", "timeline", "products", true, true),
            item("Road", "timeline", "products", true, false),
            item("Guests", "showcase", "welcome", true, false),
        ];
        let (shown, count) = cover(&list, 1).unwrap();
        assert_eq!((shown.name.as_str(), count), ("Road", 3));
        assert_eq!(cover(&list, 0).unwrap().1, 1);
        assert!(cover(&list, 4).is_none());
    }
}
