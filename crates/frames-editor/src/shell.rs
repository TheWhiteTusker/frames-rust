//! The app shell: left menu, header with breadcrumb, and the area the pages render into. It is only a
//! frame around the pages; the pages themselves (see `pages` and `gallery`) don't depend on it, so
//! Nex can mount them inside its own shell.

use crate::{icons::Icon, tabs::new_url, templates::parse_size, wizard::presets::PRESETS};
use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_query_map};

/// (label, link) pairs for the breadcrumb; the last has no link.
fn breadcrumb(path: &str) -> Vec<(String, Option<&'static str>)> {
    let mut crumbs = vec![("Frames".into(), Some("/frames"))];
    let mut parts = path.trim_matches('/').split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    match (first, second) {
        ("frames", "") => crumbs.push(("Dashboard".into(), None)),
        ("frames", "yours") => crumbs.push(("Your frames".into(), None)),
        ("frames", "settings") => crumbs.push(("Settings".into(), None)),
        // The list of brands is on Settings; this is one brand's own page.
        ("frames", "brands") => {
            crumbs.push(("Settings".into(), Some("/frames/settings")));
            crumbs.push(("Brand".into(), None));
        }
        ("frames", "media") => crumbs.push(("Media".into(), None)),
        ("frames", "templates") => match parts.next().and_then(crate::home::type_name) {
            Some(name) => {
                crumbs.push(("Templates".into(), Some("/frames/templates")));
                crumbs.push((name.into(), None));
            }
            None => crumbs.push(("Templates".into(), None)),
        },
        ("new", _) => crumbs.push(("New".into(), None)),
        ("edit", slug) => crumbs.push((slug.to_string(), None)),
        _ => {}
    }
    crumbs
}

#[component]
fn NavItem(
    href: &'static str,
    label: &'static str,
    /// Paths under these also count as this page.
    #[prop(optional)]
    under: &'static [&'static str],
) -> impl IntoView {
    let location = use_location();
    let active = move || {
        let path = location.pathname.get();
        path.trim_end_matches('/') == href
            || under.iter().any(|p| path.starts_with(&format!("{p}/")))
    };
    view! {
        <a class="fx-nav-item" href=href aria-current=move || active().then_some("page")>
            {label}
        </a>
    }
}

/// The way back from the editor, in its own top bar: the frame's name follows it.
#[component]
pub fn EditorCrumbs() -> impl IntoView {
    view! {
        <nav class="fx-crumbs fx-crumbs-editor" aria-label="Breadcrumb">
            <a href="/frames">"Frames"</a>
            <Icon name="chevron-right" />
        </nav>
    }
}

#[component]
pub fn Shell(children: Children) -> impl IntoView {
    let location = use_location();
    let query = use_query_map();
    // "+ Create" starts the wizard. On the templates pages it takes along the brand and size
    // being previewed there.
    let create_href = move || {
        if !location.pathname.get().starts_with("/frames/templates") {
            return "/new".to_string();
        }
        query.with(|q| {
            let size = q
                .get("size")
                .and_then(|s| parse_size(&s))
                .filter(|s| *s != (PRESETS[0].width, PRESETS[0].height));
            let brand = q.get("in").and_then(|b| b.parse().ok());
            new_url(&q.get("tpl").unwrap_or_default(), brand, size)
        })
    };
    let crumbs = move || {
        let items = breadcrumb(&location.pathname.get());
        let last = items.len() - 1;
        items
            .into_iter()
            .enumerate()
            .map(|(i, (label, href))| {
                let text = match href {
                    Some(href) => view! { <a href=href>{label}</a> }.into_any(),
                    None if i == last => {
                        view! { <span class="fx-crumb-current" aria-current="page">{label}</span> }
                            .into_any()
                    }
                    None => view! { <span>{label}</span> }.into_any(),
                };
                view! {
                    {(i > 0).then(|| view! { <Icon name="chevron-right" /> })}
                    {text}
                }
            })
            .collect_view()
    };

    view! {
        <div
            class="fx-shell"
            class:fx-bare=move || {
                let path = location.pathname.get();
                path == "/new"
                    || path.starts_with("/edit/")
                    || path.starts_with("/slides/")
                    || path.ends_with("/edit")
            }
        >
            <aside class="fx-sidebar">
                <div class="fx-menu-title">"Frames"</div>
                <a class="fx-btn fx-btn-primary fx-create" href=create_href>
                    <Icon name="plus" />
                    "Create"
                </a>
                <nav class="fx-nav" aria-label="Main">
                    <NavItem href="/frames" label="Dashboard" />
                    <NavItem href="/frames/templates" label="Templates" under=&["/frames/templates"] />
                    <NavItem href="/frames/yours" label="Your frames" />
                    <NavItem href="/frames/settings" label="Settings" under=&["/frames/brands"] />
                </nav>
                <div class="fx-spacer"></div>
                // TODO: real account details arrive with Nex sign-in.
                <div class="fx-account">
                    <span class="fx-avatar" aria-hidden="true">"U"</span>
                    <span class="fx-account-name">"User"</span>
                </div>
            </aside>
            <div class="fx-main">
                <header class="fx-header">
                    <nav class="fx-crumbs" aria-label="Breadcrumb">
                        {crumbs}
                    </nav>
                </header>
                <main class="fx-content">{children()}</main>
            </div>
        </div>
    }
}
