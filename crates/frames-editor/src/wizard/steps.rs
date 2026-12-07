//! The step screens: screen size, type, layout, template, extras and name.

use super::{
    presets::{shape_name, GROUPS, PRESETS},
    state::{valid_side, Upload, UploadState, Wizard},
};
use crate::{
    api,
    dialogs::Modal,
    icons::Icon,
    templates::{own_themes, Looks, TemplateGrid, TemplatePlayer},
};
use frames_core::{FrameKind, Interaction, MainType, ShowKind};
use leptos::{ev, prelude::*, task::spawn_local};

/// A big selectable card. `selected` shows as pressed.
#[component]
pub fn Choice(
    #[prop(into)] selected: Signal<bool>,
    on_select: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="fx-choice"
            aria-pressed=move || selected.get().to_string()
            on:click=move |_| on_select.run(())
        >
            {children()}
        </button>
    }
}

// ---------------------------------------------------------------- Screen

/// Marks the "Any screen" choice; it is not one of the presets.
const ANY_SCREEN: usize = usize::MAX;

#[component]
pub fn ScreenStep(w: Wizard) -> impl IntoView {
    let groups = GROUPS
        .iter()
        .map(|group| {
            let cards = PRESETS
                .iter()
                .enumerate()
                .filter(|(_, p)| p.group == *group)
                .map(|(i, p)| {
                    let (width, height) = (p.width, p.height);
                    let ratio = format!(
                        "aspect-ratio:{width}/{height};{}",
                        if width >= height {
                            "width:100%"
                        } else {
                            "height:100%"
                        }
                    );
                    view! {
                        <Choice
                            selected=move || w.preset.get() == Some(i)
                            on_select=Callback::new(move |()| {
                                w.preset.set(Some(i));
                                w.size.set((width, height));
                                w.custom_invalid.set(false);
                            })
                        >
                            <span class="fx-shape-box">
                                <span class="fx-shape" style=ratio></span>
                            </span>
                            <span class="fx-choice-text">
                                <strong>{format!("{width} × {height}")}</strong>
                                <span>{p.name}</span>
                                <small>{p.note}</small>
                            </span>
                        </Choice>
                    }
                })
                .collect_view();
            view! {
                <section class="fx-group">
                    <h3 class="fx-group-title">{*group}</h3>
                    <div class="fx-choice-grid">{cards}</div>
                </section>
            }
        })
        .collect_view();

    // Custom size: only written to the wizard while both sides are valid.
    let (start_w, start_h) = w.size.get_untracked();
    let width_text = RwSignal::new(start_w.to_string());
    let height_text = RwSignal::new(start_h.to_string());
    let apply = move || {
        let parsed = (
            width_text.get_untracked().trim().parse::<u32>(),
            height_text.get_untracked().trim().parse::<u32>(),
        );
        match parsed {
            (Ok(width), Ok(height)) if valid_side(width) && valid_side(height) => {
                w.size.set((width, height));
                w.custom_invalid.set(false);
            }
            _ => w.custom_invalid.set(true),
        }
        w.preset.set(None);
    };
    let side = move |label: &'static str, text: RwSignal<String>| {
        view! {
            <crate::ui::Field label=label>
                <crate::ui::Input
                    attr:inputmode="numeric"
                    attr:min="200"
                    attr:max="7680"
                    attr:aria-invalid=move || w.custom_invalid.get().to_string()
                    prop:value=move || text.get()
                    on:input=move |e| {
                        text.set(event_target_value(&e));
                        apply();
                    } {..} type="number" />
            </crate::ui::Field>
        }
    };

    // For someone who does not know the screen yet.
    let any = view! {
        <section class="fx-group">
            <h3 class="fx-group-title">"Not sure?"</h3>
            <div class="fx-choice-grid">
                <Choice
                    selected=move || w.preset.get() == Some(ANY_SCREEN)
                    on_select=Callback::new(move |()| {
                        w.preset.set(Some(ANY_SCREEN));
                        w.size.set((1920, 1080));
                        w.custom_invalid.set(false);
                    })
                >
                    <span class="fx-shape-box">
                        <span class="fx-shape" style="aspect-ratio:16/9;width:100%"></span>
                    </span>
                    <span class="fx-choice-text">
                        <strong>"Any screen"</strong>
                        <span>"Not sure of the screen size"</span>
                        <small>"Made at 1920 × 1080 and scaled to fit the screen."</small>
                    </span>
                </Choice>
            </div>
        </section>
    };

    view! {
        {any}
        {groups}
        <section class="fx-group fx-custom" class:fx-custom-on=move || w.preset.get().is_none()>
            <h3 class="fx-group-title">"Custom size"</h3>
            <div class="fx-form fx-form-narrow">
                {side("Width (px)", width_text)} {side("Height (px)", height_text)}
            </div>
            <p class=move || if w.custom_invalid.get() { "fx-hint fx-error" } else { "fx-hint" } role="status">
                "Each side can be 200 to 7680 pixels."
            </p>
        </section>
    }
}

// ------------------------------------------------------------------ Type

#[component]
pub fn TypeStep(w: Wizard) -> impl IntoView {
    let pick = move |kind: FrameKind| {
        Callback::new(move |()| {
            if w.kind.get_untracked() != Some(kind) {
                w.kind.set(Some(kind));
                w.main_type.set(None);
                w.template.set(None);
            }
        })
    };
    view! {
        <div class="fx-choice-grid fx-choice-big">
            <Choice selected=move || w.kind.get() == Some(FrameKind::Interactive) on_select=pick(FrameKind::Interactive)>
                <Icon name="interactive" />
                <span class="fx-choice-text">
                    <strong>"Interactive"</strong>
                    <span>"People explore it by touch, remote or auto-play."</span>
                </span>
            </Choice>
            <Choice selected=move || w.kind.get() == Some(FrameKind::Design) on_select=pick(FrameKind::Design)>
                <Icon name="design" />
                <span class="fx-choice-text">
                    <strong>"DIY (Design It Yourself)"</strong>
                    <span>"Free-form pages of text, images, shapes and video, one or many."</span>
                </span>
            </Choice>
        </div>
    }
}

// ------------------------------------------------------------ Main type

#[component]
pub fn MainTypeStep(w: Wizard) -> impl IntoView {
    let pick = move |main: MainType, show: ShowKind| {
        Callback::new(move |()| {
            if w.main_type.get_untracked() != Some(main) || w.show.get_untracked() != show {
                w.show.set(show);
                w.main_type.set(Some(main));
                w.template.set(None);
            }
        })
    };
    let chosen = move |main: MainType, show: ShowKind| {
        move || w.main_type.get() == Some(main) && w.show.get() == show
    };
    view! {
        <div class="fx-choice-grid fx-choice-big">
            <Choice selected=chosen(MainType::Timeline, ShowKind::Products) on_select=pick(MainType::Timeline, ShowKind::Products)>
                <span class="fx-choice-text">
                    <strong>"Timeline"</strong>
                    <span>"Milestones along a scrollable line."</span>
                    <small>"Company history, a founder's life, project phases."</small>
                </span>
            </Choice>
            <Choice selected=chosen(MainType::Showcase, ShowKind::Products) on_select=pick(MainType::Showcase, ShowKind::Products)>
                <span class="fx-choice-text">
                    <strong>"Product showcase"</strong>
                    <span>"A filterable grid of products, projects or people."</span>
                    <small>"Product ranges, projects, team directories."</small>
                </span>
            </Choice>
            <Choice selected=chosen(MainType::Showcase, ShowKind::CaseStudies) on_select=pick(MainType::Showcase, ShowKind::CaseStudies)>
                <span class="fx-choice-text">
                    <strong>"Case studies"</strong>
                    <span>"A wheel of projects, each with its story."</span>
                    <small>"Challenge, approach, solution and results."</small>
                </span>
            </Choice>
            <Choice selected=chosen(MainType::Showcase, ShowKind::Feedback) on_select=pick(MainType::Showcase, ShowKind::Feedback)>
                <span class="fx-choice-text">
                    <strong>"Feedback"</strong>
                    <span>"A moving wall of what people said."</span>
                    <small>"With a QR code to add their own."</small>
                </span>
            </Choice>
            <Choice selected=chosen(MainType::Showcase, ShowKind::Welcome) on_select=pick(MainType::Showcase, ShowKind::Welcome)>
                <span class="fx-choice-text">
                    <strong>"Welcome screens"</strong>
                    <span>"One screen that greets your guests."</span>
                    <small>"Up to six names, with their company."</small>
                </span>
            </Choice>
        </div>
    }
}

// -------------------------------------------------------------- Template

#[component]
pub fn TemplateStep(w: Wizard) -> impl IntoView {
    // The template being looked at larger.
    let large = RwSignal::new(None::<crate::api::TemplateItem>);
    let popup = move || {
        large.get().map(|t| {
            let id = t.id;
            let name = t.name.clone();
            let theme = RwSignal::new(Looks::default());
            let item = t.clone();
            spawn_local(async move {
                let themes = own_themes(std::slice::from_ref(&item)).await;
                theme.try_set(Looks {
                    preview_in: None,
                    themes,
                });
            });
            let close = Callback::new(move |()| large.set(None));
            view! {
                <Modal title=name on_close=close>
                    <button type="button" class="fx-icon-btn fx-modal-x" aria-label="Close" title="Close (Esc)"
                        on:click=move |_| close.run(())>
                        "×"
                    </button>
                    <div class="fx-tpl-preview">
                        {move || {
                            let t = t.clone();
                            let look = theme.with(|l| l.of(&t));
                            view! { <TemplatePlayer item=t theme=look size=w.size.get() /> }
                        }}
                    </div>
                    <div class="fx-actions">
                        <crate::ui::Button kind=crate::ui::Kind::Primary
                            on:click=move |_| {
                                w.template.set(Some(id));
                                close.run(());
                            }>
                            "Use this template"
                        </crate::ui::Button>
                    </div>
                </Modal>
            }
        })
    };
    let grid = move || match w.templates.get() {
        None => view! { <p class="fx-hint" role="status">"Loading templates…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(list)) => {
            if w.main_type.get().is_none() {
                return ().into_any();
            }
            // The same cards as the Templates tab: each in its own brand, at the size chosen so far.
            let looks = RwSignal::new(Looks::default());
            // Only the chosen kind of showcase.
            let mut list = list;
            if w.main_type.get() == Some(MainType::Showcase) {
                let show = w.show.get();
                list.retain(|t| t.show_kind() == show);
            }
            // Your own come first.
            list.sort_by_key(|t| t.builtin);
            let items = list.clone();
            spawn_local(async move {
                let themes = own_themes(&items).await;
                looks.try_set(Looks {
                    preview_in: None,
                    themes,
                });
            });
            view! {
                <TemplateGrid
                    items=list
                    looks
                    size=w.size
                    brands=w.brands
                    selected=w.template
                    on_select=Callback::new(move |id| w.template.set(Some(id)))
                    on_preview=Callback::new(move |t| large.set(Some(t)))
                />
            }
            .into_any()
        }
    };
    view! {
        <p class="fx-hint">"You can add or change templates and attachments later in the editor."</p>
        {grid}
        {popup}
    }
}

// ---------------------------------------------------------------- Extras

fn upload_files(w: Wizard, e: ev::Event) {
    let input = event_target::<leptos::web_sys::HtmlInputElement>(&e);
    let Some(files) = input.files() else { return };
    for i in 0..files.length() {
        let Some(file) = files.get(i) else { continue };
        let key = w.next_upload.get_untracked();
        w.next_upload.set(key + 1);
        w.uploads.update(|list| {
            list.push(Upload {
                key,
                name: file.name(),
                state: UploadState::Sending,
            });
        });
        spawn_local(async move {
            let state = match api::upload(&file).await {
                Ok(m) => UploadState::Done(m.id, m.mime),
                Err(e) => UploadState::Failed(e),
            };
            w.uploads.update(|list| {
                if let Some(u) = list.iter_mut().find(|u| u.key == key) {
                    u.state = state;
                }
            });
        });
    }
    // Let the same file be chosen again later.
    input.set_value("");
}

#[component]
pub fn ExtrasStep(w: Wizard) -> impl IntoView {
    let toggle = Callback::new(move |()| w.extras.update(|x| x.video = !x.video));
    let uploads = move || {
        w.uploads
            .get()
            .into_iter()
            .map(|u| {
                let (status, class) = match &u.state {
                    UploadState::Sending => ("Uploading…".to_string(), "fx-hint"),
                    UploadState::Done(..) => ("In the media library".to_string(), "fx-ok"),
                    UploadState::Failed(e) => (e.clone(), "fx-error"),
                };
                let thumb = match &u.state {
                    UploadState::Done(id, mime) if mime.starts_with("image/") => Some(
                        view! { <img class="fx-upload-thumb" src=frames_render::api_url(&format!("/media/{id}")) alt="" /> },
                    ),
                    _ => None,
                };
                view! {
                    <li class="fx-upload-row">
                        {thumb} <span class="fx-upload-name">{u.name}</span>
                        <span class=class>{status}</span>
                    </li>
                }
            })
            .collect_view()
    };

    view! {
        <div class="fx-choice-grid">
            <Choice selected=move || w.extras.get().video on_select=toggle>
                <span class="fx-choice-text">
                    <strong>"Video"</strong>
                    <span>"Chapters with optional voice-over and captions."</span>
                </span>
            </Choice>
        </div>
        <p class="fx-hint">
            "This only decides which buttons each section shows in the editor. You can switch these on or off later."
        </p>
        <section class="fx-group">
            <h3 class="fx-group-title">"Add images and videos now (optional)"</h3>
            <p class="fx-hint">"They go to your media library, ready to place."</p>
            <label class="fx-btn fx-upload-btn">
                <Icon name="plus" />
                "Choose files"
                <input
                    class="fx-visually-hidden"
                    type="file"
                    multiple=true
                    accept="image/*,video/*"
                    on:change=move |e| upload_files(w, e)
                />
            </label>
            <ul class="fx-uploads">{uploads}</ul>
        </section>
    }
}

// ------------------------------------------------------------------ Name

fn kind_label(kind: Option<FrameKind>) -> &'static str {
    match kind {
        Some(FrameKind::Interactive) => "Interactive",
        Some(FrameKind::Design) => "DIY",
        None => "—",
    }
}

#[component]
pub fn NameStep(w: Wizard) -> impl IntoView {
    let mode = move |m: Interaction, title: &'static str, text: &'static str| {
        view! {
            <Choice
                selected=move || w.interaction.get() == m
                on_select=Callback::new(move |()| w.interaction.set(m))
            >
                <span class="fx-choice-text">
                    <strong>{title}</strong>
                    <span>{text}</span>
                </span>
            </Choice>
        }
    };
    let modes = move || {
        (w.kind.get() == Some(FrameKind::Interactive)).then(|| {
            view! {
                <section class="fx-group">
                    <h3 class="fx-group-title">"How is it used?"</h3>
                    <div class="fx-choice-grid">
                        {mode(Interaction::Touch, "Touch", "Visitors tap, swipe and scroll.")}
                        {mode(Interaction::AutoPlay, "Auto-play", "Nobody touches it; it tours itself and loops.")}
                        {mode(Interaction::Remote, "Remote", "Arrow keys and OK on a TV remote.")}
                    </div>
                </section>
            }
        })
    };
    let summary = move || {
        let (width, height) = w.size.get();
        let mut rows = vec![
            (
                "Screen",
                format!("{width} × {height} · {}", shape_name(width, height)),
            ),
            ("Type", kind_label(w.kind.get()).to_string()),
            ("Brand", {
                let brand = w.brand_item().map(|b| b.name).unwrap_or_default();
                let theme = w.theme_id.get().and_then(|id| {
                    w.themes
                        .with(|l| l.iter().find(|t| t.id == id).map(|t| t.name.clone()))
                });
                match theme {
                    Some(t) if crate::pickers::SHOW_THEMES && w.themes.with(|l| l.len() > 1) => {
                        format!("{brand} · {t}")
                    }
                    _ => brand,
                }
            }),
        ];
        if w.kind.get() == Some(FrameKind::Interactive) {
            rows.push((
                "Layout",
                match w.main_type.get() {
                    Some(MainType::Timeline) => "Timeline",
                    Some(MainType::Showcase) => match w.show.get() {
                        ShowKind::Products => "Product showcase",
                        ShowKind::CaseStudies => "Case studies",
                        ShowKind::Feedback => "Feedback",
                        ShowKind::Welcome => "Welcome screen",
                    },
                    None => "—",
                }
                .to_string(),
            ));
            let x = w.extras.get();
            let on: Vec<&str> = [(x.video, "Video")]
                .into_iter()
                .filter(|(on, _)| *on)
                .map(|(_, n)| n)
                .collect();
            rows.push((
                "Extras",
                if on.is_empty() {
                    "None".into()
                } else {
                    on.join(", ")
                },
            ));
        }
        rows.into_iter()
            .map(|(k, v)| view! { <div class="fx-summary-row"><dt>{k}</dt><dd>{v}</dd></div> })
            .collect_view()
    };

    view! {
        <crate::ui::Field label="Name (optional)">
            <crate::ui::Input
                attr:placeholder="Untitled"
                prop:value=move || w.name.get()
                on:input=move |e| w.name.set(event_target_value(&e)) {..} type="text" />
        </crate::ui::Field>
        {modes}
        <section class="fx-group">
            <h3 class="fx-group-title">"Your choices"</h3>
            <dl class="fx-summary">{summary}</dl>
        </section>
    }
}
