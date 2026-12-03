use frames_core::Theme;
use leptos::prelude::*;

/// Theme values come from the database, so keep only characters a colour or font name needs.
pub(crate) fn css_safe(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || " #.,()%-_".contains(*c))
        .collect()
}

pub(crate) fn theme_vars(t: &Theme) -> String {
    format!(
        "--bg:{};--surface:{};--text:{};--muted:{};--accent:{};--accent-text:{};--radius:{}px;\
         --on-accent:{};--font-heading:'{}',system-ui,sans-serif;--font-body:'{}',system-ui,sans-serif;",
        css_safe(&t.background),
        css_safe(&t.surface),
        css_safe(&t.text),
        css_safe(&t.muted),
        css_safe(&t.accent),
        css_safe(&t.accent_text),
        t.radius,
        frames_core::contrast_text(&t.accent),
        css_safe(&t.heading_font),
        css_safe(&t.body_font),
    )
}

fn viewport() -> (f64, f64) {
    let read = |v: Result<leptos::wasm_bindgen::JsValue, leptos::wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(1920.0)
    };
    match leptos::web_sys::window() {
        Some(w) => (read(w.inner_width()), read(w.inner_height())),
        None => (1920.0, 1080.0),
    }
}

/// The fixed design surface (width x height), scaled to fit whatever screen it is shown on.
#[component]
pub fn Stage(width: u32, height: u32, theme: Theme, children: Children) -> impl IntoView {
    let size = RwSignal::new(viewport());
    window_event_listener(leptos::ev::resize, move |_| size.set(viewport()));

    let vars = theme_vars(&theme);
    let layout = move || {
        let (vw, vh) = size.get();
        let scale = (vw / f64::from(width)).min(vh / f64::from(height));
        let left = (vw - f64::from(width) * scale) / 2.0;
        let top = (vh - f64::from(height) * scale) / 2.0;
        format!(
            "width:{width}px;height:{height}px;left:{left}px;top:{top}px;transform:scale({scale});{vars}"
        )
    };

    view! {
        <style>{crate::views::CSS}{crate::timeline::CSS}{crate::styled::CSS}{crate::pan::CSS}{crate::mapview::CSS}</style>
        <div class="stage-outer">
            <div class="stage" style=layout>{children()}</div>
        </div>
    }
}
