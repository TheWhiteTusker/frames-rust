use frames_core::Theme;
use leptos::prelude::*;

/// Theme values come from the database, so keep only characters a colour or font name needs.
pub(crate) fn css_safe(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || " #.,()%-_".contains(*c))
        .collect()
}

/// The brand's look as CSS variables, for anything that draws frame content.
pub fn theme_vars(t: &Theme) -> String {
    format!(
        "{}{}--label:var(--on-bg-accent);",
        brand_vars(t),
        backgrounds(t)
            .map(|(name, fill)| {
                let words = frames_core::contrast_text(&fill);
                let accent = css_safe(&accent_on(t, &fill));
                format!(
                    "--{name}:{};--on-{name}:{words};--on-{name}-accent:{accent};",
                    css_safe(&fill)
                )
            })
            .join("")
    )
}

/// The brand's accent for words on `fill`, where it can be read there (4.5:1).
pub(crate) fn accent_on(t: &Theme, fill: &str) -> String {
    if frames_core::contrast_ratio(&t.accent, fill).is_some_and(|r| r >= 4.5) {
        t.accent.clone()
    } else {
        frames_core::contrast_text(fill)
    }
}

/// Every fill that has text on it, other than an item's or filter's own colour. Text takes the
/// `--on-` colour of whichever it is on. Words that are marked out (years, step labels) take
/// `--label`: the accent where it reads, else the same `--on-` colour. A rule that sets one of
/// these fills sets `--label` for it too.
fn backgrounds(t: &Theme) -> [(&'static str, String); 6] {
    [
        ("bg", t.background.clone()),
        ("surface", t.surface.clone()),
        ("accent", t.accent.clone()),
        // The single-colour card and marker, and the pale accent behind a year.
        ("card", frames_core::mix(&t.text, &t.background, 0.04)),
        ("marker", frames_core::mix(&t.text, &t.background, 0.08)),
        ("tint", frames_core::mix(&t.accent, &t.background, 0.12)),
    ]
}

fn brand_vars(t: &Theme) -> String {
    format!(
        "--text:{};--muted:{};--accent-text:{};--radius:{}px;--font-heading:'{}',system-ui,sans-serif;--font-body:'{}',system-ui,sans-serif;",
        css_safe(&t.text),
        css_safe(&t.muted),
        // Not the stored value: frames made earlier hold colours that cannot be read.
        frames_core::contrast_text(&t.accent),
        t.radius,
        frames_core::nearest_font(&t.heading_font),
        frames_core::nearest_font(&t.body_font),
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

    let vars = format!(
        "{}{}",
        theme_vars(&theme),
        frames_core::ContentScale::of(width, height).css()
    );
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
        <style>{crate::fonts::CSS}{crate::views::CSS}{crate::timeline::CSS}{crate::styled::CSS}{crate::pan::CSS}{crate::mapview::CSS}{crate::video::CSS}{crate::layer::CSS}{crate::showcase::CSS}{crate::touch::CSS}{crate::cases::CSS}{crate::welcome::CSS}{crate::rich::CSS}</style>
        <div class="stage-outer">
            <div class="stage" style=layout>{children()}</div>
        </div>
    }
}
