//! A brand's own page (/frames/brands/{id}). A brand page has Themes,
//! Palette, Fonts, Logos and Templates; a theme opens in the theme editor.

use crate::{
    api::{self, BrandFrame, BrandItem, TemplateItem, ThemeItem},
    dialogs::Modal,
    icons::Icon,
    themes::ThemeEditor,
};
use frames_core::{BrandFonts, DesignFrame, InteractiveFrame, Logo, PaletteColor, BUNDLED_FONTS};
use frames_render::{DesignStill, MediaKinds, Still};
use leptos::{prelude::*, task::spawn_local};
use leptos_router::{
    hooks::{use_navigate, use_params_map, use_query_map},
    NavigateOptions,
};
use serde_json::json;
use uuid::Uuid;

fn frames_word(n: u32) -> String {
    match n {
        0 => "Not used yet".to_string(),
        1 => "Used in 1 frame".to_string(),
        n => format!("Used in {n} frames"),
    }
}

// ---------------------------------------------------------------- Brand page

#[component]
pub fn BrandPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();
    let brand = RwSignal::new(None::<Result<BrandItem, String>>);
    let themes = RwSignal::new(Vec::<ThemeItem>::new());
    let id = Signal::derive(move || {
        params
            .with(|p| p.get("id"))
            .and_then(|i| i.parse::<Uuid>().ok())
    });

    // Reload the brand and its themes (after a save, so version bumps show up).
    let refresh = Callback::new(move |()| {
        let Some(id) = id.get_untracked() else {
            brand.set(Some(Err("There is no brand at this address.".into())));
            return;
        };
        spawn_local(async move {
            if let Ok(list) = api::themes(id).await {
                themes.set(list);
            }
            let b = api::brand(id).await;
            // Only replace on the first load or on error, so editing fields keep their focus.
            let first = brand.with_untracked(|c| !matches!(c, Some(Ok(_))));
            if first || b.is_err() {
                brand.set(Some(b));
            }
        });
    });
    Effect::new(move |_| {
        id.track();
        brand.set(None);
        refresh.run(());
    });

    move || match brand.get() {
        None => view! { <p class="fx-hint" role="status">"Loading brand…"</p> }.into_any(),
        Some(Err(e)) => view! {
            <section class="fx-library">
                <p class="fx-error" role="alert">{e}</p>
                <a class="fx-btn" href="/frames/brands">"Back to brands"</a>
            </section>
        }
        .into_any(),
        Some(Ok(b)) => {
            let theme_param = query
                .with(|q| q.get("theme"))
                .and_then(|t| t.parse::<Uuid>().ok());
            match theme_param.and_then(|t| themes.with(|l| l.iter().find(|x| x.id == t).cloned())) {
                Some(theme) => {
                    // Rebuild the editor only when another theme is opened.
                    let key = theme.id;
                    let brand_for = b.clone();
                    view! {
                        <ThemeEditorHost key brand=brand_for theme refresh />
                    }
                    .into_any()
                }
                None => view! { <BrandSections brand=b themes refresh /> }.into_any(),
            }
        }
    }
}

/// Keeps the theme editor's inputs (a copy of the theme) from being rebuilt by every refresh.
#[component]
fn ThemeEditorHost(
    #[prop(into)] key: Uuid,
    brand: BrandItem,
    theme: ThemeItem,
    refresh: Callback<()>,
) -> impl IntoView {
    let _ = key;
    view! { <ThemeEditor brand theme on_changed=refresh /> }
}

fn new_id() -> Uuid {
    Uuid::new_v4()
}

#[component]
fn BrandSections(
    brand: BrandItem,
    themes: RwSignal<Vec<ThemeItem>>,
    refresh: Callback<()>,
) -> impl IntoView {
    let id = brand.id;
    let name = RwSignal::new(brand.name.clone());
    let tagline = RwSignal::new(brand.tagline.clone());
    let palette = RwSignal::new(brand.palette.clone());
    let logos = RwSignal::new(brand.logos.clone());
    let fonts = RwSignal::new(brand.fonts.clone());
    let status = RwSignal::new("Saved".to_string());
    let error = RwSignal::new(None::<String>);
    let templates = RwSignal::new(Vec::<TemplateItem>::new());
    let reviewing = RwSignal::new(None::<ThemeItem>);
    let logo_busy = RwSignal::new(false);
    let navigate = use_navigate();

    spawn_local(async move {
        let mut all = Vec::new();
        for kind in ["interactive", "design"] {
            if let Ok(list) = api::all_templates(kind).await {
                // Built-ins are read-only, so the brand page lists only saved templates.
                all.extend(
                    list.into_iter()
                        .filter(|t| !t.builtin && t.brand_id == Some(id)),
                );
            }
        }
        templates.set(all);
    });

    // Autosave the identity (name, tagline, palette, fonts, logos) shortly after a change.
    let generation = StoredValue::new(0u32);
    let first = StoredValue::new(true);
    Effect::new(move |_| {
        let body = json!({
            "name": name.get(),
            "tagline": tagline.get(),
            "palette": palette.get(),
            "fonts": fonts.get(),
            "logos": logos.get(),
        });
        if first.get_value() {
            first.set_value(false);
            return;
        }
        if name.with_untracked(|n| n.trim().is_empty()) {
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
                    match api::update_brand(id, &body).await {
                        Ok(_) => {
                            error.set(None);
                            status.set("Saved".into());
                            refresh.run(());
                        }
                        Err(e) => {
                            error.set(Some(e));
                            status.set("Could not save".into());
                        }
                    }
                });
            },
            std::time::Duration::from_millis(800),
        );
    });

    // ---- Themes
    let new_theme = {
        let navigate = navigate.clone();
        move |_| {
            let navigate = navigate.clone();
            spawn_local(async move {
                match api::create_theme(id, "New theme", None).await {
                    Ok(t) => navigate(
                        &format!("/frames/brands/{id}?theme={}", t.id),
                        NavigateOptions::default(),
                    ),
                    Err(e) => error.set(Some(e)),
                }
            });
        }
    };
    let theme_cards = move || {
        themes
            .get()
            .into_iter()
            .map(|t| {
                let r = t.resolved.clone();
                let href = format!("/frames/brands/{id}?theme={}", t.id);
                let font = format!(
                    "font-family:'{}',sans-serif;color:{}",
                    r.heading_font.replace(['\'', '"', ';'], ""),
                    r.text
                );
                let outdated = t.clone();
                view! {
                    <article class="fx-card fx-theme-card">
                        <a class="fx-brand-link" href=href>
                            <span class="fx-theme-shot" style=format!("background:{}", r.background)>
                                <span class="fx-theme-aa" style=font>"Aa"</span>
                                <span class="fx-theme-bar" style=format!("background:{}", r.surface)></span>
                                <span class="fx-theme-dot" style=format!("background:{}", r.accent)></span>
                            </span>
                            <div class="fx-brand-top">
                                <strong>{t.name.clone()}</strong>
                                {t.is_default.then(|| view! { <span class="fx-badge">"Default"</span> })}
                            </div>
                            <p class="fx-hint">{frames_word(t.used_in)}</p>
                        </a>
                        {(outdated.outdated_in > 0)
                            .then(|| {
                                let n = outdated.outdated_in;
                                let t = outdated.clone();
                                view! {
                                    <div class="fx-banner" role="status">
                                        <span>
                                            {format!(
                                                "{n} frame{} use{} an older version of this theme",
                                                if n == 1 { "" } else { "s" },
                                                if n == 1 { "s" } else { "" },
                                            )}
                                        </span>
                                        <crate::ui::Button on:click=move |_| reviewing.set(Some(t.clone()))>
                                            "Review"
                                        </crate::ui::Button>
                                    </div>
                                }
                            })}
                    </article>
                }
            })
            .collect_view()
    };

    // ---- Palette
    let used_by = move |color: Uuid| -> Vec<String> {
        themes.with(|l| {
            l.iter()
                .filter(|t| t.tokens.palette_ids().contains(&color))
                .map(|t| t.name.clone())
                .collect()
        })
    };
    let palette_rows = move || {
        palette
            .get()
            .into_iter()
            .map(|c| {
                let cid = c.id;
                let users = used_by(cid);
                let blocked = !users.is_empty();
                let title = if blocked {
                    format!("Used by {}. Change those themes first.", users.join(", "))
                } else {
                    "Delete this colour".to_string()
                };
                view! {
                    <li class="fx-palette-row">
                        <input
                            class="fx-color"
                            type="color"
                            aria-label=format!("{} colour", c.name)
                            prop:value=c.hex.clone()
                            on:input=move |e| {
                                let v = event_target_value(&e);
                                palette.update(|l| {
                                    if let Some(x) = l.iter_mut().find(|x| x.id == cid) {
                                        x.hex = v;
                                    }
                                })
                            }
                        />
                        <crate::ui::Input class="fx-hex"
                            attr:maxlength="7"
                            attr:aria-label=format!("{} hex code", c.name)
                            prop:value=c.hex.clone()
                            on:change=move |e| {
                                let v = event_target_value(&e);
                                if frames_core::contrast_ratio(&v, "#000000").is_some() {
                                    palette.update(|l| {
                                        if let Some(x) = l.iter_mut().find(|x| x.id == cid) {
                                            x.hex = v;
                                        }
                                    })
                                }
                            } {..} type="text" />
                        <crate::ui::Input
                            attr:aria-label="Colour name"
                            prop:value=c.name.clone()
                            on:change=move |e| {
                                let v = event_target_value(&e);
                                if !v.trim().is_empty() {
                                    palette.update(|l| {
                                        if let Some(x) = l.iter_mut().find(|x| x.id == cid) {
                                            x.name = v.trim().to_string();
                                        }
                                    })
                                }
                            } {..} type="text" />
                        <span class="fx-hint">
                            {if blocked { format!("In use: {}", users.join(", ")) } else { String::new() }}
                        </span>
                        <button
                            type="button"
                            class="fx-icon-btn"
                            aria-label=format!("Delete {}", c.name)
                            title=title
                            disabled=blocked
                            on:click=move |_| palette.update(|l| l.retain(|x| x.id != cid))
                        >
                            <Icon name="trash" />
                        </button>
                    </li>
                }
            })
            .collect_view()
    };

    // ---- Fonts
    let font_select = |label: &'static str,
                       get: fn(&BrandFonts) -> String,
                       put: fn(&mut BrandFonts, String)| {
        view! {
            <crate::ui::Field label=label>
                <crate::ui::Select
                    prop:value=move || fonts.with(get)
                    on:change=move |e| fonts.update(|f| put(f, event_target_value(&e)))
                >
                    {BUNDLED_FONTS.iter().map(|f| view! { <option value=*f>{*f}</option> }).collect_view()}
                </crate::ui::Select>
            </crate::ui::Field>
        }
    };

    // ---- Logos
    let upload_logo = move |e: leptos::ev::Event| {
        let input = event_target::<leptos::web_sys::HtmlInputElement>(&e);
        let Some(file) = input.files().and_then(|f| f.get(0)) else {
            return;
        };
        logo_busy.set(true);
        spawn_local(async move {
            let stem = file
                .name()
                .rsplit_once('.')
                .map_or_else(|| file.name(), |(s, _)| s.to_string());
            match api::upload(&file).await {
                Ok(m) => logos.update(|l| {
                    let mut name = stem.clone();
                    let mut n = 2;
                    while l.iter().any(|x| x.name == name) {
                        name = format!("{stem} {n}");
                        n += 1;
                    }
                    l.push(Logo { name, media: m.id });
                }),
                Err(e) => error.set(Some(e)),
            }
            logo_busy.set(false);
        });
        input.set_value("");
    };
    let logo_rows = move || {
        logos
            .get()
            .into_iter()
            .map(|l| {
                let old = l.name.clone();
                let del = l.name.clone();
                let used = themes.with(|t| t.iter().any(|x| x.tokens.logo == l.name));
                view! {
                    <li class="fx-palette-row">
                        <img class="fx-logo-thumb" src=format!("/media/{}", l.media) alt="" />
                        <crate::ui::Input
                            attr:aria-label="Logo name"
                            prop:value=l.name.clone()
                            on:change=move |e| {
                                let v = event_target_value(&e).trim().to_string();
                                if !v.is_empty() && !logos.with(|l| l.iter().any(|x| x.name == v)) {
                                    logos.update(|l| {
                                        if let Some(x) = l.iter_mut().find(|x| x.name == old) {
                                            x.name = v;
                                        }
                                    })
                                }
                            } {..} type="text" />
                        <button
                            type="button"
                            class="fx-icon-btn"
                            aria-label=format!("Delete logo {}", l.name)
                            title=if used { "A theme uses this logo" } else { "Delete this logo" }
                            disabled=used
                            on:click=move |_| logos.update(|l| l.retain(|x| x.name != del))
                        >
                            <Icon name="trash" />
                        </button>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <section class="fx-brand-sections">
            <a class="fx-link" href="/frames/brands">"← All brands"</a>
            <div class="fx-theme-head">
                <crate::ui::Input class="fx-page-title-input"
                    attr:aria-label="Brand name"
                    prop:value=move || name.get()
                    on:input=move |e| name.set(event_target_value(&e))
                />
                {brand.is_default.then(|| view! { <span class="fx-badge">"Default"</span> })}
                <span class="fx-hint" role="status">{move || status.get()}</span>
            </div>
            <crate::ui::Field label="Tagline (optional)">
                <crate::ui::Input
                    prop:value=move || tagline.get()
                    on:input=move |e| tagline.set(event_target_value(&e)) {..} type="text" />
            </crate::ui::Field>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}

            <h3 class="fx-group-title">"Themes"</h3>
            <div class="fx-brand-grid">
                {theme_cards}
                <button type="button" class="fx-card fx-brand-card fx-brand-new" on:click=new_theme>
                    <Icon name="plus" />
                    <strong>"+ New theme"</strong>
                    <span class="fx-hint">"Starts as a copy of the default theme"</span>
                </button>
            </div>

            <h3 class="fx-group-title">"Palette"</h3>
            <ul class="fx-palette-list">{palette_rows}</ul>
            <crate::ui::Button
                on:click=move |_| {
                    palette.update(|l| {
                        l.push(PaletteColor {
                            id: new_id(),
                            name: format!("Colour {}", l.len() + 1),
                            hex: "#888888".into(),
                        })
                    })
                }
            >
                <Icon name="plus" />
                "Add colour"
            </crate::ui::Button>

            <h3 class="fx-group-title">"Fonts"</h3>
            <div class="fx-form fx-form-grid">
                {font_select("Heading font", |f| f.heading.clone(), |f, v| f.heading = v)}
                {font_select("Body font", |f| f.body.clone(), |f, v| f.body = v)}
            </div>

            <h3 class="fx-group-title">"Logos"</h3>
            <p class="fx-hint">"Upload named versions, such as Full colour or White, and pick one per theme."</p>
            <ul class="fx-palette-list">{logo_rows}</ul>
            <label class="fx-btn">
                <Icon name="plus" />
                {move || if logo_busy.get() { "Uploading…" } else { "Upload logo" }}
                <input class="fx-visually-hidden" type="file" accept="image/*" on:change=upload_logo />
            </label>

            <h3 class="fx-group-title">"Templates"</h3>
            {move || {
                let list = templates.get();
                if list.is_empty() {
                    view! {
                        <p class="fx-hint">
                            "None yet. Save a frame as a template from the editor and keep this brand."
                        </p>
                    }
                        .into_any()
                } else {
                    list.into_iter()
                        .map(|t| {
                            view! {
                                <p>
                                    <a class="fx-link" href=format!("/frames/templates/{}/edit", t.id)>
                                        {t.name}
                                    </a>
                                </p>
                            }
                        })
                        .collect_view()
                        .into_any()
                }
            }}
        </section>
        {move || {
            reviewing
                .get()
                .map(|t| {
                    view! {
                        <ReviewDialog
                            theme=t
                            on_close=Callback::new(move |()| reviewing.set(None))
                            on_done=Callback::new(move |()| {
                                reviewing.set(None);
                                refresh.run(());
                            })
                        />
                    }
                })
        }}
    }
}

// ---------------------------------------------------------------- Review

/// A small drawing of a frame from its gallery preview.
#[component]
fn FrameThumb(frame: BrandFrame) -> impl IntoView {
    if let Ok(f) = serde_json::from_value::<InteractiveFrame>(frame.preview.clone()) {
        return view! { <Still frame=f title=frame.name.clone() kinds=MediaKinds::default() /> }
            .into_any();
    }
    if let Ok(f) = serde_json::from_value::<DesignFrame>(frame.preview.clone()) {
        return view! { <DesignStill frame=f kinds=MediaKinds::default() /> }.into_any();
    }
    view! { <span class="fx-hint">"No preview"</span> }.into_any()
}

/// The frames on an older version of a theme, to update together.
#[component]
pub fn ReviewDialog(
    theme: ThemeItem,
    on_close: Callback<()>,
    on_done: Callback<()>,
) -> impl IntoView {
    let theme_id = theme.id;
    let frames = RwSignal::new(None::<Vec<BrandFrame>>);
    let chosen = RwSignal::new(Vec::<Uuid>::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    spawn_local(async move {
        match api::theme_frames(theme_id).await {
            Ok(list) => {
                let old: Vec<_> = list.into_iter().filter(|f| f.theme_outdated).collect();
                chosen.set(old.iter().map(|f| f.id).collect());
                frames.set(Some(old));
            }
            Err(e) => {
                error.set(Some(e));
                frames.set(Some(Vec::new()));
            }
        }
    });
    let rows = move || {
        frames
            .get()
            .unwrap_or_default()
            .into_iter()
            .map(|f| {
                let fid = f.id;
                let slug = f.slug.clone();
                let (name, w, h) = (f.name.clone(), f.width, f.height);
                view! {
                    <label class="fx-check-row fx-review-row">
                        <input
                            type="checkbox"
                            prop:checked=move || chosen.with(|c| c.contains(&fid))
                            on:change=move |e| {
                                let on = event_target_checked(&e);
                                chosen
                                    .update(|c| {
                                        c.retain(|x| *x != fid);
                                        if on {
                                            c.push(fid);
                                        }
                                    });
                            }
                        />
                        <span class="fx-review-thumb"><FrameThumb frame=f /></span>
                        <span>{name}</span>
                        <small class="fx-hint">{format!("{w} × {h}")}</small>
                        <a class="fx-link" href=format!("/edit/{slug}") target="_blank">
                            "Open"
                        </a>
                    </label>
                }
            })
            .collect_view()
    };
    let update = move |_| {
        let ids = chosen.get_untracked();
        busy.set(true);
        spawn_local(async move {
            match api::apply_theme(theme_id, &ids).await {
                Ok(()) => on_done.run(()),
                Err(e) => {
                    error.set(Some(e));
                    busy.set(false);
                }
            }
        });
    };
    view! {
        <Modal title=format!("Frames on an older version of {}", theme.name) on_close>
            <p class="fx-hint">
                "Updating copies this theme's current look into the frame. Their content stays as it is."
            </p>
            <div class="fx-check-list">{rows}</div>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                <crate::ui::Button on:click=move |_| on_close.run(())>
                    "Cancel"
                </crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary
                    attr:disabled=move || busy.get() || chosen.with(Vec::is_empty)
                    on:click=update
                >
                    {move || format!("Update selected ({})", chosen.with(Vec::len))}
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
