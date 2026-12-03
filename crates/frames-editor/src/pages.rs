//! Pages that are placeholders until their phase.

use leptos::prelude::*;

#[component]
fn Placeholder(
    #[prop(into)] title: String,
    #[prop(into)] text: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <section class="fx-placeholder">
            <h1>{title}</h1>
            <p>{move || text.get()}</p>
            {children()}
        </section>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <Placeholder title="Page not found" text="There is nothing at this address.">
            <a class="fx-btn" href="/frames">"Back to frames"</a>
        </Placeholder>
    }
}

/// `/c/{company}/frames/...` was an earlier address: go to the same page without the company.
#[component]
pub fn OldCompanyAddress() -> impl IntoView {
    let location = leptos_router::hooks::use_location();
    // Read once: the redirect changes the address, and reacting to that would redirect again.
    let path = location.pathname.get_untracked();
    let rest = path
        .strip_prefix("/c/")
        .and_then(|r| r.split_once('/'))
        .map_or("/frames".to_string(), |(_, rest)| format!("/{rest}"));
    let search = location.search.get_untracked();
    let to = match search.trim_start_matches('?') {
        "" => rest,
        query => format!("{rest}?{query}"),
    };
    view! { <leptos_router::components::Redirect path=to /> }
}
