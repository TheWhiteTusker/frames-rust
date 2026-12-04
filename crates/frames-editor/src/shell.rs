//! The app shell: sidebar, header with breadcrumb, and the area the pages render into. It is only a
//! frame around the pages; the pages themselves (see `pages` and `gallery`) don't depend on it, so
//! Nex can mount them inside its own shell.

use crate::icons::Icon;
use leptos::prelude::*;
use leptos_router::hooks::use_location;

/// (label, link) pairs for the breadcrumb; the last has no link.
fn breadcrumb(path: &str) -> Vec<(String, Option<&'static str>)> {
    let mut crumbs = vec![("Dashboard".to_string(), None)];
    let mut parts = path.trim_matches('/').split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    match (first, second) {
        ("frames", "") => {
            crumbs.push(("Frames".into(), Some("/frames")));
            crumbs.push(("Your frames".into(), None));
        }
        ("frames", "templates") => {
            crumbs.push(("Frames".into(), Some("/frames")));
            crumbs.push(("Templates".into(), None));
        }
        ("frames", "brands") => {
            crumbs.push(("Frames".into(), Some("/frames")));
            // On one brand's page the same word leads back to the list.
            let list = parts.next().map(|_| "/frames/brands");
            crumbs.push(("Brands".into(), list));
        }
        ("frames", "media") => {
            crumbs.push(("Frames".into(), Some("/frames")));
            crumbs.push(("Media".into(), None));
        }
        ("new", _) => {
            crumbs.push(("Frames".into(), Some("/frames")));
            crumbs.push(("New".into(), None));
        }
        ("edit", slug) => {
            crumbs.push(("Frames".into(), Some("/frames")));
            crumbs.push((slug.to_string(), None));
        }
        _ => crumbs.push(("Frames".into(), None)),
    }
    crumbs
}

/// "Frames" and the three pages under it. Open by default; the chevron closes it.
#[component]
fn FramesGroup() -> impl IntoView {
    let open = RwSignal::new(true);
    let location = use_location();
    let at = move |prefix: &str| {
        let path = location.pathname.get();
        path == prefix || path.starts_with(&format!("{prefix}/"))
    };
    let sub =
        move |href: &'static str, icon: &'static str, label: &'static str, active: Signal<bool>| {
            view! {
                <a
                    class="fx-nav-item fx-nav-sub"
                    href=href
                    aria-current=move || active.get().then_some("page")
                    title=label
                >
                    <Icon name=icon />
                    <span class="fx-label">{label}</span>
                </a>
            }
        };
    view! {
        <div class="fx-nav-group">
            <a class="fx-nav-item" href="/frames" title="Frames">
                <Icon name="frames" />
                <span class="fx-label">"Frames"</span>
            </a>
            <button
                type="button"
                class="fx-icon-btn fx-nav-toggle"
                class:closed=move || !open.get()
                aria-label=move || if open.get() { "Close Frames" } else { "Open Frames" }
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name="chevron-right" />
            </button>
        </div>
        <Show when=move || open.get()>
            {sub("/frames/templates", "pages", "Templates", Signal::derive(move || at("/frames/templates")))}
            {sub("/frames/brands", "brands", "Brands", Signal::derive(move || at("/frames/brands")))}
            {sub(
                "/frames",
                "frames",
                "Your frames",
                Signal::derive(move || location.pathname.get() == "/frames" || at("/new") || at("/edit")),
            )}
        </Show>
    }
}

/// The way back from the editor, in its own top bar: the frame's name follows it.
#[component]
pub fn EditorCrumbs(template: bool) -> impl IntoView {
    let (href, label) = if template {
        ("/frames/templates", "Templates")
    } else {
        ("/frames", "Your frames")
    };
    view! {
        <nav class="fx-crumbs fx-crumbs-editor" aria-label="Breadcrumb">
            <span>"Dashboard"</span>
            <Icon name="chevron-right" />
            <a href="/frames">"Frames"</a>
            <Icon name="chevron-right" />
            <a href=href>{label}</a>
            <Icon name="chevron-right" />
        </nav>
    }
}

#[component]
pub fn Shell(children: Children) -> impl IntoView {
    let collapsed = RwSignal::new(false);
    let location = use_location();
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
            class:fx-collapsed=move || collapsed.get()
            class:fx-bare=move || {
                let path = location.pathname.get();
                path.starts_with("/edit/") || path.ends_with("/edit")
            }
        >
            <aside class="fx-sidebar">
                // TODO: replace the wordmark with the real logo.
                <a class="fx-logo" href="/frames" aria-label="Frames">
                    <span class="fx-logo-mark">"●"</span>
                    <span class="fx-label">"frames"</span>
                </a>
                <div class="fx-nav-label">"Navigation"</div>
                <nav class="fx-nav" aria-label="Main">
                    <FramesGroup />
                </nav>
                <div class="fx-spacer"></div>
                // TODO: real account details arrive with Nex sign-in.
                <button class="fx-account" title="Account">
                    <span class="fx-avatar">"FU"</span>
                    <span class="fx-account-text">
                        <span class="fx-account-name">"Frames user"</span>
                        <span class="fx-account-email">"you@example.com"</span>
                    </span>
                    <span class="fx-chevron">
                        <Icon name="chevron-updown" />
                    </span>
                </button>
            </aside>
            <div class="fx-main">
                <header class="fx-header">
                    <button
                        class="fx-icon-btn"
                        aria-label=move || {
                            if collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                        }
                        aria-expanded=move || (!collapsed.get()).to_string()
                        on:click=move |_| collapsed.update(|c| *c = !*c)
                    >
                        <Icon name="panel" />
                    </button>
                    <span class="fx-divider"></span>
                    <nav class="fx-crumbs" aria-label="Breadcrumb">
                        {crumbs}
                    </nav>
                </header>
                <main class="fx-content">{children()}</main>
            </div>
        </div>
    }
}
