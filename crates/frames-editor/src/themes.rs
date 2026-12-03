//! The theme editor: a form on the left (saved by itself), the look on a timeline and a showcase
//! on the right. It opens from a theme card on the brand page.

use crate::{
    api::{self, BrandItem, ThemeItem},
    icons::Icon,
    wizard::preview::themed,
};
use frames_core::{
    contrast_ratio, ColorRef, MainType, ThemeDef, TypePreset, TypeScale, TypeStep, BUNDLED_FONTS,
};
use frames_render::{MediaKinds, Still};
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{hooks::use_navigate, NavigateOptions};
use serde_json::json;
use uuid::Uuid;

const SIZES: [(&str, u32, u32); 3] = [
    ("Landscape 1920 × 1080", 1920, 1080),
    ("Portrait 1080 × 1920", 1080, 1920),
    ("Square 1080 × 1080", 1080, 1080),
];

/// Picks a colour for a role: one of the brand's palette colours, or a custom hex.
#[component]
fn ColorPick(
    label: &'static str,
    brand: Signal<BrandItem>,
    value: Signal<ColorRef>,
    on_change: Callback<ColorRef>,
) -> impl IntoView {
    let shown = move || {
        let b = brand.get();
        value.get().resolve(&b.core(), "#888888")
    };
    let choice = move || match value.get() {
        ColorRef::Palette(id) => id.to_string(),
        ColorRef::Custom(_) => "custom".to_string(),
    };
    let on_select = move |e| {
        let v = event_target_value(&e);
        if v == "custom" {
            on_change.run(ColorRef::Custom(shown()));
        } else if let Ok(id) = v.parse::<Uuid>() {
            on_change.run(ColorRef::Palette(id));
        }
    };
    view! {
        <div class="fx-field fx-color-pick">
            <span class="fx-label-text">{label}</span>
            <div class="fx-color-row">
                <span class="fx-swatch-chip" style=move || format!("background:{}", shown())></span>
                <crate::ui::Select attr:aria-label=label prop:value=choice on:change=on_select>
                    {move || {
                        brand
                            .get()
                            .palette
                            .into_iter()
                            .map(|c| view! { <option value=c.id.to_string()>{c.name}</option> })
                            .collect_view()
                    }}
                    <option value="custom">"Custom…"</option>
                </crate::ui::Select>
                {move || {
                    matches!(value.get(), ColorRef::Custom(_))
                        .then(|| {
                            view! {
                                <input
                                    class="fx-color"
                                    type="color"
                                    aria-label=format!("{label} custom colour")
                                    prop:value=shown
                                    on:input=move |e| on_change.run(ColorRef::Custom(event_target_value(&e)))
                                />
                            }
                        })
                }}
            </div>
        </div>
    }
}

fn weights() -> impl IntoView {
    [400u16, 500, 600, 700, 800]
        .into_iter()
        .map(|w| view! { <option value=w.to_string()>{w.to_string()}</option> })
        .collect_view()
}

#[component]
pub fn ThemeEditor(brand: BrandItem, theme: ThemeItem, on_changed: Callback<()>) -> impl IntoView {
    let brand_sig = Signal::derive({
        let brand = brand.clone();
        move || brand.clone()
    });
    let brand_id = brand.id;
    let id = theme.id;
    let def = RwSignal::new(theme.tokens.clone());
    let name = RwSignal::new(theme.name.clone());
    let is_default = RwSignal::new(theme.is_default);
    let renaming = RwSignal::new(false);
    let menu = RwSignal::new(false);
    let status = RwSignal::new("Saved".to_string());
    let error = RwSignal::new(None::<String>);
    let size = RwSignal::new(0usize);
    let navigate = use_navigate();

    let resolved = {
        let brand = brand.clone();
        Signal::derive(move || def.with(|d| d.resolve(&brand.core())))
    };

    // Autosave: a change starts a short timer; the last change in a burst is the one sent.
    let generation = StoredValue::new(0u32);
    let first = StoredValue::new(true);
    Effect::new(move |_| {
        let tokens = def.get();
        if first.get_value() {
            first.set_value(false);
            return;
        }
        status.set("Saving…".into());
        generation.update_value(|g| *g += 1);
        let mine = generation.get_value();
        set_timeout(
            move || {
                if generation.get_value() != mine {
                    return;
                }
                spawn_local(async move {
                    match api::update_theme(id, &json!({ "tokens": tokens })).await {
                        Ok(_) => {
                            error.set(None);
                            status.set("Saved".into());
                            on_changed.run(());
                        }
                        Err(e) => {
                            error.set(Some(e));
                            status.set("Could not save".into());
                        }
                    }
                });
            },
            std::time::Duration::from_millis(700),
        );
    });

    let set = move |f: fn(&mut ThemeDef, ColorRef)| {
        Callback::new(move |c: ColorRef| def.update(|d| f(d, c)))
    };
    let role = move |label: &'static str,
                     get: fn(&ThemeDef) -> ColorRef,
                     put: fn(&mut ThemeDef, ColorRef)| {
        view! {
            <ColorPick
                label
                brand=brand_sig
                value=Signal::derive(move || def.with(get))
                on_change=set(put)
            />
        }
    };

    let contrast = move || {
        let r = resolved.get();
        let mut notes = Vec::new();
        if let Some(c) = contrast_ratio(&r.text, &r.background) {
            if c < 4.5 {
                notes.push(format!("Text on background has a contrast of {c:.1}:1 (4.5:1 or more is easier to read)."));
            }
        }
        if let Some(c) = contrast_ratio(&r.accent_text, &r.accent) {
            if c < 4.5 {
                notes.push(format!("Accent text on accent has a contrast of {c:.1}:1 (4.5:1 or more is easier to read)."));
            }
        }
        notes
    };

    let font_options = move |current: String, brand_font: String| {
        let mut options = vec![view! {
            <option value="" selected=current.is_empty()>{format!("Brand font ({brand_font})")}</option>
        }
        .into_any()];
        options.extend(
            BUNDLED_FONTS.iter().map(|f| {
                view! { <option value=*f selected=current == *f>{*f}</option> }.into_any()
            }),
        );
        options.into_iter().collect_view()
    };
    let heading_font = {
        let brand_font = brand.fonts.heading.clone();
        move || font_options(def.with(|d| d.heading_font.clone()), brand_font.clone())
    };
    let body_font = {
        let brand_font = brand.fonts.body.clone();
        move || font_options(def.with(|d| d.body_font.clone()), brand_font.clone())
    };

    let preset_value = move || {
        match def.with(|d| d.type_scale.preset) {
            TypePreset::Compact => "compact",
            TypePreset::Standard => "standard",
            TypePreset::Large => "large",
            TypePreset::Custom => "custom",
        }
        .to_string()
    };
    let on_preset = move |e| {
        let preset = match event_target_value(&e).as_str() {
            "compact" => TypePreset::Compact,
            "large" => TypePreset::Large,
            "custom" => TypePreset::Custom,
            _ => TypePreset::Standard,
        };
        def.update(|d| {
            if preset == TypePreset::Custom {
                d.type_scale.preset = TypePreset::Custom;
            } else {
                d.type_scale = TypeScale::preset(preset);
            }
        });
    };
    let step_row = move |label: &'static str,
                         get: fn(&TypeScale) -> TypeStep,
                         put: fn(&mut TypeScale, TypeStep)| {
        view! {
            <div class="fx-type-row">
                <span class="fx-label-text">{label}</span>
                <crate::ui::Input
                    attr:min="8"
                    attr:max="400"
                    attr:aria-label=format!("{label} size")
                    prop:value=move || def.with(|d| get(&d.type_scale).size).to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<f64>() {
                            def.update(|d| {
                                let mut s = get(&d.type_scale);
                                s.size = v;
                                put(&mut d.type_scale, s);
                            });
                        }
                    } {..} type="number" />
                <crate::ui::Input
                    attr:min="0.8"
                    attr:max="2.5"
                    attr:step="0.05"
                    attr:aria-label=format!("{label} line height")
                    prop:value=move || def.with(|d| get(&d.type_scale).line).to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<f64>() {
                            def.update(|d| {
                                let mut s = get(&d.type_scale);
                                s.line = v;
                                put(&mut d.type_scale, s);
                            });
                        }
                    } {..} type="number" />
            </div>
        }
    };

    let number = move |label: &'static str,
                       min: u32,
                       max: u32,
                       get: fn(&ThemeDef) -> u32,
                       put: fn(&mut ThemeDef, u32)| {
        view! {
            <label class="fx-field">
                <span class="fx-label-text">{move || format!("{label} ({} px)", def.with(get))}</span>
                <input
                    type="range"
                    min=min.to_string()
                    max=max.to_string()
                    prop:value=move || def.with(get).to_string()
                    on:input=move |e| {
                        if let Ok(v) = event_target_value(&e).parse::<u32>() {
                            def.update(|d| put(d, v));
                        }
                    }
                />
            </label>
        }
    };

    let logos = brand.logos.clone();
    let rename = move || {
        let n = name.get_untracked();
        renaming.set(false);
        if n.trim().is_empty() {
            return;
        }
        spawn_local(async move {
            match api::update_theme(id, &json!({ "name": n })).await {
                Ok(_) => on_changed.run(()),
                Err(e) => error.set(Some(e)),
            }
        });
    };
    let back_href = format!("/frames/brands/{brand_id}");
    let go_back = {
        let navigate = navigate.clone();
        let back_href = back_href.clone();
        move || navigate(&back_href, NavigateOptions::default())
    };
    let act = {
        let go_back = go_back.clone();
        let navigate = navigate.clone();
        move |action: &'static str| {
            menu.set(false);
            let go_back = go_back.clone();
            let navigate = navigate.clone();
            match action {
                "rename" => renaming.set(true),
                "default" => spawn_local(async move {
                    match api::set_default_theme(id).await {
                        Ok(()) => {
                            is_default.set(true);
                            on_changed.run(());
                        }
                        Err(e) => error.set(Some(e)),
                    }
                }),
                "duplicate" => spawn_local(async move {
                    match api::duplicate_theme(id).await {
                        Ok(t) => navigate(
                            &format!("/frames/brands/{brand_id}?theme={}", t.id),
                            NavigateOptions::default(),
                        ),
                        Err(e) => error.set(Some(e)),
                    }
                }),
                _ => spawn_local(async move {
                    match api::delete_theme(id).await {
                        Ok(()) => go_back(),
                        Err(e) => error.set(Some(e)),
                    }
                }),
            }
        }
    };
    let (act_rename, act_default, act_dup, act_delete) =
        (act.clone(), act.clone(), act.clone(), act);

    let timeline = move || {
        let (_, w, h) = SIZES[size.get()];
        let frame = themed(None, MainType::Timeline, w, h, resolved.get());
        view! { <Still frame title="Timeline" kinds=MediaKinds::default() /> }
    };
    let showcase = move || {
        let (_, w, h) = SIZES[size.get()];
        let frame = themed(None, MainType::Showcase, w, h, resolved.get());
        view! { <Still frame title="Showcase" kinds=MediaKinds::default() /> }
    };

    view! {
        <section class="fx-brand-page fx-theme-editor">
            <div class="fx-brand-left">
                <a class="fx-link" href=back_href>"← Back to brand"</a>
                <div class="fx-theme-head">
                    {move || {
                        if renaming.get() {
                            view! {
                                <crate::ui::Input
                                    attr:aria-label="Theme name"
                                    prop:value=move || name.get()
                                    on:input=move |e| name.set(event_target_value(&e))
                                    on:blur=move |_| rename()
                                    on:keydown={
                                                    move |e| {
                                            if e.key() == "Enter" {
                                                rename();
                                            }
                                        }
                                    }
                                />
                            }
                                .into_any()
                        } else {
                            view! { <h2 class="fx-page-title">{move || name.get()}</h2> }.into_any()
                        }
                    }}
                    {move || is_default.get().then(|| view! { <span class="fx-badge">"Default"</span> })}
                    <div class="fx-menu-wrap">
                        <button
                            type="button"
                            class="fx-icon-btn"
                            aria-label="More actions for this theme"
                            aria-haspopup="menu"
                            on:click=move |_| menu.update(|m| *m = !*m)
                        >
                            <Icon name="more" />
                        </button>
                        {move || {
                            let (a, b, c, d) = (act_rename.clone(), act_default.clone(), act_dup.clone(), act_delete.clone());
                            menu.get()
                                .then(|| {
                                    view! {
                                        <crate::ui::Menu on_close=Callback::new(move |()| menu.set(false))>
                                            <button type="button" role="menuitem" on:click=move |_| a("rename")>"Rename"</button>
                                            <button type="button" role="menuitem" on:click=move |_| c("duplicate")>"Duplicate"</button>
                                            {(!is_default.get())
                                                .then(|| view! {
                                                    <button type="button" role="menuitem" on:click=move |_| b("default")>
                                                        "Set as default"
                                                    </button>
                                                })}
                                            <button type="button" role="menuitem" class="fx-danger" on:click=move |_| d("delete")>
                                                "Delete"
                                            </button>
                                        </crate::ui::Menu>
                                    }
                                })
                        }}
                    </div>
                </div>
                <p class="fx-hint" role="status">{move || status.get()}</p>
                {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
                {move || {
                    contrast()
                        .into_iter()
                        .map(|n| view! { <p class="fx-warning" role="note">{n}</p> })
                        .collect_view()
                }}

                <h4 class="fx-props-sub">"Colours"</h4>
                <div class="fx-color-grid">
                    {role("Background", |d| d.background.clone(), |d, c| d.background = c)}
                    {role("Surface", |d| d.surface.clone(), |d, c| d.surface = c)}
                    {role("Text", |d| d.text.clone(), |d, c| d.text = c)}
                    {role("Muted text", |d| d.muted.clone(), |d, c| d.muted = c)}
                    {role("Accent", |d| d.accent.clone(), |d, c| d.accent = c)}
                    {role("Text on accent", |d| d.accent_text.clone(), |d, c| d.accent_text = c)}
                </div>
                <h4 class="fx-props-sub">"Colour sequence"</h4>
                <p class="fx-hint">"Used for consecutive timeline items and chart series. Empty follows the accent."</p>
                {move || {
                    let n = def.with(|d| d.sequence.len());
                    (0..n)
                        .map(|i| {
                            view! {
                                <div class="fx-seq-row">
                                    <ColorPick
                                        label="Step"
                                        brand=brand_sig
                                        value=Signal::derive(move || {
                                            def.with(|d| d.sequence.get(i).cloned().unwrap_or(ColorRef::Custom("#888888".into())))
                                        })
                                        on_change=Callback::new(move |c| {
                                            def.update(|d| {
                                                if let Some(slot) = d.sequence.get_mut(i) {
                                                    *slot = c;
                                                }
                                            })
                                        })
                                    />
                                    <button
                                        type="button"
                                        class="fx-icon-btn"
                                        aria-label=format!("Remove colour {}", i + 1)
                                        on:click=move |_| def.update(|d| { d.sequence.remove(i); })
                                    >
                                        <Icon name="trash" />
                                    </button>
                                </div>
                            }
                        })
                        .collect_view()
                }}
                <crate::ui::Button
                    on:click=move |_| {
                        let next = brand_sig
                            .get_untracked()
                            .palette
                            .first()
                            .map(|c| ColorRef::Palette(c.id))
                            .unwrap_or(ColorRef::Custom("#888888".into()));
                        def.update(|d| d.sequence.push(next));
                    }
                >
                    <Icon name="plus" />
                    "Add colour"
                </crate::ui::Button>

                <h4 class="fx-props-sub">"Fonts"</h4>
                <div class="fx-form fx-form-grid">
                    <crate::ui::Field label="Heading font">
                        <crate::ui::Select on:change=move |e| def.update(|d| d.heading_font = event_target_value(&e))>
                            {heading_font}
                        </crate::ui::Select>
                    </crate::ui::Field>
                    <crate::ui::Field label="Heading weight">
                        <crate::ui::Select
                            prop:value=move || def.with(|d| d.heading_weight).to_string()
                            on:change=move |e| def.update(|d| d.heading_weight = event_target_value(&e).parse().unwrap_or(700))
                        >
                            {weights()}
                        </crate::ui::Select>
                    </crate::ui::Field>
                    <crate::ui::Field label="Body font">
                        <crate::ui::Select on:change=move |e| def.update(|d| d.body_font = event_target_value(&e))>
                            {body_font}
                        </crate::ui::Select>
                    </crate::ui::Field>
                    <crate::ui::Field label="Body weight">
                        <crate::ui::Select
                            prop:value=move || def.with(|d| d.body_weight).to_string()
                            on:change=move |e| def.update(|d| d.body_weight = event_target_value(&e).parse().unwrap_or(400))
                        >
                            {weights()}
                        </crate::ui::Select>
                    </crate::ui::Field>
                </div>

                <h4 class="fx-props-sub">"Text sizes"</h4>
                <crate::ui::Field label="Size preset">
                    <crate::ui::Select prop:value=preset_value on:change=on_preset>
                        <option value="compact">"Compact"</option>
                        <option value="standard">"Standard"</option>
                        <option value="large">"Large"</option>
                        <option value="custom">"Advanced"</option>
                    </crate::ui::Select>
                </crate::ui::Field>
                {move || {
                    (def.with(|d| d.type_scale.preset) == TypePreset::Custom)
                        .then(|| {
                            view! {
                                <p class="fx-hint">"Sizes in px at a 1080 px tall frame, and line height as a multiple of the size."</p>
                                <div class="fx-type-grid">
                                    {step_row("Display", |s| s.display, |s, v| s.display = v)}
                                    {step_row("Heading", |s| s.heading, |s, v| s.heading = v)}
                                    {step_row("Subheading", |s| s.subheading, |s, v| s.subheading = v)}
                                    {step_row("Body", |s| s.body, |s, v| s.body = v)}
                                    {step_row("Caption", |s| s.caption, |s, v| s.caption = v)}
                                </div>
                            }
                        })
                }}

                <h4 class="fx-props-sub">"Shape and spacing"</h4>
                <div class="fx-form fx-form-grid">
                    {number("Corner radius", 0, 48, |d| d.radius, |d, v| d.radius = v)}
                    {number("Spacing unit", 2, 32, |d| d.spacing, |d, v| d.spacing = v)}
                    {number("Border width", 0, 8, |d| d.border_width, |d, v| d.border_width = v)}
                    <crate::ui::Field label="Logo version">
                        <crate::ui::Select
                            prop:value=move || def.with(|d| d.logo.clone())
                            on:change=move |e| def.update(|d| d.logo = event_target_value(&e))
                        >
                            <option value="">"No logo"</option>
                            {logos
                                .iter()
                                .map(|l| view! { <option value=l.name.clone()>{l.name.clone()}</option> })
                                .collect_view()}
                        </crate::ui::Select>
                    </crate::ui::Field>
                </div>
            </div>
            <aside class="fx-brand-preview" aria-label="Preview">
                <crate::ui::Field label="Preview size">
                    <crate::ui::Select on:change=move |e| size.set(event_target_value(&e).parse().unwrap_or(0))>
                        {SIZES
                            .iter()
                            .enumerate()
                            .map(|(i, (label, _, _))| view! { <option value=i.to_string()>{*label}</option> })
                            .collect_view()}
                    </crate::ui::Select>
                </crate::ui::Field>
                <h4 class="fx-props-sub">"Timeline"</h4>
                <div class="fx-brand-still" style=move || { let (_, w, h) = SIZES[size.get()]; format!("aspect-ratio:{w}/{h};width:{}%;margin-inline:auto", if h > w { 40 } else if h == w { 60 } else { 100 }) }>{timeline}</div>
                <h4 class="fx-props-sub">"Showcase"</h4>
                <div class="fx-brand-still" style=move || { let (_, w, h) = SIZES[size.get()]; format!("aspect-ratio:{w}/{h};width:{}%;margin-inline:auto", if h > w { 40 } else if h == w { 60 } else { 100 }) }>{showcase}</div>
            </aside>
        </section>
    }
}
