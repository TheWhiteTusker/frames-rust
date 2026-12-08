//! The Brands heading on Settings, and the wizard's address.

use crate::icons::Icon;
use leptos::prelude::*;

#[component]
pub fn PageActions(#[prop(into)] new_company: Callback<()>) -> impl IntoView {
    view! {
        <div class="fx-page-actions">
            <h2 class="fx-home-title fx-page-title">"Brands"</h2>
            <crate::ui::Button kind=crate::ui::Kind::Primary on:click=move |_| new_company.run(())>
                <Icon name="plus" />
                "New company"
            </crate::ui::Button>
        </div>
    }
}

/// The wizard's address with the brand and size a page has chosen as defaults.
pub fn new_url(kind: &str, brand: Option<uuid::Uuid>, size: Option<(u32, u32)>) -> String {
    let mut parts = Vec::new();
    if kind == "design" {
        parts.push("type=design".to_string());
    }
    if let Some(brand) = brand {
        parts.push(format!("brand={brand}"));
    }
    if let Some((w, h)) = size {
        parts.push(format!("size={w}x{h}"));
    }
    if parts.is_empty() {
        "/new".to_string()
    } else {
        format!("/new?{}", parts.join("&"))
    }
}
