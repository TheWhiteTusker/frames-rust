//! The Brands tab (/frames/brands): one section per company, each with a row of its brands. A
//! company only groups brands; nothing else is scoped by it.

use crate::{
    api::{self, BrandItem, CompanyItem, ThemeItem},
    dialogs::Modal,
    icons::Icon,
    tabs::PageActions,
};
use leptos::{ev, prelude::*, task::spawn_local};
use leptos_router::{hooks::use_navigate, NavigateOptions};
use serde_json::json;
use uuid::Uuid;

#[derive(Clone)]
enum Dialog {
    NewCompany,
    RenameCompany(CompanyItem),
    DeleteCompany(CompanyItem),
    DeleteBrand(BrandItem),
    /// Moving a company's default brand: the old company needs a new default.
    MoveBrand {
        brand: BrandItem,
        to: CompanyItem,
    },
    /// Something that can't be done, and why.
    Info(String, String),
}

fn plural(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// Which menu is open: a company's or a brand's, and which of its submenus.
#[derive(Clone, PartialEq)]
struct OpenMenu {
    id: Uuid,
    sub: Option<&'static str>,
}

#[component]
pub fn BrandsTab() -> impl IntoView {
    let companies = RwSignal::new(Vec::<CompanyItem>::new());
    let brands = RwSignal::new(Vec::<BrandItem>::new());
    let themes = RwSignal::new(Vec::<ThemeItem>::new());
    let loaded = RwSignal::new(None::<Result<(), String>>);
    let error = RwSignal::new(None::<String>);
    let dialog = RwSignal::new(None::<Dialog>);
    let menu = RwSignal::new(None::<OpenMenu>);
    let navigate = use_navigate();

    let reload = move || {
        spawn_local(async move {
            let result = async {
                let c = api::companies().await?;
                let b = api::brands().await?;
                let t = api::all_themes().await.unwrap_or_default();
                Ok::<_, String>((c, b, t))
            }
            .await;
            match result {
                Ok((c, b, t)) => {
                    companies.set(c);
                    brands.set(b);
                    themes.set(t);
                    loaded.set(Some(Ok(())));
                }
                Err(e) => loaded.set(Some(Err(e))),
            }
        });
    };
    reload();
    // Run a change, then refresh; a refusal from the server is shown as it is.
    let run =
        move |job: std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>>>>| {
            menu.set(None);
            spawn_local(async move {
                match job.await {
                    Ok(()) => {
                        error.set(None);
                        dialog.set(None);
                        reload();
                    }
                    Err(e) => {
                        dialog.set(None);
                        error.set(Some(e));
                    }
                }
            });
        };

    let run_cb = Callback::new(run);
    let sorted_companies = move || {
        let mut list = companies.get();
        list.sort_by_key(|c| c.name.to_lowercase());
        list
    };
    let brands_of = move |company: Uuid| {
        let mut list: Vec<BrandItem> = brands
            .get()
            .into_iter()
            .filter(|b| b.company_id == Some(company))
            .collect();
        list.sort_by_key(|b| (!b.is_default, b.name.to_lowercase()));
        list
    };

    let add_brand = {
        let navigate = navigate.clone();
        move |company: Uuid| {
            let navigate = navigate.clone();
            spawn_local(async move {
                match api::create_brand(&json!({ "company_id": company, "name": "New brand" }))
                    .await
                {
                    Ok(b) => navigate(
                        &format!("/frames/brands/{}", b.id),
                        NavigateOptions::default(),
                    ),
                    Err(e) => error.set(Some(e)),
                }
            });
        }
    };

    // ---- Brand card
    let brand_card = {
        let navigate = navigate.clone();
        move |b: BrandItem| {
            let id = b.id;
            let theme = themes.with(|l| {
                l.iter()
                    .filter(|t| t.brand_id == id)
                    .find(|t| t.is_default)
                    .or_else(|| l.iter().find(|t| t.brand_id == id))
                    .map(|t| t.resolved.clone())
            });
            let r = theme.unwrap_or_else(|| b.theme());
            let logo = r.logo.or_else(|| b.logo_media());
            let heading = format!(
                "font-family:'{}',sans-serif;color:{}",
                r.heading_font.replace(['\'', '"', ';'], ""),
                r.text
            );
            let mark = match logo {
                Some(m) => view! { <img class="fx-bcard-logo" src=frames_render::api_url(&format!("/media/{m}")) alt=b.name.clone() /> }
                    .into_any(),
                None => view! { <span class="fx-bcard-name" style=heading.clone()>{b.name.clone()}</span> }.into_any(),
            };
            let swatches = (0..4)
                .map(|i| view! { <span class="fx-swatch-chip" style=format!("background:{}", b.hex(i))></span> })
                .collect_view();
            let mut info = format!("Used in {}", plural(b.used_in, "frame", "frames"));
            if crate::pickers::SHOW_THEMES {
                info = format!("{} · {info}", plural(b.theme_count, "theme", "themes"));
            }
            let (company_id, is_default) = (b.company_id.unwrap_or_default(), b.is_default);
            let siblings = brands.with(|l| {
                l.iter()
                    .filter(|x| x.company_id == b.company_id && x.id != id)
                    .count()
            });
            let item = move |label: &'static str, danger: bool, run: Callback<()>| {
                view! {
                    <button
                        type="button"
                        role="menuitem"
                        class:fx-danger=danger
                        on:click=move |_| {
                            menu.set(None);
                            run.run(());
                        }
                    >
                        {label}
                    </button>
                }
            };
            let (b_edit, b_dup, b_def, b_del, b_mv) =
                (b.clone(), b.clone(), b.clone(), b.clone(), b.clone());
            let nav = navigate.clone();
            let open_here = move || menu.get().is_some_and(|m| m.id == id);
            view! {
                <article class="fx-bcard">
                    <a
                        class="fx-bcard-top"
                        href=format!("/frames/brands/{id}")
                        style=format!("background:{};border-color:{}", r.background, r.surface)
                    >
                        <span class="fx-bcard-mark">{mark}</span>
                        <span class="fx-bcard-aa" style=heading aria-hidden="true">"Aa"</span>
                        <span class="fx-bcard-swatches">{swatches}</span>
                    </a>
                    <div class="fx-bcard-bottom">
                        <div class="fx-bcard-info">
                            <span class="fx-bcard-title">
                                <strong>{b.name.clone()}</strong>
                                {is_default.then(|| view! { <span class="fx-badge">"Default"</span> })}
                            </span>
                            <small class="fx-hint">{info}</small>
                        </div>
                        <div class="fx-menu-wrap">
                            <button
                                type="button"
                                class="fx-icon-btn"
                                aria-label=format!("More actions for {}", b.name)
                                aria-haspopup="menu"
                                on:click=move |_| {
                                    menu.update(|m| {
                                        *m = if m.as_ref().is_some_and(|x| x.id == id) {
                                            None
                                        } else {
                                            Some(OpenMenu { id, sub: None })
                                        }
                                    })
                                }
                            >
                                <Icon name="more" />
                            </button>
                            {move || {
                                open_here()
                                    .then(|| {
                                        let nav = nav.clone();
                                        let (b_edit, b_dup, b_def, b_del, b_mv) =
                                            (b_edit.clone(), b_dup.clone(), b_def.clone(), b_del.clone(), b_mv.clone());
                                        let others = companies.get().into_iter().filter(|c| c.id != company_id).collect::<Vec<_>>();
                                        let sub_open = menu.get().is_some_and(|m| m.sub == Some("move"));
                                        view! {
                                            <crate::ui::Menu on_close=Callback::new(move |()| menu.set(None))>
                                                {item("Edit", false, Callback::new(move |()| {
                                                    nav(&format!("/frames/brands/{}", b_edit.id), NavigateOptions::default())
                                                }))}
                                                {item("Duplicate", false, Callback::new(move |()| {
                                                    let id = b_dup.id;
                                                    run(Box::pin(async move { api::duplicate_brand(id).await.map(|_| ()) }))
                                                }))}
                                                {(!is_default)
                                                    .then(|| {
                                                        let b = b_def.clone();
                                                        item("Set as default", false, Callback::new(move |()| {
                                                            let (company, id) = (b.company_id.unwrap_or_default(), b.id);
                                                            run(Box::pin(async move {
                                                                api::update_company(company, &json!({ "default_brand_id": id }))
                                                                    .await
                                                                    .map(|_| ())
                                                            }))
                                                        }))
                                                    })}
                                                <button
                                                    type="button"
                                                    role="menuitem"
                                                    aria-haspopup="menu"
                                                    aria-expanded=sub_open.to_string()
                                                    on:click=move |_| {
                                                        menu.update(|m| {
                                                            if let Some(m) = m {
                                                                m.sub = if m.sub == Some("move") { None } else { Some("move") };
                                                            }
                                                        })
                                                    }
                                                >
                                                    "Move to company ▸"
                                                </button>
                                                {sub_open
                                                    .then(|| {
                                                        if others.is_empty() {
                                                            view! { <span class="fx-menu-note">"No other company"</span> }.into_any()
                                                        } else {
                                                            others
                                                                .into_iter()
                                                                .map(|c| {
                                                                    let (b, to) = (b_mv.clone(), c.clone());
                                                                    view! {
                                                                        <button
                                                                            type="button"
                                                                            role="menuitem"
                                                                            class="fx-submenu-item"
                                                                            on:click=move |_| {
                                                                                menu.set(None);
                                                                                if siblings == 0 {
                                                                                    dialog.set(Some(Dialog::Info(
                                                                                        "Can't move this brand".into(),
                                                                                        "It is the only brand of its company, and a company always keeps one. Add another brand first.".into(),
                                                                                    )));
                                                                                } else if b.is_default {
                                                                                    dialog.set(Some(Dialog::MoveBrand { brand: b.clone(), to: to.clone() }));
                                                                                } else {
                                                                                    let (id, to) = (b.id, to.id);
                                                                                    run(Box::pin(async move { api::move_brand(id, to, None).await }));
                                                                                }
                                                                            }
                                                                        >
                                                                            {c.name}
                                                                        </button>
                                                                    }
                                                                })
                                                                .collect_view()
                                                                .into_any()
                                                        }
                                                    })}
                                                {item("Delete", true, Callback::new(move |()| {
                                                    if siblings == 0 {
                                                        dialog.set(Some(Dialog::Info(
                                                            "Can't delete this brand".into(),
                                                            "It is the last brand of its company. A company always keeps at least one brand.".into(),
                                                        )));
                                                    } else if b_del.is_default {
                                                        dialog.set(Some(Dialog::Info(
                                                            "Can't delete the default brand".into(),
                                                            "Choose another default brand for the company first (Set as default on another brand), then delete this one.".into(),
                                                        )));
                                                    } else {
                                                        dialog.set(Some(Dialog::DeleteBrand(b_del.clone())));
                                                    }
                                                }))}
                                            </crate::ui::Menu>
                                        }
                                    })
                            }}
                        </div>
                    </div>
                </article>
            }
        }
    };

    // ---- Company section
    let section = {
        let brand_card = brand_card.clone();
        move |c: CompanyItem| {
            let id = c.id;
            let list = brands_of(id);
            let others = list
                .iter()
                .filter(|b| !b.is_default)
                .cloned()
                .collect::<Vec<_>>();
            let open_here = move || menu.get().is_some_and(|m| m.id == id);
            let (c_rename, c_delete) = (c.clone(), c.clone());
            let add = add_brand.clone();
            let sub_open = move || {
                menu.get()
                    .is_some_and(|m| m.id == id && m.sub == Some("default"))
            };
            view! {
                <section class="fx-company-section" aria-label=c.name.clone()>
                    <header class="fx-company-head">
                        <h2 class="fx-company-title">{c.name.clone()}</h2>
                        <div class="fx-menu-wrap">
                            <button
                                type="button"
                                class="fx-icon-btn"
                                aria-label=format!("More actions for {}", c.name)
                                aria-haspopup="menu"
                                on:click=move |_| {
                                    menu.update(|m| {
                                        *m = if m.as_ref().is_some_and(|x| x.id == id) {
                                            None
                                        } else {
                                            Some(OpenMenu { id, sub: None })
                                        }
                                    })
                                }
                            >
                                <Icon name="more" />
                            </button>
                            {move || {
                                open_here()
                                    .then(|| {
                                        let (c_rename, c_delete) = (c_rename.clone(), c_delete.clone());
                                        let others = others.clone();
                                        view! {
                                            <crate::ui::Menu on_close=Callback::new(move |()| menu.set(None))>
                                                <button type="button" role="menuitem" on:click=move |_| {
                                                    menu.set(None);
                                                    dialog.set(Some(Dialog::RenameCompany(c_rename.clone())));
                                                }>
                                                    "Rename"
                                                </button>
                                                <button
                                                    type="button"
                                                    role="menuitem"
                                                    aria-haspopup="menu"
                                                    aria-expanded=sub_open().to_string()
                                                    on:click=move |_| {
                                                        menu.update(|m| {
                                                            if let Some(m) = m {
                                                                m.sub = if m.sub == Some("default") { None } else { Some("default") };
                                                            }
                                                        })
                                                    }
                                                >
                                                    "Set default brand ▸"
                                                </button>
                                                {sub_open()
                                                    .then(|| {
                                                        if others.is_empty() {
                                                            view! { <span class="fx-menu-note">"Only one brand"</span> }.into_any()
                                                        } else {
                                                            others
                                                                .iter()
                                                                .map(|b| {
                                                                    let (bid, name) = (b.id, b.name.clone());
                                                                    view! {
                                                                        <button type="button" role="menuitem" class="fx-submenu-item" on:click=move |_| {
                                                                            run(Box::pin(async move {
                                                                                api::update_company(id, &json!({ "default_brand_id": bid }))
                                                                                    .await
                                                                                    .map(|_| ())
                                                                            }))
                                                                        }>
                                                                            {name}
                                                                        </button>
                                                                    }
                                                                })
                                                                .collect_view()
                                                                .into_any()
                                                        }
                                                    })}
                                                <button type="button" role="menuitem" class="fx-danger" on:click=move |_| {
                                                    menu.set(None);
                                                    dialog.set(Some(Dialog::DeleteCompany(c_delete.clone())));
                                                }>
                                                    "Delete company"
                                                </button>
                                            </crate::ui::Menu>
                                        }
                                    })
                            }}
                        </div>
                    </header>
                    <div class="fx-brand-row">
                        {list.into_iter().map(brand_card.clone()).collect_view()}
                        <button type="button" class="fx-bcard-add" on:click=move |_| add(id)>
                            <Icon name="plus" />
                            <strong>"Add brand"</strong>
                        </button>
                    </div>
                </section>
            }
        }
    };

    let body = move || match loaded.get() {
        None => view! { <p class="fx-hint" role="status">"Loading brands…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(())) => sorted_companies()
            .into_iter()
            .map(section.clone())
            .collect_view()
            .into_any(),
    };

    view! {
        <PageActions new_company=Callback::new(move |()| dialog.set(Some(Dialog::NewCompany))) />
        {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
        {body}
        {move || {
            dialog
                .get()
                .map(|d| {
                    let close = Callback::new(move |()| dialog.set(None));
                    match d {
                        Dialog::NewCompany => view! { <NewCompany close run=run_cb /> }.into_any(),
                        Dialog::RenameCompany(c) => view! { <RenameCompany company=c close run=run_cb /> }.into_any(),
                        Dialog::DeleteCompany(c) => view! { <DeleteCompany company=c close run=run_cb /> }.into_any(),
                        Dialog::DeleteBrand(b) => {
                            let warn = match b.used_in {
                                0 => String::new(),
                                n => format!(
                                    " {} use it. They keep their look, but are no longer linked to the brand.",
                                    plural(n, "frame", "frames")
                                ),
                            };
                            let id = b.id;
                            view! {
                                <Modal title="Delete this brand?" on_close=close>
                                    <p>{format!("“{}” and its saved templates will be deleted.{warn}", b.name)}</p>
                                    <div class="fx-actions">
                                        <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| close.run(())>"Cancel"</crate::ui::Button>
                                        <crate::ui::Button danger=true attr:data-confirm=""
                                            on:click=move |_| run(Box::pin(async move { api::delete_brand(id).await }))
                                        >
                                            "Delete brand"
                                        </crate::ui::Button>
                                    </div>
                                </Modal>
                            }
                                .into_any()
                        }
                        Dialog::MoveBrand { brand, to } => {
                            view! { <MoveDefault brand brands=brands.get_untracked() to close run=run_cb /> }.into_any()
                        }
                        Dialog::Info(title, text) => view! {
                            <Modal title=title on_close=close>
                                <p>{text}</p>
                                <div class="fx-actions">
                                    <crate::ui::Button kind=crate::ui::Kind::Primary attr:data-confirm="" on:click=move |_| close.run(())>"OK"</crate::ui::Button>
                                </div>
                            </Modal>
                        }
                            .into_any(),
                    }
                })
        }}
    }
}

type Job = std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>>>>;

/// Company name and the first brand's name (which follows it until edited).
#[component]
fn NewCompany(close: Callback<()>, run: Callback<Job>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let brand = RwSignal::new(String::new());
    let brand_touched = RwSignal::new(false);
    let submit = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let (n, b) = (name.get_untracked(), brand.get_untracked());
        if n.trim().is_empty() {
            return;
        }
        run.run(Box::pin(async move {
            api::create_company(n.trim(), b.trim()).await.map(|_| ())
        }));
    };
    view! {
        <Modal title="New company" on_close=close>
            <form on:submit=submit>
                <crate::ui::Field label="Company name">
                    <crate::ui::Input
                        prop:value=move || name.get()
                        on:input=move |e| {
                            let v = event_target_value(&e);
                            if !brand_touched.get_untracked() {
                                brand.set(v.clone());
                            }
                            name.set(v);
                        }
                    />
                </crate::ui::Field>
                <crate::ui::Field label="First brand name">
                    <crate::ui::Input
                        prop:value=move || brand.get()
                        on:input=move |e| {
                            brand_touched.set(true);
                            brand.set(event_target_value(&e));
                        }
                    />
                </crate::ui::Field>
                <p class="fx-hint">"The first brand becomes the company's default brand."</p>
                <div class="fx-actions">
                    <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| close.run(())>"Cancel"</crate::ui::Button>
                    <crate::ui::Button kind=crate::ui::Kind::Primary submit=true attr:disabled=move || name.get().trim().is_empty()>
                        "Create company"
                    </crate::ui::Button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn RenameCompany(company: CompanyItem, close: Callback<()>, run: Callback<Job>) -> impl IntoView {
    let name = RwSignal::new(company.name.clone());
    let id = company.id;
    let submit = move |e: ev::SubmitEvent| {
        e.prevent_default();
        let n = name.get_untracked();
        if n.trim().is_empty() {
            return;
        }
        run.run(Box::pin(async move {
            api::update_company(id, &json!({ "name": n }))
                .await
                .map(|_| ())
        }));
    };
    view! {
        <Modal title="Rename company" on_close=close>
            <form on:submit=submit>
                <crate::ui::Field label="Company name">
                    <crate::ui::Input
                        prop:value=move || name.get()
                        on:input=move |e| name.set(event_target_value(&e))
                    />
                </crate::ui::Field>
                <div class="fx-actions">
                    <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| close.run(())>"Cancel"</crate::ui::Button>
                    <crate::ui::Button kind=crate::ui::Kind::Primary submit=true attr:disabled=move || name.get().trim().is_empty()>
                        "Rename"
                    </crate::ui::Button>
                </div>
            </form>
        </Modal>
    }
}

/// Only a company with a single, unused brand can be deleted; otherwise say why not.
#[component]
fn DeleteCompany(company: CompanyItem, close: Callback<()>, run: Callback<Job>) -> impl IntoView {
    let id = company.id;
    let reason = if company.brand_count > 1 {
        Some(format!(
            "{} has {}. Delete or move all but one brand first, and only a company whose single brand is not used in any frame can be deleted.",
            company.name,
            plural(company.brand_count, "brand", "brands")
        ))
    } else if company.frame_count > 0 {
        Some(format!(
            "The brand of {} is used in {}. Only a company whose single brand is unused can be deleted.",
            company.name,
            plural(company.frame_count, "frame", "frames")
        ))
    } else {
        None
    };
    match reason {
        Some(text) => view! {
            <Modal title="Can't delete this company" on_close=close>
                <p>{text}</p>
                <div class="fx-actions">
                    <crate::ui::Button kind=crate::ui::Kind::Primary attr:data-confirm="" on:click=move |_| close.run(())>"OK"</crate::ui::Button>
                </div>
            </Modal>
        }
        .into_any(),
        None => view! {
            <Modal title=format!("Delete {}?", company.name) on_close=close>
                <p>"Its brand and the brand's templates are deleted with it."</p>
                <div class="fx-actions">
                    <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| close.run(())>"Cancel"</crate::ui::Button>
                    <crate::ui::Button danger=true attr:data-confirm=""
                        on:click=move |_| run.run(Box::pin(async move { api::delete_company(id).await }))
                    >
                        "Delete company"
                    </crate::ui::Button>
                </div>
            </Modal>
        }
        .into_any(),
    }
}

/// The brand being moved is its company's default: pick which brand takes over there.
#[component]
fn MoveDefault(
    brand: BrandItem,
    brands: Vec<BrandItem>,
    to: CompanyItem,
    close: Callback<()>,
    run: Callback<Job>,
) -> impl IntoView {
    let options: Vec<BrandItem> = brands
        .into_iter()
        .filter(|b| b.company_id == brand.company_id && b.id != brand.id)
        .collect();
    let chosen = RwSignal::new(options.first().map(|b| b.id));
    let (id, to_id) = (brand.id, to.id);
    view! {
        <Modal title=format!("Move {} to {}", brand.name, to.name) on_close=close>
            <p>"This is its company's default brand. Which brand becomes the default there?"</p>
            <crate::ui::Field label="New default brand">
                <crate::ui::Select on:change=move |e| chosen.set(event_target_value(&e).parse().ok())>
                    {options
                        .iter()
                        .map(|b| view! { <option value=b.id.to_string()>{b.name.clone()}</option> })
                        .collect_view()}
                </crate::ui::Select>
            </crate::ui::Field>
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| close.run(())>"Cancel"</crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary attr:data-confirm=""
                    attr:disabled=move || chosen.get().is_none()
                    on:click=move |_| {
                        let next = chosen.get_untracked();
                        run.run(Box::pin(async move { api::move_brand(id, to_id, next).await }))
                    }
                >
                    "Move brand"
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
