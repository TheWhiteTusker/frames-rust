//! The Brand step: no brand, or one of the brands grouped under their company, then the brand's
//! themes. The last brand used is preselected.

use super::{state::Wizard, steps::Choice};
use leptos::prelude::*;

fn swatch(bg: String, accent: String) -> impl IntoView {
    view! {
        <span class="fx-swatch" style=format!("background:{bg}")>
            <span class="fx-swatch-dot" style=format!("background:{accent}")></span>
        </span>
    }
}

#[component]
pub fn BrandStep(w: Wizard) -> impl IntoView {
    let groups = move || {
        w.groups
            .get()
            .into_iter()
            .map(|g| {
                let cards = g
                    .brands
                    .into_iter()
                    .map(|b| {
                        let id = b.id;
                        let (bg, accent) = (b.hex(0), b.hex(4));
                        view! {
                            <Choice
                                selected=move || w.brand.get() == Some(id)
                                on_select=Callback::new(move |()| w.choose_brand(id))
                            >
                                {swatch(bg, accent)}
                                {b
                                    .logo_media()
                                    .map(|m| view! { <img class="fx-logo-thumb" src=frames_render::api_url(&format!("/media/{m}")) alt="" /> })}
                                <span class="fx-choice-text">
                                    <strong>{b.name.clone()}</strong>
                                    <small>
                                        {if b.is_default { "Default brand".to_string() } else { b.tagline.clone() }}
                                    </small>
                                </span>
                            </Choice>
                        }
                    })
                    .collect_view();
                let company = g.company.name;
                let label = company.clone();
                view! {
                    <section class="fx-brand-group" aria-label=label>
                        <h3 class="fx-props-sub">{company}</h3>
                        <div class="fx-choice-grid">{cards}</div>
                    </section>
                }
            })
            .collect_view()
    };

    let themes = move || {
        let list = w.themes.get();
        // A brand with one theme needs no choice.
        (crate::pickers::SHOW_THEMES && list.len() > 1).then(|| {
            view! {
                <h3 class="fx-props-sub">"Theme"</h3>
                <div class="fx-theme-row" role="group" aria-label="Theme">
                    {list
                        .into_iter()
                        .map(|t| {
                            let id = t.id;
                            let r = t.resolved.clone();
                            let font = format!(
                                "font-family:'{}',sans-serif;color:{}",
                                r.heading_font.replace(['\'', '"', ';'], ""),
                                r.text
                            );
                            view! {
                                <button
                                    type="button"
                                    class="fx-theme-thumb"
                                    aria-pressed=move || (w.theme_id.get() == Some(id)).to_string()
                                    on:click=move |_| w.theme_id.set(Some(id))
                                >
                                    <span class="fx-theme-shot" style=format!("background:{}", r.background)>
                                        <span class="fx-theme-aa" style=font>"Aa"</span>
                                        <span class="fx-theme-bar" style=format!("background:{}", r.surface)></span>
                                        <span class="fx-theme-dot" style=format!("background:{}", r.accent)></span>
                                    </span>
                                    <span class="fx-theme-name">
                                        {t.name.clone()}
                                        {t.is_default.then_some(" · default")}
                                    </span>
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            }
        })
    };

    view! {
        {move || w.brands_error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
        <div class="fx-choice-grid">
            <Choice
                selected=move || w.brand.get().is_none()
                on_select=Callback::new(move |()| w.choose_no_brand())
            >
                {swatch("transparent".into(), "transparent".into())}
                <span class="fx-choice-text">
                    <strong>"No brand"</strong>
                    <small>"Plain default colours"</small>
                </span>
            </Choice>
        </div>
        {groups}
        {themes}
        <p class="fx-hint">
            <a class="fx-link" href="/frames/brands" target="_blank" rel="noopener">"Manage brands"</a>
        </p>
    }
}
