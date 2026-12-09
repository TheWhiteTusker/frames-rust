//! A brand's own page (/frames/brands/{id}): the brand's one look (colours, fonts, logo) and its
//! templates. Themes are hidden for now (see `pickers::SHOW_THEMES`).

use crate::{
    api::{self, BrandFrame, BrandItem, TemplateItem, ThemeItem},
    autosave,
    dialogs::Modal,
    icons::Icon,
    pickers::SHOW_THEMES,
    themes::{ColorPick, ThemeEditor},
};
use frames_core::{
    contrast_ratio, BrandFonts, ColorRef, DesignFrame, InteractiveFrame, Logo, PaletteColor,
    ThemeDef, BUNDLED_FONTS,
};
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
                .and_then(|t| t.parse::<Uuid>().ok())
                .filter(|_| SHOW_THEMES);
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

type Role = (
    &'static str,
    fn(&ThemeDef) -> &ColorRef,
    fn(&mut ThemeDef, ColorRef),
);

/// The parts of a look that take a colour.
const ROLES: [Role; 5] = [
    ("Background", |d| &d.background, |d, c| d.background = c),
    ("Surface", |d| &d.surface, |d, c| d.surface = c),
    ("Text", |d| &d.text, |d, c| d.text = c),
    ("Quiet text", |d| &d.muted, |d, c| d.muted = c),
    ("Accent", |d| &d.accent, |d, c| d.accent = c),
];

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
    // A page reopened before its last save arrived starts from what was typed.
    let key = format!("brand:{id}");
    let waiting = autosave::unsaved(&key)
        .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
        .unwrap_or_default();
    fn newer<T: serde::de::DeserializeOwned>(
        waiting: &serde_json::Value,
        field: &str,
        saved: T,
    ) -> T {
        waiting
            .get(field)
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or(saved)
    }
    let name = RwSignal::new(newer(&waiting, "name", brand.name.clone()));
    let tagline = RwSignal::new(newer(&waiting, "tagline", brand.tagline.clone()));
    let palette = RwSignal::new(newer(&waiting, "palette", brand.palette.clone()));
    let logos = RwSignal::new(newer(&waiting, "logos", brand.logos.clone()));
    let fonts = RwSignal::new(newer(&waiting, "fonts", brand.fonts.clone()));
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

    // The brand's one look: which colours play which part, and which logo frames show.
    let default_look = themes.with_untracked(|l| {
        l.iter()
            .find(|t| t.is_default)
            .map(|t| (t.id, t.tokens.clone()))
    });
    let look_id = default_look.as_ref().map(|(id, _)| *id);
    let look_key = look_id.map(|t| format!("theme:{t}"));
    let look = RwSignal::new(default_look.map(|(_, tokens)| {
        let waiting = look_key
            .as_deref()
            .and_then(autosave::unsaved)
            .and_then(|b| serde_json::from_str::<serde_json::Value>(&b).ok())
            .unwrap_or_default();
        newer(&waiting, "tokens", tokens)
    }));

    // Autosave, through the outbox, so leaving the page never loses a change.
    let report = move |s: autosave::Status| {
        let (text, said) = match s {
            autosave::Status::Waiting | autosave::Status::Saving => ("Saving…", None),
            autosave::Status::Saved => {
                // So a "frames use the older look" note shows up.
                refresh.try_run(());
                ("Saved", None)
            }
            autosave::Status::Failed(e) => ("Could not save", Some(e)),
        };
        let _ = status.try_set(text.to_string());
        let _ = error.try_set(said);
    };
    autosave::watch(&key, report);
    autosave::send(&key);
    if let Some(look_key) = &look_key {
        autosave::watch(look_key, report);
        autosave::send(look_key);
    }
    let leaving = (key.clone(), look_key.clone());
    on_cleanup(move || {
        autosave::leave(&leaving.0);
        if let Some(look_key) = &leaving.1 {
            autosave::leave(look_key);
        }
    });

    let first = StoredValue::new(true);
    let identity_key = key.clone();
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
            autosave::cancel(&identity_key);
            return;
        }
        autosave::edit(
            &identity_key,
            &format!("/api/brands/{id}"),
            body.to_string(),
        );
    });
    let first_look = StoredValue::new(true);
    Effect::new(move |_| {
        let tokens = look.get();
        if first_look.get_value() {
            first_look.set_value(false);
            return;
        }
        let (Some(tokens), Some(theme), Some(look_key)) = (tokens, look_id, &look_key) else {
            return;
        };
        // A colour just added to the palette must reach the server before the look that uses it.
        autosave::send(&key);
        autosave::edit(
            look_key,
            &format!("/api/themes/{theme}"),
            json!({ "tokens": tokens }).to_string(),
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
        let mut users: Vec<String> = Vec::new();
        look.with(|l| {
            if let Some(d) = l {
                users.extend(
                    ROLES
                        .iter()
                        .filter(|(_, get, _)| get(d).palette_id() == Some(color))
                        .map(|(label, _, _)| label.to_lowercase()),
                );
            }
        });
        users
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
                    format!("Used for {}. Pick another colour there first.", users.join(", "))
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
                            {if blocked { format!("Used for {}", users.join(", ")) } else { String::new() }}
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

    // ---- The look
    let brand_now = {
        let brand = brand.clone();
        Signal::derive(move || {
            let mut b = brand.clone();
            b.palette = palette.get();
            b.logos = logos.get();
            b.fonts = fonts.get();
            b
        })
    };
    let role_picks = ROLES
        .iter()
        .map(|&(label, get, put)| {
            view! {
                <ColorPick
                    label
                    brand=brand_now
                    value=Signal::derive(move || {
                        look.with(|d| d.as_ref().map(|d| get(d).clone()))
                            .unwrap_or_else(|| ColorRef::Custom("#888888".into()))
                    })
                    on_change=Callback::new(move |c: ColorRef| {
                        look.update(|d| d.iter_mut().for_each(|d| put(d, c.clone())))
                    })
                />
            }
        })
        .collect_view();
    let contrast = move || {
        let r = look.get()?.resolve(&brand_now.get().core());
        let pairs = [
            ("Text on the background", &r.text, &r.background),
            ("Text on the surface", &r.text, &r.surface),
        ];
        let notes = pairs
            .into_iter()
            .filter_map(|(what, a, b)| {
                let c = contrast_ratio(a, b).filter(|c| *c < 4.5)?;
                Some(view! {
                    <p class="fx-error">{format!("{what} is hard to read ({c:.1}:1; aim for 4.5:1).")}</p>
                })
            })
            .collect_view();
        Some(notes)
    };
    let logo_pick = move || {
        look.with(Option::is_some).then(|| {
            view! {
                <crate::ui::Field label="Logo shown on frames">
                    <crate::ui::Select
                        prop:value=move || {
                            logos.track();
                            look.with(|d| d.as_ref().map(|d| d.logo.clone()).unwrap_or_default())
                        }
                        on:change=move |e| {
                            let v = event_target_value(&e);
                            look.update(|d| d.iter_mut().for_each(|d| d.logo = v.clone()));
                        }
                    >
                        <option value="">"No logo"</option>
                        {move || {
                            let now = look
                                .with_untracked(|d| d.as_ref().map(|d| d.logo.clone()).unwrap_or_default());
                            logos
                                .get()
                                .into_iter()
                                .map(|l| {
                                    let on = l.name == now;
                                    view! { <option value=l.name.clone() selected=on>{l.name.clone()}</option> }
                                })
                                .collect_view()
                        }}
                    </crate::ui::Select>
                </crate::ui::Field>
            }
        })
    };

    // ---- Fonts
    let font_select = |label: &'static str,
                       get: fn(&BrandFonts) -> String,
                       put: fn(&mut BrandFonts, String)| {
        view! {
            <crate::ui::Field label=label>
                <crate::ui::Select
                    attr:style=move || fonts.with(|f| crate::ui::typeface(&get(f)))
                    prop:value=move || fonts.with(get)
                    on:change=move |e| fonts.update(|f| put(f, event_target_value(&e)))
                >
                    {BUNDLED_FONTS
                        .iter()
                        .map(|f| {
                            view! { <option value=*f style=crate::ui::typeface(f)>{*f}</option> }
                        })
                        .collect_view()}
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
                    // The first logo is the one frames show.
                    if l.is_empty() {
                        look.update(|d| d.iter_mut().for_each(|d| d.logo = name.clone()));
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
                let used = look.with(|d| d.as_ref().is_some_and(|d| d.logo == l.name));
                view! {
                    <li class="fx-palette-row">
                        <img class="fx-logo-thumb" src=frames_render::api_url(&format!("/media/{}", l.media)) alt="" />
                        <crate::ui::Input
                            attr:aria-label="Logo name"
                            prop:value=l.name.clone()
                            on:change=move |e| {
                                let v = event_target_value(&e).trim().to_string();
                                if !v.is_empty() && !logos.with(|l| l.iter().any(|x| x.name == v)) {
                                    // The look names its logo, so it follows a rename.
                                    if look.with_untracked(|d| d.as_ref().is_some_and(|d| d.logo == old)) {
                                        look.update(|d| d.iter_mut().for_each(|d| d.logo = v.clone()));
                                    }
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
                            title=if used { "Frames show this logo. Choose another one below first." } else { "Delete this logo" }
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

            {move || {
                themes
                    .with(|l| l.iter().find(|t| t.is_default && t.outdated_in > 0).cloned())
                    .filter(|_| !SHOW_THEMES)
                    .map(|t| {
                        let n = t.outdated_in;
                        view! {
                            <div class="fx-banner" role="status">
                                <span>
                                    {format!(
                                        "{n} frame{} still {} the brand's older look",
                                        if n == 1 { "" } else { "s" },
                                        if n == 1 { "has" } else { "have" },
                                    )}
                                </span>
                                <crate::ui::Button on:click=move |_| reviewing.set(Some(t.clone()))>
                                    "Review"
                                </crate::ui::Button>
                            </div>
                        }
                    })
            }}

            {SHOW_THEMES
                .then(|| {
                    view! {
                        <h3 class="fx-group-title">"Themes"</h3>
                        <div class="fx-brand-grid">
                            {theme_cards}
                            <button type="button" class="fx-card fx-brand-card fx-brand-new" on:click=new_theme>
                                <strong>"+ New theme"</strong>
                                <span class="fx-hint">"Starts as a copy of the default theme"</span>
                            </button>
                        </div>
                    }
                })}

            <h3 class="fx-group-title">"Colours"</h3>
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

            <h3 class="fx-group-title">"Where the colours go"</h3>
            <div class="fx-form fx-form-grid">{role_picks}</div>
            {contrast}

            <h3 class="fx-group-title">"Fonts"</h3>
            <div class="fx-form fx-form-grid">
                {font_select("Heading font", |f| f.heading.clone(), |f, v| f.heading = v)}
                {font_select("Body font", |f| f.body.clone(), |f, v| f.body = v)}
            </div>

            <h3 class="fx-group-title">"Logos"</h3>
            <p class="fx-hint">"Upload named versions, such as Full colour or White, and choose the one frames show."</p>
            <ul class="fx-palette-list">{logo_rows}</ul>
            <label class="fx-btn">
                <Icon name="plus" />
                {move || if logo_busy.get() { "Uploading…" } else { "Upload logo" }}
                <input class="fx-visually-hidden" type="file" accept="image/*" on:change=upload_logo />
            </label>
            {logo_pick}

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
        <Modal title="Frames with the older look" on_close>
            <p class="fx-hint">
                "Updating copies the brand's current look into the frame. Their content stays as it is."
            </p>
            <div class="fx-check-list">{rows}</div>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "Cancel"
                </crate::ui::Button>
                <crate::ui::Button kind=crate::ui::Kind::Primary attr:data-confirm=""
                    attr:disabled=move || busy.get() || chosen.with(Vec::is_empty)
                    on:click=update
                >
                    {move || format!("Update selected ({})", chosen.with(Vec::len))}
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
