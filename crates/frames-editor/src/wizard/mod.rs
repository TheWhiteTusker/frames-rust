//! The creation wizard at `/new`: a full page with a progress bar, a Back button on every step and
//! a live preview beside the choices.

pub mod brand;
pub mod color;
pub mod presets;
pub mod preview;
mod state;
mod steps;

use crate::api;
use brand::BrandStep;
use frames_core::FrameKind;
use leptos::{html, prelude::*, task::spawn_local};
use leptos_router::hooks::{use_navigate, use_query_map};
use presets::PRESETS;
use preview::Preview;
use serde_json::json;
use state::{last_brand, remember_brand, steps_for, watch_templates, Step, UploadState, Wizard};
use steps::{ExtrasStep, MainTypeStep, NameStep, ScreenStep, TemplateStep, TypeStep};

fn step_title(step: Step) -> &'static str {
    match step {
        Step::Screen => "What screen is it for?",
        Step::Type => "What are you making?",
        Step::Brand => "Which brand?",
        Step::MainType => "Which layout?",
        Step::Template => "Pick a template",
        Step::Extras => "Add extras",
        Step::Name => "Name it and choose how it is used",
    }
}

#[component]
pub fn WizardPage() -> impl IntoView {
    let query = use_query_map();
    let navigate = use_navigate();
    let kind = match query.with_untracked(|q| q.get("type")).as_deref() {
        Some("interactive") => Some(FrameKind::Interactive),
        Some("design") => Some(FrameKind::Design),
        _ => None,
    };
    // With DIY hidden there is only one type, so it is already chosen.
    let kind = if crate::pickers::SHOW_DIY {
        kind
    } else {
        Some(FrameKind::Interactive)
    };
    let w = Wizard::new(kind);
    watch_templates(w);

    // The Templates and Brands tabs hand over the brand and size they were looking at.
    let wanted_brand = query
        .with_untracked(|q| q.get("brand"))
        .and_then(|b| b.parse::<uuid::Uuid>().ok());
    // The Dashboard hands over a template: its layout and the template itself start chosen.
    if let Some(id) = query
        .with_untracked(|q| q.get("template"))
        .and_then(|t| t.parse::<uuid::Uuid>().ok())
    {
        // Set now, so the first list of templates already includes a saved one.
        w.brand.set(wanted_brand);
        spawn_local(async move {
            if let Ok(item) = api::template(id).await {
                w.show.set(item.show_kind());
                w.template.set(Some(id));
                w.main_type.set(crate::templates::main_of(&item));
            }
        });
    }
    if let Some((width, height)) = query
        .with_untracked(|q| q.get("size"))
        .and_then(|s| {
            s.split_once('x')
                .map(|(a, b)| (a.to_string(), b.to_string()))
        })
        .and_then(|(a, b)| Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?)))
    {
        w.size.set((width, height));
        w.preset.set(
            PRESETS
                .iter()
                .position(|p| p.width == width && p.height == height),
        );
    }
    // The address says the size that is chosen, so a reload or a copied link keeps it.
    Effect::new(move |_| {
        let (width, height) = w.size.get();
        let Some(window) = leptos::web_sys::window() else {
            return;
        };
        let location = window.location();
        let (Ok(path), Ok(search), Ok(history)) =
            (location.pathname(), location.search(), window.history())
        else {
            return;
        };
        let mut parts: Vec<String> = search
            .trim_start_matches('?')
            .split('&')
            .filter(|p| !p.is_empty() && !p.starts_with("size="))
            .map(str::to_string)
            .collect();
        parts.push(format!("size={width}x{height}"));
        let url = format!("{path}?{}", parts.join("&"));
        let state = history.state().unwrap_or_default();
        let _ = history.replace_state_with_url(&state, "", Some(&url));
    });
    spawn_local(async move {
        match api::brand_groups().await {
            Ok(groups) => {
                let list: Vec<_> = groups.iter().flat_map(|g| g.brands.clone()).collect();
                let has = |id: &uuid::Uuid| list.iter().any(|b| b.id == *id);
                // The brand asked for, else the last one used, else the first company's default.
                let last = last_brand();
                let pick = wanted_brand.filter(has).or_else(|| {
                    last.as_deref()
                        .and_then(|l| l.parse::<uuid::Uuid>().ok())
                        .filter(has)
                });
                let none_last = wanted_brand.is_none() && last.as_deref() == Some("none");
                let fallback = groups
                    .iter()
                    .find_map(|g| g.brands.iter().find(|b| b.is_default).map(|b| b.id));
                w.brands.set(list);
                w.groups.set(groups);
                match pick {
                    Some(id) => w.choose_brand(id),
                    None if none_last => w.choose_no_brand(),
                    None => {
                        if let Some(id) = fallback {
                            w.choose_brand(id);
                        }
                    }
                }
            }
            Err(e) => w.brands_error.set(Some(e)),
        }
    });

    let index = RwSignal::new(0usize);
    let steps = Memo::new(move |_| steps_for(w.kind.get(), w.blank.get()));
    let current = move || {
        let list = steps.get();
        list[index.get().min(list.len() - 1)]
    };

    // Move focus to the step heading when the step changes.
    let heading = NodeRef::<html::H2>::new();
    Effect::new(move |_| {
        index.track();
        if let Some(h) = heading.get() {
            let _ = h.focus();
        }
    });

    let creating = RwSignal::new(false);
    let create_error = RwSignal::new(None::<String>);

    let can_next = move || match current() {
        Step::Screen => !w.custom_invalid.get(),
        Step::Type => w.kind.get().is_some(),
        Step::Brand => true,
        Step::MainType => w.main_type.get().is_some(),
        Step::Template => w.template.get().is_some(),
        Step::Extras => true,
        Step::Name => !creating.get(),
    };
    let is_last = move || index.get() + 1 >= steps.get().len();

    let back_nav = navigate.clone();
    let back = move |_| {
        if index.get_untracked() == 0 {
            back_nav("/frames", Default::default());
        } else {
            index.update(|i| *i -= 1);
        }
    };

    let create = move || {
        let (width, height) = w.size.get_untracked();
        let interactive = w.kind.get_untracked() == Some(FrameKind::Interactive);
        let body = json!({
            "name": w.name.get_untracked().trim(),
            "kind": w.kind.get_untracked().map(FrameKind::as_str),
            "main_type": w.main_type.get_untracked().filter(|_| interactive),
            "brand_id": w.brand.get_untracked(),
            "theme_id": w.theme_id.get_untracked(),
            "no_brand": w.brand.get_untracked().is_none(),
            "width": width,
            "height": height,
            "interaction": w.interaction.get_untracked(),
            "template_id": w.template.get_untracked().filter(|_| interactive && !w.blank.get_untracked()),
            "blank": interactive && w.blank.get_untracked(),
            "extras": w.extras.get_untracked(),
        });
        creating.set(true);
        create_error.set(None);
        let navigate = navigate.clone();
        spawn_local(async move {
            match api::create_frame(&body).await {
                Ok(slug) => {
                    remember_brand(w.brand.get_untracked());
                    navigate(&format!("/edit/{slug}"), Default::default())
                }
                Err(e) => {
                    create_error.set(Some(e));
                    creating.set(false);
                }
            }
        });
    };
    let next = move |_| {
        if !can_next() {
            return;
        }
        if is_last() {
            create();
        } else {
            index.update(|i| *i += 1);
        }
    };

    let uploading = move || {
        w.uploads
            .with(|l| l.iter().any(|u| matches!(u.state, UploadState::Sending)))
    };

    let body = move || match current() {
        Step::Screen => view! { <ScreenStep w /> }.into_any(),
        Step::Type => view! { <TypeStep w /> }.into_any(),
        Step::Brand => view! { <BrandStep w /> }.into_any(),
        Step::MainType => view! { <MainTypeStep w /> }.into_any(),
        Step::Template => view! { <TemplateStep w /> }.into_any(),
        Step::Extras => view! { <ExtrasStep w /> }.into_any(),
        Step::Name => view! { <NameStep w /> }.into_any(),
    };

    let progress = move || {
        let total = steps.get().len();
        (index.get() + 1) * 100 / total
    };

    view! {
        <section class="fx-wizard"
            on:keydown=move |e: leptos::ev::KeyboardEvent| {
                use leptos::wasm_bindgen::JsCast;
                if e.key() != "Enter" {
                    return;
                }
                let field = e
                    .target()
                    .and_then(|t| t.dyn_into::<leptos::web_sys::HtmlInputElement>().ok())
                    .filter(|i| matches!(i.type_().as_str(), "text" | "number" | "search"))
                    .filter(|i| i.closest(".fx-modal").ok().flatten().is_none());
                if field.is_none() {
                    return;
                }
                e.prevent_default();
                // The Next button itself, so a step that is not ready stays put.
                let next = document()
                    .query_selector(".fx-wiz-footer .fx-btn-primary")
                    .ok()
                    .flatten()
                    .and_then(|b| b.dyn_into::<leptos::web_sys::HtmlElement>().ok());
                if let Some(button) = next {
                    button.click();
                }
            }
        >
            // Back at the top left, Next at the top right.
            <div class="fx-wiz-footer">
                <crate::ui::Button on:click=back>
                    "Back"
                </crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    attr:disabled=move || !can_next() || (is_last() && uploading())
                    on:click=next
                >
                    {move || {
                        if is_last() {
                            if creating.get() { "Creating…" } else { "Create frame" }
                        } else {
                            "Next"
                        }
                    }}
                </crate::ui::Button>
            </div>
            {move || create_error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div
                class="fx-progress"
                role="progressbar"
                aria-label="Progress"
                aria-valuemin="1"
                aria-valuemax=move || steps.get().len().to_string()
                aria-valuenow=move || (index.get() + 1).to_string()
                aria-valuetext=move || {
                    format!(
                        "Step {} of {}: {}",
                        index.get() + 1,
                        steps.get().len(),
                        current().label(),
                    )
                }
            >
                <div class="fx-progress-fill" style=move || format!("width:{}%", progress())></div>
            </div>
            <p class="fx-step-count">
                {move || format!("Step {} of {} · {}", index.get() + 1, steps.get().len(), current().label())}
            </p>
            <div class="fx-wiz-layout">
                <div class="fx-wiz-main">
                    <h2 class="fx-wiz-title" tabindex="-1" node_ref=heading>
                        {move || step_title(current())}
                    </h2>
                    <div class="fx-wiz-body">{body}</div>
                </div>
                <Preview w opens=Signal::derive(move || current() == Step::Template) />
            </div>
        </section>
    }
}
