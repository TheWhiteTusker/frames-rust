//! The Frames home page (/frames): Templates, then Your Frames, on one scrolling page.
//!
//! Neither section depends on the Frames sidebar or top bar, so Nex can place them in its own
//! layout. Each loads its own data (side by side) and keeps its choices in the page's address,
//! under its own names, whatever path it is mounted at.

mod frames_grid;
mod templates_section;

pub use frames_grid::FramesGrid;
pub use templates_section::{type_name, TemplatesSection};

use crate::api::{self, BrandGroup};
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{
    components::Redirect,
    hooks::{use_location, use_navigate, use_params_map, use_query_map},
    NavigateOptions,
};

/// Changes some of the address's choices and leaves the others; an empty value removes one.
type SetQuery = Callback<Vec<(&'static str, String)>>;

/// Every choice the two sections keep in the address.
const KEYS: [&str; 8] = ["tpl", "in", "theme", "size", "type", "brand", "shape", "q"];

fn use_set_query() -> SetQuery {
    let navigate = use_navigate();
    let query = use_query_map();
    let path = use_location().pathname;
    Callback::new(move |changes: Vec<(&'static str, String)>| {
        let map = query.get_untracked();
        let mut pairs: Vec<(&str, String)> = KEYS
            .into_iter()
            .filter_map(|k| map.get(k).map(|v| (k, v)))
            .collect();
        for (key, value) in changes {
            pairs.retain(|(k, _)| *k != key);
            pairs.push((key, value));
        }
        let search = pairs
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(k, v)| {
                let v = js_sys::encode_uri_component(v)
                    .as_string()
                    .unwrap_or_default();
                format!("{k}={v}")
            })
            .collect::<Vec<_>>()
            .join("&");
        let mark = if search.is_empty() { "" } else { "?" };
        navigate(
            &format!("{}{mark}{search}", path.get_untracked()),
            NavigateOptions {
                replace: true,
                scroll: false,
                ..Default::default()
            },
        );
    })
}

/// The brands, once, for the pickers.
fn use_brand_groups() -> RwSignal<Vec<BrandGroup>> {
    let groups = RwSignal::new(Vec::<BrandGroup>::new());
    spawn_local(async move {
        if let Ok(list) = api::brand_groups().await {
            groups.set(list);
        }
    });
    groups
}

/// One type's templates, on its own page (/frames/templates/{type}).
#[component]
pub fn TypePage() -> impl IntoView {
    let slug = use_params_map().with_untracked(|p| p.get("type").unwrap_or_default());
    let Some(only) = templates_section::type_of_slug(&slug) else {
        return view! { <Redirect path="/frames" /> }.into_any();
    };
    let groups = use_brand_groups();
    let new_href = RwSignal::new("/new".to_string());
    view! {
        <div class="fx-home">
            <TemplatesSection groups new_href only />
        </div>
    }
    .into_any()
}

#[component]
pub fn HomePage() -> impl IntoView {
    let groups = use_brand_groups();
    // "+ New" starts the wizard with what is chosen for the templates.
    let new_href = RwSignal::new("/new".to_string());
    view! {
        <div class="fx-home">
            <crate::tabs::PageActions new_href />
            <TemplatesSection groups new_href />
            <FramesGrid groups />
        </div>
    }
}
