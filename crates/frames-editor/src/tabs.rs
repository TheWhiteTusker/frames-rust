//! The tab row at the top of Templates, Brands and Your frames. Brands is reached by its button. The tab is the address, so a
//! refresh or a shared link lands on the same tab. "+ New" always starts the wizard.

use crate::icons::Icon;
use leptos::prelude::*;

#[component]
pub fn FramesTabs(
    /// `templates`, `brands` or `frames`.
    active: &'static str,
    /// Where "+ New" goes: the wizard, with whatever the tab's filters can prefill.
    #[prop(optional, into)]
    new_href: Option<Signal<String>>,
    /// On the Brands page the button adds a company instead.
    #[prop(optional, into)]
    new_company: Option<Callback<()>>,
) -> impl IntoView {
    let tab = move |id: &'static str, label: &'static str, href: &'static str| {
        view! {
            <a
                class="fx-tab"
                href=href
                role="tab"
                aria-selected=(active == id).to_string()
                aria-current=(active == id).then_some("page")
            >
                {label}
            </a>
        }
    };
    view! {
        <div class="fx-tabs-row">
            <nav class="fx-tabs" role="tablist" aria-label="Frames">
                {tab("templates", "Templates", "/frames/templates")}
                {tab("frames", "Your frames", "/frames")}
            </nav>
            {match (new_company, new_href) {
                (Some(add), _) => {
                    view! {
                        <crate::ui::Button kind=crate::ui::Kind::Primary class="fx-new" on:click=move |_| add.run(())>
                            <Icon name="plus" />
                            "New company"
                        </crate::ui::Button>
                    }
                        .into_any()
                }
                (None, href) => {
                    view! {
                        <span class="fx-tabs-actions">
                            <a class="fx-btn fx-btn-primary" href="/frames/brands">"Brands"</a>
                            <a class="fx-btn fx-btn-primary fx-new" href=move || href.map(|h| h.get()).unwrap_or_default()>
                                <Icon name="plus" />
                                "New"
                            </a>
                        </span>
                    }
                        .into_any()
                }
            }}
        </div>
    }
}

/// The wizard's address with the brand and size a tab has chosen as defaults.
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
