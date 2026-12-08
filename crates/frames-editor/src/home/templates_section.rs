//! The Templates page (and the Dashboard's "Start from a template"): a heading for each type with
//! one line of its templates under it (the rest drop down), and the choices of what to preview them in. A type's own
//! page is the same section showing only that type.

use super::use_set_query;
use crate::{
    api::{self, BrandItem, TemplateItem, ThemeItem},
    dialogs::Modal,
    pickers::BrandOptions,
    templates::{
        own_themes, parse_size, Looks, PreviewModal, RenameTemplate, TemplateGrid, TplAction,
        UseDialog,
    },
    wizard::presets::PRESETS,
};
use frames_core::ShowKind;
use frames_render::SmallPictures;
use leptos::{ev, html, prelude::*, task::spawn_local, wasm_bindgen::JsCast, web_sys};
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

/// One type: its heading and one line of its templates; the rest drop down.
#[component]
fn TypeRow(
    label: &'static str,
    items: Signal<Vec<TemplateItem>>,
    looks: Signal<Looks>,
    size: Signal<(u32, u32)>,
    brands: Memo<Vec<BrandItem>>,
    on_action: Callback<(TplAction, TemplateItem)>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    // Whether some cards don't fit on the line.
    let more = RwSignal::new(false);
    let line = NodeRef::<html::Div>::new();
    // The page may be gone by the time this runs, hence the `try_` reads.
    let measure = move || {
        if open.try_get_untracked() != Some(false) {
            return;
        }
        let Some(grid) = line
            .try_get_untracked()
            .flatten()
            .and_then(|d| d.first_element_child())
        else {
            return;
        };
        let top = |card: Option<web_sys::Element>| {
            card.and_then(|c| c.dyn_into::<web_sys::HtmlElement>().ok())
                .map(|c| c.offset_top())
        };
        more.set(top(grid.last_element_child()) > top(grid.first_element_child()));
    };
    Effect::new(move |_| {
        line.track();
        items.track();
        request_animation_frame(measure);
    });
    let resize = window_event_listener(ev::resize, move |_| measure());
    on_cleanup(move || resize.remove());
    view! {
        <div class="fx-home-group" role="group" aria-label=label>
            <div class="fx-home-group-head">
                <h2 class="fx-home-subtitle">{label}</h2>
                <Show when=move || more.get()>
                    <button
                        type="button"
                        class="fx-icon-btn fx-home-more"
                        aria-label=move || {
                            if open.get() {
                                format!("Show fewer {label} templates")
                            } else {
                                format!("Show all {label} templates")
                            }
                        }
                        title=move || if open.get() { "Show less" } else { "Show all" }
                        aria-expanded=move || open.get().to_string()
                        on:click=move |_| open.update(|o| *o = !*o)
                    >
                        <crate::icons::Icon name="chevron-down" />
                    </button>
                </Show>
            </div>
            <div node_ref=line class:fx-home-line=move || !open.get()>
                <SmallPictures>
                    <TemplateGrid items looks size brands on_action />
                </SmallPictures>
            </div>
        </div>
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
    // The place of the template being previewed.
    let seen = RwSignal::new(None::<usize>);
    let on_preview = Callback::new(move |t: TemplateItem| {
        seen.set(items.with_untracked(|l| l.iter().position(|x| x.id == t.id)));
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
                <TemplateGrid items looks size brands on_select on_preview />
            </SmallPictures>
            {move || {
                seen.get()
                    .map(|start| {
                        view! {
                            <PreviewModal
                                items
                                start
                                looks
                                size
                                on_use=Callback::new(move |t: TemplateItem| on_select.run(t.id))
                                on_close=Callback::new(move |()| seen.set(None))
                            />
                        }
                    })
            }}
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
            // Together by type, so Previous and Next in the preview follow the page.
            list.sort_by_key(|t| (category(t), t.builtin));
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
            Some(Ok(_)) => CATEGORIES
                .into_iter()
                .enumerate()
                .filter(|(at, _)| ordered.with(|l| l.iter().any(|t| category(t) == Some(*at))))
                .map(|(at, label)| {
                    let items = Signal::derive(move || {
                        ordered.with(|l| {
                            l.iter()
                                .filter(|t| category(t) == Some(at))
                                .cloned()
                                .collect::<Vec<_>>()
                        })
                    });
                    view! { <TypeRow label items looks size=size_sig brands on_action /> }
                })
                .collect_view()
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
        let types: Vec<_> = list.iter().map(category).collect();
        assert_eq!(types, [Some(1), Some(1), Some(1), Some(0)]);
    }
}
