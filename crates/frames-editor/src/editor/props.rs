//! The right pane (the properties of the one selected part) and the contents of the rail panels.

use super::{
    fields::{Accept, Check, ColorInput, MediaField, MediaPicker, Num, Pick, Text},
    model,
    pad::{Join, PointPad},
    state::{Editor, Sel},
};
use crate::icons::Icon;
use frames_core::{
    Attachment, Fact, Filter, Interaction, MainView, MapMode, MediaRef, Pin, Point, Region,
    ShowKind, WelcomeDesign, DESCRIPTION_MAX, TITLE_MAX,
};
use leptos::prelude::*;
use uuid::Uuid;

#[component]
pub fn Props(ed: Editor) -> impl IntoView {
    // Rebuilt only when the selection changes; the fields inside read the frame reactively.
    let sel = Memo::new(move |_| ed.valid_sel());
    // A free-hand item: only a touchpoint has anything to say here.
    let free = Memo::new(move |_| ed.layer.get());
    // The large look at one attachment, kept here so it stays while the selection moves along.
    let viewing = RwSignal::new(None::<Uuid>);
    provide_context(Preview(viewing));
    let viewer = move || {
        viewing.get().map(|id| {
            let place = Signal::derive(move || match ed.valid_sel() {
                Sel::Media(at, i) if at == id => Some(i),
                Sel::Attach(at, n) if at == id => ed.read_detail(id, |d| d.media.len() + n),
                _ => None,
            });
            let go = Callback::new(move |i: usize| ed.select(attachment_at(ed, id, i)));
            view! {
                <Viewer ed id open=place go on_close=Callback::new(move |()| viewing.set(None)) />
            }
        })
    };
    let panel = move || match (free.get(), sel.get()) {
        (Some(id), _) => view! {
            <h2 class="fx-props-title">"Touchpoint"</h2>
            <div class="fx-layer-settings">{super::toolbar::touch_settings(ed, id)}</div>
        }
        .into_any(),
        (None, Sel::Media(id, i)) => view! { <MediaProps ed id i /> }.into_any(),
        (None, Sel::Attach(id, n)) => view! { <AttachProps ed id n /> }.into_any(),
        (None, Sel::Item(id)) => view! { <SectionProps ed id /> }.into_any(),
        (None, Sel::Main) => view! { <QrProps ed /> }.into_any(),
        (None, Sel::Welcome) => ().into_any(),
    };
    view! { {panel} {viewer} }
}

/// Which section's attachment is being looked at large.
#[derive(Clone, Copy)]
struct Preview(RwSignal<Option<Uuid>>);

/// The selection for place `i` of a section's attachments row: pictures first, then the others.
fn attachment_at(ed: Editor, id: Uuid, i: usize) -> Sel {
    let media = ed.read_detail(id, |d| d.media.len()).unwrap_or(0);
    if i < media {
        Sel::Media(id, i)
    } else {
        Sel::Attach(id, i - media)
    }
}

/// Moves a picture to another place in the row; the selected one stays selected.
pub(super) fn move_picture(ed: Editor, id: Uuid, from: usize, to: usize) {
    let sel = ed.sel_now();
    ed.edit_detail("", id, |d| model::move_media(d, from, to));
    if let Sel::Media(at, i) = sel {
        if at == id {
            let now = if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            };
            ed.select(Sel::Media(id, now));
        }
    }
}

/// The selected photo, video or map: its title, description, voice-over and map.
#[component]
fn MediaProps(ed: Editor, id: Uuid, i: usize) -> impl IntoView {
    let kind = thumb(ed, id, i);
    let (video, map) = match kind {
        Some(Thumb::Media { video, map, .. }) => (video, map),
        _ => (false, false),
    };
    let name = if map {
        "Map"
    } else if video {
        "Video"
    } else {
        "Picture"
    };
    let voice = video.then(|| {
        view! {
            <MediaField
                kinds=ed.kinds
                label="Voice-over (optional)"
                accept=Accept::Audio
                remove_label="Remove voice-over"
                value=Signal::derive(move || {
                    ed.read_detail(id, |d| d.media.get(i).and_then(|m| m.voice_over)).flatten()
                })
                on_set=Callback::new(move |v: Option<Uuid>| {
                    ed.edit_detail("", id, |d| {
                        if let Some(m) = d.media.get_mut(i) {
                            m.voice_over = v;
                        }
                    })
                })
            />
        }
    });
    let mapping = RwSignal::new(false);
    let edit_map = map.then(|| {
        view! {
            <crate::ui::Button on:click=move |_| mapping.set(true)>"Edit map"</crate::ui::Button>
        }
    });
    view! {
        <h2 class="fx-props-title">{name}</h2>
        <div class="fx-list-row">
            {words_fields(ed, id, i)}
            {voice}
            {edit_map}
        </div>
        {move || {
            mapping
                .get()
                .then(|| {
                    view! {
                        <SectionMap ed item=id at=Some(i) on_close=Callback::new(move |()| mapping.set(false)) />
                    }
                })
        }}
    }
}

/// A section's own screen with nothing picked: what it has attached, and its key facts.
#[component]
fn SectionProps(ed: Editor, id: Uuid) -> impl IntoView {
    let facts = ed.frame.with_untracked(|f| {
        f.showcase.kind == ShowKind::Products && !matches!(f.main, MainView::Timeline { .. })
    });
    view! {
        <h3 class="fx-props-sub">"Attachments"</h3>
        <Pictures ed id />
        {facts.then(|| view! { <SectionExtras ed id /> })}
    }
}

/// Where the feedback wall's QR code leads.
#[component]
fn QrProps(ed: Editor) -> impl IntoView {
    let link = Signal::derive(move || ed.frame.with(|f| f.wall.link.clone()));
    view! {
        <h2 class="fx-props-title">"QR code"</h2>
        <div class="fx-props-group">
            <Text
                label="Form link"
                value=link
                on_set=Callback::new(move |v: String| ed.edit("qr_link", |f| f.wall.link = v))
            />
            {move || {
                link.with(|l| l.trim().is_empty())
                    .then(|| view! { <p class="fx-hint">"Placeholder: add your form link"</p> })
            }}
        </div>
    }
}

fn parse_point(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().map(|v| v.clamp(0.0, 100.0))
}

// ------------------------------------------------------------------ Look

#[component]
pub fn BrandPanel(ed: Editor) -> impl IntoView {
    let colour = move |label: &'static str,
                       get: fn(&frames_core::Theme) -> &String,
                       set: fn(&mut frames_core::Theme, String)| {
        view! {
            <ColorInput
                label
                value=Signal::derive(move || ed.frame.with(|f| get(&f.theme).clone()))
                on_set=Callback::new(move |v: String| ed.edit(label, |f| set(&mut f.theme, v)))
            />
        }
    };
    let fonts = || {
        frames_core::BUNDLED_FONTS
            .map(|f| (f.to_string(), f.to_string()))
            .to_vec()
    };
    let note = use_context::<super::state::BrandNote>();
    let applying = RwSignal::new(false);
    let themes = RwSignal::new(Vec::<crate::api::ThemeItem>::new());
    // The theme switched away from, so the switch can be undone.
    let previous = RwSignal::new(None::<(Uuid, frames_core::Theme)>);
    let problem = RwSignal::new(None::<String>);
    let groups = RwSignal::new(Vec::<crate::api::BrandGroup>::new());
    {
        leptos::task::spawn_local(async move {
            if let Ok(list) = crate::api::brand_groups().await {
                groups.try_set(list);
            }
        });
    }
    // The themes of whichever brand the frame has now.
    Effect::new(move |_| {
        let Some(brand) = note.and_then(|n| n.brand.get()) else {
            themes.set(Vec::new());
            return;
        };
        leptos::task::spawn_local(async move {
            if let Ok(list) = crate::api::themes(brand).await {
                themes.try_set(list);
            }
        });
    });
    let apply_brand = move |_| {
        let Some(theme) = note.and_then(|n| n.theme.get_untracked()) else {
            return;
        };
        applying.set(true);
        leptos::task::spawn_local(async move {
            if let Ok(t) = crate::api::theme(theme).await {
                // An ordinary edit, so it can be undone; saving it brings the frame up to date.
                ed.edit("", |f| f.theme = t.resolved);
                if let Some(n) = note {
                    n.outdated.set(false);
                }
            }
            applying.set(false);
        });
    };
    // Switching theme keeps the content; only the look changes.
    let switch_to = move |theme: Uuid, remember: bool| {
        let Some(n) = note else {
            return;
        };
        let old = n.theme.get_untracked();
        if old == Some(theme) {
            return;
        }
        applying.set(true);
        problem.set(None);
        let before = ed.frame.with_untracked(|f| f.theme.clone());
        leptos::task::spawn_local(async move {
            match crate::api::theme(theme).await {
                Ok(t) => match crate::api::set_frame_theme(ed.id, theme).await {
                    Ok(()) => {
                        ed.edit("", |f| f.theme = t.resolved);
                        let named = groups.with_untracked(|g| {
                            g.iter()
                                .flat_map(|g| &g.brands)
                                .find(|b| b.id == t.brand_id)
                                .map(|b| b.name.clone())
                        });
                        if let Some(name) = named {
                            n.brand_name.set(name);
                        }
                        n.brand.set(Some(t.brand_id));
                        n.theme.set(Some(theme));
                        n.outdated.set(false);
                        previous.set(old.filter(|_| remember).map(|o| (o, before)));
                    }
                    Err(e) => problem.set(Some(e)),
                },
                Err(e) => problem.set(Some(e)),
            }
            applying.set(false);
        });
    };
    // Choosing a brand gives the frame that brand's default theme.
    let choose_brand = move |brand: Uuid| {
        leptos::task::spawn_local(async move {
            match crate::api::themes(brand).await {
                Ok(list) => {
                    if let Some(t) = list.iter().find(|t| t.is_default).or(list.first()) {
                        switch_to(t.id, true);
                    }
                }
                Err(e) => problem.set(Some(e)),
            }
        });
    };
    let undo_switch = move |_| {
        let Some((old, theme)) = previous.get_untracked() else {
            return;
        };
        previous.set(None);
        let Some(n) = note else {
            return;
        };
        applying.set(true);
        leptos::task::spawn_local(async move {
            if crate::api::set_frame_theme(ed.id, old).await.is_ok() {
                ed.edit("", |f| f.theme = theme);
                n.theme.set(Some(old));
                if let Ok(t) = crate::api::theme(old).await {
                    n.brand.set(Some(t.brand_id));
                }
            }
            applying.set(false);
        });
    };
    let brand_picker = (!ed.template).then_some({
        move || {
            let n = note?;
            let current = n.brand.get();
            let chosen = current.map(|b| b.to_string()).unwrap_or_default();
            let selected = Signal::derive(move || chosen.clone());
            Some(view! {
                <crate::ui::Field label="Brand">
                    <crate::ui::Select
                        attr:aria-label="Brand"
                        attr:disabled=move || applying.get()
                        on:change=move |e| {
                            if let Ok(id) = event_target_value(&e).parse::<Uuid>() {
                                choose_brand(id);
                            }
                        }
                    >
                        {current.is_none().then(|| view! { <option value="" selected=true>"No brand"</option> })}
                        <crate::pickers::BrandOptions groups selected />
                    </crate::ui::Select>
                </crate::ui::Field>
            })
        }
    });
    let theme_picker = move || {
        let n = note.filter(|_| crate::pickers::SHOW_THEMES)?;
        n.brand.get()?;
        let list = themes.get();
        let current = n.theme.get();
        Some(view! {
            <crate::ui::Field label="Theme">
                <crate::ui::Select
                    attr:aria-label="Theme"
                    attr:disabled=move || applying.get()
                    on:change=move |e| {
                        if let Ok(id) = event_target_value(&e).parse::<Uuid>() {
                            switch_to(id, true);
                        }
                    }
                >
                    {list
                        .into_iter()
                        .map(|t| {
                            let on = Some(t.id) == current;
                            view! { <option value=t.id.to_string() selected=on>{t.name}</option> }
                        })
                        .collect_view()}
                </crate::ui::Select>
            </crate::ui::Field>
            {move || {
                previous
                    .get()
                    .map(|_| view! { <crate::ui::Button on:click=undo_switch>"Undo switch"</crate::ui::Button> })
            }}
        })
    };
    view! {
        {ed.template
            .then(|| view! { <p class="fx-hint">"A template's brand is chosen when it is saved."</p> })}
        {brand_picker}
        {theme_picker}
        {move || problem.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
        {move || {
            note.filter(|n| n.outdated.get())
                .map(|_| {
                    view! {
                        <div class="fx-banner" role="status">
                            <span>"Brand updated"</span>
                            <crate::ui::Button
                                attr:disabled=move || applying.get()
                                on:click=apply_brand
                            >
                                "Apply"
                            </crate::ui::Button>
                        </div>
                    }
                })
        }}
        <BrandLogos ed groups />
        <SectionColours ed />
        <details class="fx-details">
        <summary>"Fine-tune colours and fonts"</summary>
        <div class="fx-props-group">
            {colour("Background", |t| &t.background, |t, v| t.background = v)}
            {colour("Surface", |t| &t.surface, |t, v| t.surface = v)}
            {colour("Text", |t| &t.text, |t, v| t.text = v)}
            {colour("Muted text", |t| &t.muted, |t, v| t.muted = v)}
            {colour("Accent", |t| &t.accent, |t, v| t.accent = v)}
        </div>
        <div class="fx-props-group">
            <Pick
                label="Heading font"
                value=Signal::derive(move || ed.frame.with(|f| f.theme.heading_font.clone()))
                options=fonts()
                typeface=true
                on_set=Callback::new(move |v: String| ed.edit("heading_font", |f| f.theme.heading_font = v))
            />
            <Pick
                label="Body font"
                value=Signal::derive(move || ed.frame.with(|f| f.theme.body_font.clone()))
                options=fonts()
                typeface=true
                on_set=Callback::new(move |v: String| ed.edit("body_font", |f| f.theme.body_font = v))
            />
            <label class="fx-field">
                <span class="fx-label-text">
                    {move || format!("Corner radius ({} px)", ed.frame.with(|f| f.theme.radius))}
                </span>
                <input
                    type="range"
                    min="0"
                    max="32"
                    prop:value=move || ed.frame.with(|f| f.theme.radius).to_string()
                    on:input=move |e| {
                        let v = event_target_value(&e).parse().unwrap_or(8);
                        ed.edit("radius", |f| f.theme.radius = v);
                    }
                />
            </label>
        </div>
        </details>
    }
}

/// Every version of the brand's logo. A click puts one on the screen being shown; it can also be
/// dragged to its place.
#[component]
fn BrandLogos(ed: Editor, groups: RwSignal<Vec<crate::api::BrandGroup>>) -> impl IntoView {
    let note = use_context::<super::state::BrandNote>();
    let add = use_context::<super::AddLogo>();
    let logos = move || {
        let brand = note.and_then(|n| n.brand.get());
        let mut list: Vec<(String, Uuid)> = groups.with(|g| {
            g.iter()
                .flat_map(|g| &g.brands)
                .find(|b| Some(b.id) == brand)
                .map(|b| b.logos.iter().map(|l| (l.name.clone(), l.media)).collect())
                .unwrap_or_default()
        });
        if list.is_empty() {
            let own = ed.frame.with(|f| f.theme.logo);
            list.extend(own.map(|media| ("Logo".to_string(), media)));
        }
        list
    };
    view! {
        <div class="fx-props-group">
            <span class="fx-label-text">"Logos"</span>
            {move || {
                let list = logos();
                if list.is_empty() {
                    return view! { <p class="fx-hint">"This brand has no logo."</p> }.into_any();
                }
                list.into_iter()
                    .map(|(name, media)| {
                        let label = format!("Add the {name} logo");
                        view! {
                            <button
                                type="button"
                                class="fx-logo-pick"
                                title=label.clone()
                                aria-label=label
                                draggable="true"
                                on:dragstart=move |e: leptos::ev::DragEvent| {
                                    if let Some(data) = e.data_transfer() {
                                        let _ = data.set_data(super::DRAGGED_LOGO, &media.to_string());
                                    }
                                }
                                on:click=move |_| {
                                    if let Some(add) = add {
                                        add.0.run((media, None));
                                    }
                                }
                            >
                                <img src=frames_render::media_url(media) alt="" draggable="false" />
                                <span>{name}</span>
                            </button>
                        }
                    })
                    .collect_view()
                    .into_any()
            }}
        </div>
    }
}

/// Where the sections' colours come from.
#[component]
fn SectionColours(ed: Editor) -> impl IntoView {
    use frames_core::{ItemColors, ShowcaseStyle};
    let (kind, grid) = ed.frame.with_untracked(|f| {
        let showcase = matches!(f.main, MainView::Showcase { .. });
        (
            f.showcase.kind,
            showcase && f.showcase.style == ShowcaseStyle::Grid,
        )
    });
    // A feedback wall and a welcome screen have no sections to colour.
    if matches!(kind, ShowKind::Feedback | ShowKind::Welcome) {
        return ().into_any();
    }
    // A grid has one fill or the brand's surface; the other styles can colour each section.
    let choices: &'static [(ItemColors, &str)] = if grid && kind == ShowKind::Products {
        &[
            (ItemColors::Single, "Single colour"),
            (ItemColors::Palette, "Brand surface"),
        ]
    } else {
        &[
            (ItemColors::Single, "Single colour"),
            (ItemColors::Palette, "Brand palette"),
            (ItemColors::Accent, "Single accent"),
            (ItemColors::Tints, "Tints of accent"),
        ]
    };
    view! {
        <crate::ui::Field label="Section colours">
            <crate::ui::Select on:change=move |e| {
                let picked = event_target_value(&e).parse::<usize>().ok();
                if let Some((to, _)) = picked.and_then(|i| choices.get(i)) {
                    ed.edit("", |f| f.item_colors = *to);
                }
            }>
                {choices
                    .iter()
                    .enumerate()
                    .map(|(i, &(to, words))| {
                        view! {
                            <option
                                value=i.to_string()
                                selected=move || ed.frame.with(|f| f.item_colors) == to
                            >
                                {words}
                            </option>
                        }
                    })
                    .collect_view()}
            </crate::ui::Select>
        </crate::ui::Field>
    }
    .into_any()
}

// -------------------------------------------------------------- Settings

#[component]
pub fn SettingsPanel(ed: Editor) -> impl IntoView {
    // A welcome screen has no loop, details or section extras to set.
    let guests = ed.frame.with_untracked(model::is_welcome);
    let mode_options = vec![
        ("touch".to_string(), "Touch".to_string()),
        ("auto_play".to_string(), "Auto-play".to_string()),
        ("remote".to_string(), "Remote".to_string()),
    ];
    let wall = ed.frame.with_untracked(|f| f.showcase.kind) == ShowKind::Feedback;
    let speed = wall.then(|| {
        view! {
            <Pick
                label="Speed of the cards"
                value=Signal::derive(move || {
                    match ed.frame.with(|f| f.wall.speed) {
                        frames_core::WallSpeed::Slow => "slow",
                        frames_core::WallSpeed::Medium => "medium",
                    }
                    .to_string()
                })
                options=vec![("slow".into(), "Slow".into()), ("medium".into(), "Medium".into())]
                on_set=Callback::new(move |v: String| {
                    ed.edit("", |f| {
                        f.wall.speed = if v == "slow" {
                            frames_core::WallSpeed::Slow
                        } else {
                            frames_core::WallSpeed::Medium
                        }
                    })
                })
            />
        }
    });
    let mode_value = Signal::derive(move || {
        match ed.frame.with(|f| f.interaction) {
            Interaction::Touch => "touch",
            Interaction::AutoPlay => "auto_play",
            Interaction::Remote => "remote",
        }
        .to_string()
    });
    view! {
        {guests.then(|| view! { <WelcomePictures ed /> })}
        <div class="fx-props-group">
            {speed}
            <Pick
                label="How it is used"
                value=mode_value
                options=mode_options
                on_set=Callback::new(move |v: String| {
                    ed.edit(
                        "",
                        |f| {
                            f.interaction = match v.as_str() {
                                "auto_play" => Interaction::AutoPlay,
                                "remote" => Interaction::Remote,
                                _ => Interaction::Touch,
                            }
                        },
                    )
                })
            />
        </div>
        <div class="fx-props-group" style:display=if guests { "none" } else { "" }>
            <Check
                label="Show section details in auto-play"
                checked=Signal::derive(move || ed.frame.with(|f| f.autoplay_show_details))
                on_set=Callback::new(move |v| ed.edit("", |f| f.autoplay_show_details = v))
            />
            {frames_core::SHOW_WELCOME_LOOP.then(|| view! {
                <Check
                    label="Welcome loop"
                    checked=Signal::derive(move || !ed.frame.with(|f| f.idle.off))
                    on_set=Callback::new(move |v: bool| ed.edit("", |f| f.idle.off = !v))
                />
            })}
            <Num
                label="Start over after (seconds without a touch)"
                min="5"
                value=Signal::derive(move || ed.frame.with(|f| f.idle.timeout_secs).to_string())
                on_set=Callback::new(move |v: String| {
                    if let Ok(n) = v.trim().parse::<u32>() {
                        ed.edit("timeout", |f| f.idle.timeout_secs = n.max(5));
                    }
                })
            />
            {(!guests).then(|| view! { <LoopSlides ed /> })}
            <span class="fx-label-text">"Extras sections can have"</span>
            <Check
                label="Video"
                checked=Signal::derive(move || ed.frame.with(|f| f.extras.video))
                on_set=Callback::new(move |v| ed.edit("", |f| f.extras.video = v))
            />
        </div>
    }
}

/// A welcome screen's client logo and background picture.
#[component]
fn WelcomePictures(ed: Editor) -> impl IntoView {
    let design = ed.frame.with_untracked(|f| f.welcome.design);
    view! {
        <div class="fx-props-group">
            <MediaField
                kinds=ed.kinds
                label="Client logo"
                accept=Accept::Image
                value=Signal::derive(move || ed.frame.with(|f| f.welcome.client_logo))
                on_set=Callback::new(move |id: Option<Uuid>| {
                    ed.refresh_kinds();
                    ed.edit("", |f| f.welcome.client_logo = id)
                })
                remove_label="Remove logo"
            />
            {(design != WelcomeDesign::Together)
                .then(|| {
                    view! {
                        <MediaField
                            kinds=ed.kinds
                            label="Background picture"
                            accept=Accept::Image
                            value=Signal::derive(move || ed.frame.with(|f| f.welcome.background))
                            on_set=Callback::new(move |id: Option<Uuid>| {
                                ed.refresh_kinds();
                                ed.edit("", |f| f.welcome.background = id)
                            })
                        />
                    }
                })}
        </div>
    }
}

/// The pictures the welcome loop turns through. Their words are typed on the screen itself.
#[component]
fn LoopSlides(ed: Editor) -> impl IntoView {
    let count = Memo::new(move |_| ed.frame.with(|f| f.idle.slides.len()));
    let slides = move || {
        (0..count.get())
            .map(|i| {
                view! {
                    <div class="fx-list-row">
                        <MediaField
                            kinds=ed.kinds
                            label="Slide"
                            accept=Accept::Any
                            value=Signal::derive(move || ed.frame.with(|f| f.idle.slides.get(i).map(|s| s.id)))
                            on_set=Callback::new(move |id: Option<Uuid>| {
                                ed.edit("", |f| {
                                    if let (Some(s), Some(id)) = (f.idle.slides.get_mut(i), id) {
                                        s.id = id;
                                    }
                                })
                            })
                        />
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit("", |f| {
                                    if i < f.idle.slides.len() {
                                        f.idle.slides.remove(i);
                                    }
                                })
                            }
                        >
                            "Remove slide"
                        </crate::ui::Button>
                    </div>
                }
            })
            .collect_view()
    };
    let new_slide = RwSignal::new(None::<Uuid>);
    view! {
        <div style:display=if frames_core::SHOW_WELCOME_LOOP { "" } else { "none" }>
        <span class="fx-label-text">"Welcome loop pictures"</span>
        <div class="fx-props-group">{slides}</div>
        <MediaField
            kinds=ed.kinds
            label="Add a slide"
            accept=Accept::Any
            value=new_slide
            on_set=Callback::new(move |id: Option<Uuid>| {
                if let Some(id) = id {
                    ed.edit("", |f| f.idle.slides.push(MediaRef { id, headline: String::new(), caption: String::new(), voice_over: None, title: String::new(), rotate: 0, map: None }));
                }
                new_slide.set(None);
            })
        />
        </div>
    }
}

// --------------------------------------------------------------- Welcome

// ------------------------------------------------------------------ Main

#[component]
pub fn Filters(ed: Editor) -> impl IntoView {
    let count = Memo::new(move |_| ed.frame.with(|f| model::filters(f).len()));
    let rows = move || {
        (0..count.get())
            .map(|i| {
                view! {
                    <div class="fx-list-row fx-filter-row">
                        <Text
                            label="Filter name"
                            value=Signal::derive(move || {
                                ed.frame.with(|f| model::filters(f).get(i).map(|x| x.label.clone()).unwrap_or_default())
                            })
                            on_set=Callback::new(move |v: String| {
                                ed.edit("filter_label", |f| {
                                    if let Some(x) = model::filters_mut(f).get_mut(i) {
                                        x.label = v;
                                    }
                                })
                            })
                        />
                        <ColorInput
                            label="Filter colour"
                            value=Signal::derive(move || {
                                ed.frame.with(|f| model::filters(f).get(i).map(|x| x.color.clone()).unwrap_or_default())
                            })
                            on_set=Callback::new(move |v: String| {
                                ed.edit("filter_color", |f| {
                                    if let Some(x) = model::filters_mut(f).get_mut(i) {
                                        x.color = v;
                                    }
                                })
                            })
                        />
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit("", |f| {
                                    let list = model::filters_mut(f);
                                    if i < list.len() {
                                        let gone = list.remove(i).id;
                                        clear_filter(f, gone);
                                    }
                                })
                            }
                        >
                            "Remove filter"
                        </crate::ui::Button>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <details class="fx-details">
        <summary>"Filters"</summary>
        <p class="fx-hint">"Filters let visitors show only some sections. Choose each section's filter on the right."</p>
        <div class="fx-props-group">{rows}</div>
        <crate::ui::Button
            on:click=move |_| {
                ed.edit(
                    "",
                    |f| {
                        let accent = f.theme.accent.clone();
                        model::filters_mut(f)
                            .push(Filter {
                                id: Uuid::new_v4(),
                                label: "New filter".into(),
                                color: accent,
                            });
                    },
                )
            }
        >
            "Add filter"
        </crate::ui::Button>
        {move || {
            (count.get() > 0)
                .then(|| {
                    view! {
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit(
                                    "",
                                    |f| {
                                        let colours = f.theme.sequence(model::filters(f).len());
                                        model::filters_mut(f)
                                            .iter_mut()
                                            .zip(colours)
                                            .for_each(|(x, c)| x.color = c);
                                    },
                                )
                            }
                        >
                            "Use brand colours"
                        </crate::ui::Button>
                    }
                })
        }}
        </details>
    }
}

/// Items that used a filter that was removed go back to having none.
fn clear_filter(f: &mut frames_core::InteractiveFrame, gone: Uuid) {
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            for e in events.iter_mut().filter(|e| e.filter == Some(gone)) {
                e.filter = None;
            }
        }
        MainView::Showcase { items, .. } => {
            for i in items.iter_mut() {
                i.more_filters.retain(|f| *f != gone);
                if i.filter == Some(gone) {
                    i.filter = (!i.more_filters.is_empty()).then(|| i.more_filters.remove(0));
                }
            }
        }
    }
}

// ------------------------------------------------------------------ Item

pub(super) fn set_item_filter(
    f: &mut frames_core::InteractiveFrame,
    id: Uuid,
    value: Option<Uuid>,
) {
    match &mut f.main {
        MainView::Timeline { events, .. } => {
            if let Some(e) = events.iter_mut().find(|e| e.id == id) {
                e.filter = value;
            }
        }
        MainView::Showcase { items, .. } => {
            if let Some(i) = items.iter_mut().find(|i| i.id == id) {
                i.filter = value;
            }
        }
    }
}

/// What a thumbnail stands for. Pictures, videos and maps come first, then the other attachments.
#[derive(Clone, Copy, PartialEq)]
enum Thumb {
    Media { video: bool, map: bool },
    Other(usize),
}

/// The thumbnail at place `i` of an item.
fn thumb(ed: Editor, id: Uuid, i: usize) -> Option<Thumb> {
    let (media, others) = ed.read_detail(id, |d| {
        (
            d.media.get(i).map(|m| (m.id, m.map.is_some())),
            (d.media.len(), d.attachments.len()),
        )
    })?;
    match media {
        Some((media, map)) => Some(Thumb::Media {
            video: ed
                .kinds
                .with(|k| k.0.get(&media).is_some_and(|m| m.starts_with("video/"))),
            map,
        }),
        None => i
            .checked_sub(others.0)
            .filter(|n| *n < others.1)
            .map(Thumb::Other),
    }
}

/// The title and description of the thumbnail at place `i`.
fn words_at(ed: Editor, id: Uuid, i: usize) -> (String, String) {
    ed.read_detail(id, |d| match d.media.get(i) {
        Some(m) => (m.title.clone(), m.caption.clone()),
        None => d
            .attachments
            .get(i - d.media.len())
            .map(|a| (a.words().0.to_string(), a.words().1.to_string()))
            .unwrap_or_default(),
    })
    .unwrap_or_default()
}

fn set_words(ed: Editor, id: Uuid, i: usize, title: bool, words: String) {
    let key = if title { "att_title" } else { "att_words" };
    ed.edit_detail(key, id, |d| {
        let count = d.media.len();
        if let Some(m) = d.media.get_mut(i) {
            *(if title { &mut m.title } else { &mut m.caption }) = words;
        } else if let Some((t, desc)) = d
            .attachments
            .get_mut(i - count)
            .and_then(Attachment::words_mut)
        {
            *(if title { t } else { desc }) = words;
        }
    });
}

/// A box that takes only so many characters, and counts them.
fn limited(
    label: &'static str,
    max: usize,
    value: Signal<String>,
    on_set: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="fx-field">
            <label class="fx-label">
                <span class="fx-label-text">{label}</span>
                <crate::ui::Input
                    attr:maxlength=max.to_string()
                    prop:value=move || value.get()
                    on:input=move |e| on_set.run(event_target_value(&e)) {..} type="text" />
            </label>
            <span class="fx-help">{move || format!("{}/{max}", value.with(|v| v.chars().count()))}</span>
        </div>
    }
}

/// The Title and Description of the attachment at place `i`.
fn words_fields(ed: Editor, id: Uuid, i: usize) -> impl IntoView {
    let field = move |label: &'static str, max: usize, title: bool| {
        limited(
            label,
            max,
            Signal::derive(move || {
                let words = words_at(ed, id, i);
                if title {
                    words.0
                } else {
                    words.1
                }
            }),
            Callback::new(move |v: String| set_words(ed, id, i, title, v)),
        )
    };
    view! {
        {field("Title", TITLE_MAX, true)}
        {field("Description", DESCRIPTION_MAX, false)}
    }
}

/// The picture or video a thumbnail shows, and how far it is turned.
fn face(ed: Editor, id: Uuid, i: usize) -> (Option<Uuid>, u16) {
    ed.read_detail(id, |d| match d.media.get(i) {
        Some(m) => (Some(m.id), m.rotate),
        None => (
            d.attachments.get(i - d.media.len()).and_then(|a| match a {
                Attachment::Video { chapters, .. } => chapters.first().map(|c| c.video),
                Attachment::Touchpoints { image, .. } => *image,
                Attachment::Map { image, .. } => *image,
            }),
            0,
        ),
    })
    .unwrap_or_default()
}

fn is_video(ed: Editor, media: Uuid) -> bool {
    ed.kinds
        .with(|k| k.0.get(&media).is_some_and(|m| m.starts_with("video/")))
}

/// One attachment large in the middle of the screen, with arrows to the others.
#[component]
fn Viewer(
    ed: Editor,
    id: Uuid,
    #[prop(into)] open: Signal<Option<usize>>,
    go: Callback<usize>,
    on_close: Callback<()>,
) -> impl IntoView {
    let panel = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = panel.get() {
            let _ = el.focus();
        }
    });
    let count = move || {
        ed.read_detail(id, |d| d.media.len() + d.attachments.len())
            .unwrap_or(0)
    };
    let step = move |by: isize| {
        let n = count() as isize;
        if let Some(i) = open.get_untracked().filter(|_| n > 0) {
            go.run((i as isize + by).rem_euclid(n) as usize);
        }
    };
    let turn = move |by: u16| {
        let Some(i) = open.get_untracked() else {
            return;
        };
        ed.edit_detail("", id, |d| {
            if let Some(m) = d.media.get_mut(i) {
                m.rotate = (m.rotate + by) % 360;
            }
        });
    };
    let shown = Memo::new(move |_| open.get().map(|i| (i, face(ed, id, i).0)));
    let picture = move || {
        let (i, media) = shown.get()?;
        let Some(media) = media.filter(|m| !m.is_nil()) else {
            return Some(view! { <p class="fx-hint">"Nothing to show yet."</p> }.into_any());
        };
        let src = frames_render::api_url(&format!("/media/{media}"));
        let style = move || format!("transform:rotate({}deg)", face(ed, id, i).1);
        Some(if is_video(ed, media) {
            view! { <video src=src controls=true style=style></video> }.into_any()
        } else {
            view! { <img src=src alt="" style=style /> }.into_any()
        })
    };
    // Only photos and videos turn, not maps.
    let turns = move || {
        open.get()
            .is_some_and(|i| matches!(thumb(ed, id, i), Some(Thumb::Media { map: false, .. })))
    };
    let words = move || open.get().map(|i| words_at(ed, id, i)).unwrap_or_default();
    view! {
        <div
            class="fx-backdrop"
            on:mousedown=move |e| {
                if e.target() == e.current_target() {
                    on_close.run(());
                }
            }
            // Keys stay in the popup: the editor must not move or delete the item behind it.
            on:keydown=move |e| {
                e.stop_propagation();
                match e.key().as_str() {
                    "Escape" => on_close.run(()),
                    "ArrowLeft" => step(-1),
                    "ArrowRight" => step(1),
                    _ => return,
                }
                e.prevent_default();
            }
        >
            <div class="fx-viewer" role="dialog" aria-modal="true" aria-label="Attachment" tabindex="-1" node_ref=panel>
                <button type="button" class="fx-icon-btn fx-viewer-close" aria-label="Close" title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "×"
                </button>
                <div class="fx-viewer-stage">{picture}</div>
                <h2 class="fx-modal-title">{move || words().0}</h2>
                <p>{move || words().1}</p>
                <div class="fx-viewer-bar">
                    <crate::ui::Button attr:aria-label="Previous attachment" on:click=move |_| step(-1)>"←"</crate::ui::Button>
                    {move || {
                        turns()
                            .then(|| {
                                view! {
                                    <crate::ui::Button attr:title="Turn 90° clockwise" attr:aria-label="Rotate" on:click=move |_| turn(90)>"↻"</crate::ui::Button>
                                }
                            })
                    }}
                    <crate::ui::Button attr:aria-label="Next attachment" on:click=move |_| step(1)>"→"</crate::ui::Button>
                </div>
            </div>
        </div>
    }
}

/// The item's attachments as thumbnails with their titles; click one to see it large and to edit
/// its words, or the "+" tile to add one.
#[component]
fn Pictures(ed: Editor, id: Uuid) -> impl IntoView {
    let preview = use_context::<Preview>();
    let show_it = use_context::<super::tree::ShowAttachment>();
    // The picture of this section that is selected.
    let open = Memo::new(move |_| match ed.valid_sel() {
        Sel::Media(at, i) if at == id => Some(i),
        _ => None,
    });
    let menu = RwSignal::new(false);
    let adding = RwSignal::new(None::<Accept>);
    // The map dialog: `Some(None)` adds one, `Some(Some(i))` edits the one at that place.
    let mapping = RwSignal::new(None::<Option<usize>>);
    // The tile being dragged to a new place.
    let dragged = StoredValue::new(None::<usize>);
    let entries = Memo::new(move |_| {
        ed.read_detail(id, |d| {
            d.media
                .iter()
                .map(|m| (m.id, m.map.is_some()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    });
    let others = Memo::new(move |_| {
        ed.read_detail(id, |d| {
            d.attachments
                .iter()
                .map(model::attachment_name)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
    });
    let show = move |i: usize| {
        let sel = attachment_at(ed, id, i);
        match show_it {
            Some(show) => show.0.run(sel),
            None => ed.select(sel),
        }
        if let Some(preview) = preview.filter(|_| matches!(sel, Sel::Media(..))) {
            preview.0.set(Some(id));
        }
    };
    let caption = move |i: usize, fallback: &'static str| {
        view! {
            <span class="fx-tile-title">
                {move || {
                    let title = words_at(ed, id, i).0;
                    if title.is_empty() { fallback.to_string() } else { title }
                }}
            </span>
        }
    };
    let tiles = move || {
        entries
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (media, map))| {
                let src = frames_render::api_url(&format!("/media/{media}"));
                let video = is_video(ed, media);
                let name = if map { "Map" } else if video { "Video" } else { "Picture" };
                let style = move || format!("transform:rotate({}deg)", face(ed, id, i).1);
                view! {
                    <div class="fx-tile-cell">
                        <button
                            type="button"
                            class="fx-tile"
                            class:on=move || open.get() == Some(i)
                            aria-label=format!("{name} {}", i + 1)
                            title="Drag to reorder"
                            draggable="true"
                            on:dragstart=move |e| {
                                dragged.set_value(Some(i));
                                if let Some(data) = e.data_transfer() {
                                    let _ = data.set_data("text/plain", "media");
                                }
                            }
                            on:dragover=move |e| e.prevent_default()
                            on:drop=move |e| {
                                e.prevent_default();
                                let Some(from) = dragged.get_value() else { return };
                                dragged.set_value(None);
                                if from != i {
                                    move_picture(ed, id, from, i);
                                }
                            }
                            on:click=move |_| show(i)
                        >
                            {if video {
                                view! { <video src=src preload="metadata" muted=true style=style></video> }.into_any()
                            } else {
                                view! { <img src=src alt="" draggable="false" style=style /> }.into_any()
                            }}
                            {map.then(|| view! { <span class="fx-tile-map">"Map"</span> })}
                        </button>
                        {caption(i, name)}
                    </div>
                }
            })
            .collect_view()
    };
    let other_tiles = move || {
        let first = entries.with(Vec::len);
        others
            .get()
            .into_iter()
            .enumerate()
            .map(|(n, name)| {
                let i = first + n;
                let preview = move || {
                    let media = face(ed, id, i).0.filter(|m| !m.is_nil())?;
                    let src = frames_render::api_url(&format!("/media/{media}"));
                    Some(if is_video(ed, media) {
                        view! { <video src=src preload="metadata" muted=true></video> }.into_any()
                    } else {
                        view! { <img src=src alt="" draggable="false" /> }.into_any()
                    })
                };
                view! {
                    <div class="fx-tile-cell">
                        <button
                            type="button"
                            class="fx-tile"
                            aria-label=name
                            on:click=move |_| show(i)
                        >
                            {preview}
                        </button>
                        {caption(i, name)}
                    </div>
                }
            })
            .collect_view()
    };
    let choice = move |label: &'static str, then: Callback<()>| {
        view! {
            <button
                type="button"
                role="menuitem"
                on:click=move |_| {
                    menu.set(false);
                    then.run(());
                }
            >
                {label}
            </button>
        }
    };
    view! {
        <div class="fx-tiles">
            {tiles}
            {other_tiles}
            <div class="fx-menu-wrap fx-tile-menu">
                <button
                    type="button"
                    class="fx-tile fx-tile-add"
                    aria-label="Add a photo, video or map"
                    title="Add a photo, video or map"
                    aria-haspopup="menu"
                    on:click=move |_| menu.update(|m| *m = !*m)
                >
                    <Icon name="plus" />
                </button>
                {move || {
                    menu.get()
                        .then(|| {
                            let rows = (
                                choice("Photo", Callback::new(move |()| adding.set(Some(Accept::Image)))),
                                choice("Video", Callback::new(move |()| adding.set(Some(Accept::Video)))),
                                choice("Map", Callback::new(move |()| mapping.set(Some(None)))),
                            );
                            view! {
                                <crate::ui::Menu on_close=Callback::new(move |()| menu.set(false))>
                                    {rows.0}
                                    {rows.1}
                                    {rows.2}
                                </crate::ui::Menu>
                            }
                        })
                }}
            </div>
        </div>
        {move || {
            adding
                .get()
                .map(|accept| {
                    view! {
                        <MediaPicker
                            kinds=ed.kinds
                            accept
                            on_close=Callback::new(move |()| adding.set(None))
                            on_pick=Callback::new(move |media| {
                                adding.set(None);
                                ed.edit("", |f| model::add_media(f, id, media));
                            })
                        />
                    }
                })
        }}
        {move || {
            mapping
                .get()
                .map(|at| {
                    view! {
                        <SectionMap ed item=id at on_close=Callback::new(move |()| mapping.set(None)) />
                    }
                })
        }}
    }
}

/// The map dialog for a section: a new map, or (with `at`) the one at that place in its pictures.
#[component]
pub(super) fn SectionMap(
    ed: Editor,
    item: Uuid,
    at: Option<usize>,
    on_close: Callback<()>,
) -> impl IntoView {
    let (frame, was) = ed.frame.with_untracked(|f| {
        let was = at.and_then(|i| model::detail(f, item).and_then(|d| d.media.get(i)?.map.clone()));
        ((f.width, f.height, f.theme.clone()), was)
    });
    view! {
        <super::map_dialog::MapDialog
            was
            frame
            kinds=ed.kinds
            on_save=Callback::new(move |(picture, map)| save_map(ed, item, at, picture, map))
            on_remove=Callback::new(move |()| {
                ed.edit_detail("", item, |d| {
                    if let Some(i) = at.filter(|i| *i < d.media.len()) {
                        d.media.remove(i);
                    }
                });
            })
            on_close
        />
    }
}

/// A section's map was saved: in its place, or at the end of the pictures.
fn save_map(ed: Editor, item: Uuid, at: Option<usize>, picture: Uuid, map: frames_core::MapView) {
    let old = at.and_then(|i| {
        ed.read_detail(item, |d| d.media.get(i).map(|m| m.id))
            .flatten()
    });
    if let Some(old) = old {
        ed.replaced_map(old, picture);
    }
    ed.edit_detail("", item, |d| match at.and_then(|i| d.media.get_mut(i)) {
        Some(m) => {
            m.id = picture;
            m.map = Some(map);
        }
        None => d.media.push(MediaRef {
            id: picture,
            headline: String::new(),
            caption: String::new(),
            voice_over: None,
            title: String::new(),
            rotate: 0,
            map: Some(map),
        }),
    });
}

/// The key facts of a showcase section.
#[component]
fn SectionExtras(ed: Editor, id: Uuid) -> impl IntoView {
    let count = Memo::new(move |_| ed.read_detail(id, |d| d.facts.len()).unwrap_or(0));
    let fact = move |i: usize, label: bool| {
        Signal::derive(move || {
            ed.read_detail(id, |d| {
                d.facts.get(i).map(|f| {
                    if label {
                        f.label.clone()
                    } else {
                        f.value.clone()
                    }
                })
            })
            .flatten()
            .unwrap_or_default()
        })
    };
    let set = move |i: usize, label: bool| {
        Callback::new(move |v: String| {
            ed.edit_detail(if label { "fact_label" } else { "fact_value" }, id, |d| {
                if let Some(f) = d.facts.get_mut(i) {
                    *(if label { &mut f.label } else { &mut f.value }) = v;
                }
            })
        })
    };
    let swap = move |a: usize, b: usize| {
        ed.edit_detail("", id, |d| {
            if a < d.facts.len() && b < d.facts.len() {
                d.facts.swap(a, b);
            }
        })
    };
    let rows = move || {
        let n = count.get();
        (0..n)
            .map(|i| {
                view! {
                    <div class="fx-list-row">
                        <Text label="Label" value=fact(i, true) on_set=set(i, true) />
                        <Text label="Value" value=fact(i, false) on_set=set(i, false) />
                        <div class="fx-button-row">
                            <crate::ui::Button small=true attr:disabled={i == 0} attr:aria-label="Move up" attr:title="Move up" on:click=move |_| swap(i, i.saturating_sub(1))>"↑"</crate::ui::Button>
                            <crate::ui::Button small=true attr:disabled={i + 1 >= n} attr:aria-label="Move down" attr:title="Move down" on:click=move |_| swap(i, i + 1)>"↓"</crate::ui::Button>
                            <crate::ui::Button small=true on:click=move |_| {
                                ed.edit_detail("", id, |d| {
                                    if i < d.facts.len() {
                                        d.facts.remove(i);
                                    }
                                })
                            }>"Remove"</crate::ui::Button>
                        </div>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <h3 class="fx-props-sub">"Key facts"</h3>
        <div class="fx-props-group">
            {rows}
            <crate::ui::Button on:click=move |_| ed.edit_detail("", id, |d| d.facts.push(Fact::default()))>
                "Add fact"
            </crate::ui::Button>
        </div>
    }
}

// ------------------------------------------------------------ Attachment

#[component]
fn AttachProps(ed: Editor, id: Uuid, n: usize) -> impl IntoView {
    let kind = ed.read_att(id, n, model::attachment_kind).unwrap_or("map");
    let title = ed
        .read_att(id, n, model::attachment_name)
        .unwrap_or("Attachment");
    let body = match kind {
        "map" => view! { <MapProps ed id n /> }.into_any(),
        "video" => view! { <VideoProps ed id n /> }.into_any(),
        _ => view! { <TouchProps ed id n /> }.into_any(),
    };
    let place = ed.read_detail(id, |d| d.media.len()).unwrap_or(0) + n;
    let words = (kind != "map").then(|| words_fields(ed, id, place));
    view! {
        <h2 class="fx-props-title">{title}</h2>
        {words}
        {body}
    }
}

fn point_fields(
    ed: Editor,
    id: Uuid,
    n: usize,
    i: usize,
    get: fn(&Attachment, usize) -> Option<Point>,
    set: fn(&mut Attachment, usize, Point),
) -> impl IntoView {
    let axis = move |label: &'static str, x_axis: bool| {
        view! {
            <Num
                label
                min="0"
                max="100"
                value=Signal::derive(move || {
                    ed.read_att(id, n, |a| get(a, i))
                        .flatten()
                        .map(|p| format!("{}", if x_axis { p.x } else { p.y }))
                        .unwrap_or_default()
                })
                on_set=Callback::new(move |v: String| {
                    if let Some(v) = parse_point(&v) {
                        ed.edit_att("point", id, n, |a| {
                            if let Some(mut p) = get(a, i) {
                                if x_axis {
                                    p.x = v;
                                } else {
                                    p.y = v;
                                }
                                set(a, i, p);
                            }
                        });
                    }
                })
            />
        }
    };
    view! { <div class="fx-form fx-form-grid">{axis("Across (%)", true)} {axis("Down (%)", false)}</div> }
}

#[component]
fn MapProps(ed: Editor, id: Uuid, n: usize) -> impl IntoView {
    // Which region is being drawn (when showing regions).
    let region = RwSignal::new(0usize);
    let map_mode = move || {
        ed.read_att(id, n, |a| match a {
            Attachment::Map { mode, .. } => *mode,
            _ => MapMode::Pins,
        })
        .unwrap_or(MapMode::Pins)
    };
    let pad_points = Signal::derive(move || {
        ed.read_att(id, n, |a| match a {
            Attachment::Map {
                mode: MapMode::Regions,
                regions,
                ..
            } => regions
                .get(region.get())
                .map(|r| r.points.clone())
                .unwrap_or_default(),
            Attachment::Map { pins, .. } => pins.iter().map(|p| p.at).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
    });
    let region_count = Memo::new(move |_| {
        ed.read_att(id, n, |a| match a {
            Attachment::Map { regions, .. } => regions.len(),
            _ => 0,
        })
        .unwrap_or(0)
    });
    let pad_image = Signal::derive(move || {
        ed.read_att(id, n, |a| match a {
            Attachment::Map { image, .. } => *image,
            _ => None,
        })
        .flatten()
    });
    let pad = move || {
        // Rebuilt when the mode changes so the outline style follows.
        let join = match map_mode() {
            MapMode::Pins => Join::None,
            MapMode::Journey => Join::Line,
            MapMode::Regions => Join::Outline,
        };
        view! {
            <PointPad
                image=pad_image
                points=pad_points
                join
                on_move=Callback::new(move |(i, p): (usize, Point)| {
                    ed.edit_att(
                        "drag",
                        id,
                        n,
                        |a| {
                            if let Attachment::Map { mode, pins, regions, .. } = a {
                                if *mode == MapMode::Regions {
                                    let at = region.get_untracked();
                                    if let Some(pt) = regions.get_mut(at).and_then(|r| r.points.get_mut(i)) {
                                        *pt = p;
                                    }
                                } else if let Some(pin) = pins.get_mut(i) {
                                    pin.at = p;
                                }
                            }
                        },
                    )
                })
                on_add=Callback::new(move |p: Point| {
                    ed.edit_att(
                        "",
                        id,
                        n,
                        |a| {
                            if let Attachment::Map { mode, pins, regions, .. } = a {
                                if *mode == MapMode::Regions {
                                    if regions.is_empty() {
                                        regions.push(new_region());
                                    }
                                    let at = region.get_untracked().min(regions.len() - 1);
                                    regions[at].points.push(p);
                                } else {
                                    pins.push(Pin { at: p, label: String::new() });
                                }
                            }
                        },
                    )
                })
            />
        }
    };
    let region_block = move || {
        (map_mode() == MapMode::Regions).then(|| {
            let buttons = (0..region_count.get())
                .map(|i| {
                    view! {
                        <crate::ui::Button
                            attr:aria-pressed=move || (region.get() == i).to_string()
                            on:click=move |_| region.set(i)
                        >
                            {format!("Region {}", i + 1)}
                        </crate::ui::Button>
                    }
                })
                .collect_view();
            view! {
                <h3 class="fx-props-sub">"Regions"</h3>
                <p class="fx-hint">
                    "Pick a region, then click the picture to add corners and drag them to move."
                </p>
                <div class="fx-props-group fx-button-row">
                    {buttons}
                    <crate::ui::Button
                        on:click=move |_| {
                            ed.edit_att(
                                "",
                                id,
                                n,
                                |a| {
                                    if let Attachment::Map { regions, .. } = a {
                                        regions.push(new_region());
                                        region.set(regions.len() - 1);
                                    }
                                },
                            )
                        }
                    >
                        "Add region"
                    </crate::ui::Button>
                </div>
                <Text
                    label="Region label"
                    value=Signal::derive(move || {
                        ed.read_att(
                                id,
                                n,
                                |a| match a {
                                    Attachment::Map { regions, .. } => {
                                        regions.get(region.get()).map(|r| r.label.clone())
                                    }
                                    _ => None,
                                },
                            )
                            .flatten()
                            .unwrap_or_default()
                    })
                    on_set=Callback::new(move |v: String| {
                        ed.edit_att(
                            "region_label",
                            id,
                            n,
                            |a| {
                                if let Attachment::Map { regions, .. } = a {
                                    if let Some(r) = regions.get_mut(region.get_untracked()) {
                                        r.label = v;
                                    }
                                }
                            },
                        )
                    })
                />
                <div class="fx-props-group fx-button-row">
                    <crate::ui::Button
                        on:click=move |_| {
                            ed.edit_att(
                                "",
                                id,
                                n,
                                |a| {
                                    if let Attachment::Map { regions, .. } = a {
                                        if let Some(r) = regions.get_mut(region.get_untracked()) {
                                            r.points.pop();
                                        }
                                    }
                                },
                            )
                        }
                    >
                        "Remove last corner"
                    </crate::ui::Button>
                    <crate::ui::Button
                        on:click=move |_| {
                            ed.edit_att(
                                "",
                                id,
                                n,
                                |a| {
                                    if let Attachment::Map { regions, .. } = a {
                                        let at = region.get_untracked();
                                        if at < regions.len() {
                                            regions.remove(at);
                                        }
                                        region.set(at.saturating_sub(1));
                                    }
                                },
                            )
                        }
                    >
                        "Remove region"
                    </crate::ui::Button>
                </div>
            }
        })
    };
    let mode = Signal::derive(move || {
        match ed.read_att(id, n, |a| match a {
            Attachment::Map { mode, .. } => *mode,
            _ => MapMode::Pins,
        }) {
            Some(MapMode::Journey) => "journey",
            Some(MapMode::Regions) => "regions",
            _ => "pins",
        }
        .to_string()
    });
    let pins = Memo::new(move |_| {
        ed.read_att(id, n, |a| match a {
            Attachment::Map { pins, .. } => pins.len(),
            _ => 0,
        })
        .unwrap_or(0)
    });
    let rows = move || {
        (0..pins.get())
            .map(|i| {
                view! {
                    <div class="fx-list-row">
                        {point_fields(
                            ed,
                            id,
                            n,
                            i,
                            |a, i| match a {
                                Attachment::Map { pins, .. } => pins.get(i).map(|p| p.at),
                                _ => None,
                            },
                            |a, i, p| {
                                if let Attachment::Map { pins, .. } = a {
                                    if let Some(x) = pins.get_mut(i) {
                                        x.at = p;
                                    }
                                }
                            },
                        )}
                        <Text
                            label="Label"
                            value=Signal::derive(move || {
                                ed.read_att(id, n, |a| match a {
                                        Attachment::Map { pins, .. } => pins.get(i).map(|p| p.label.clone()),
                                        _ => None,
                                    })
                                    .flatten()
                                    .unwrap_or_default()
                            })
                            on_set=Callback::new(move |v: String| {
                                ed.edit_att("pin_label", id, n, |a| {
                                    if let Attachment::Map { pins, .. } = a {
                                        if let Some(p) = pins.get_mut(i) {
                                            p.label = v;
                                        }
                                    }
                                })
                            })
                        />
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit_att("", id, n, |a| {
                                    if let Attachment::Map { pins, .. } = a {
                                        if i < pins.len() {
                                            pins.remove(i);
                                        }
                                    }
                                })
                            }
                        >
                            "Remove pin"
                        </crate::ui::Button>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <MediaField
            kinds=ed.kinds
            label="Map image"
            accept=Accept::Image
            value=Signal::derive(move || {
                ed.read_att(id, n, |a| match a {
                        Attachment::Map { image, .. } => *image,
                        _ => None,
                    })
                    .flatten()
            })
            on_set=Callback::new(move |v: Option<Uuid>| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Map { image, .. } = a {
                        *image = v;
                    }
                })
            })
        />
        <Pick
            label="Show as"
            value=mode
            options=vec![
                ("pins".into(), "Pins".into()),
                ("journey".into(), "Journey (pins joined in order)".into()),
                ("regions".into(), "Regions".into()),
            ]
            on_set=Callback::new(move |v: String| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Map { mode, .. } = a {
                        *mode = match v.as_str() {
                            "journey" => MapMode::Journey,
                            "regions" => MapMode::Regions,
                            _ => MapMode::Pins,
                        };
                    }
                })
            })
        />
        {pad}
        {region_block}
        {move || {
            (map_mode() != MapMode::Regions)
                .then(|| {
                    view! {
                        <h3 class="fx-props-sub">"Pins"</h3>
                        <p class="fx-hint">
                            "Click the picture to add a pin and drag it to move. Or type exact positions below."
                        </p>
                        <div class="fx-props-group">{rows()}</div>
                    }
                })
        }}
        <crate::ui::Button
            on:click=move |_| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Map { pins, .. } = a {
                        pins.push(model::new_pin());
                    }
                })
            }
        >
            "Add pin"
        </crate::ui::Button>
    }
}

#[component]
fn VideoProps(ed: Editor, id: Uuid, n: usize) -> impl IntoView {
    let count = Memo::new(move |_| {
        ed.read_att(id, n, |a| match a {
            Attachment::Video { chapters, .. } => chapters.len(),
            _ => 0,
        })
        .unwrap_or(0)
    });
    let chapter = move |i: usize, field: &'static str| -> Signal<String> {
        Signal::derive(move || {
            ed.read_att(id, n, |a| match a {
                Attachment::Video { chapters, .. } => chapters.get(i).map(|c| match field {
                    "title" => c.title.clone(),
                    _ => c.transcript.clone(),
                }),
                _ => None,
            })
            .flatten()
            .unwrap_or_default()
        })
    };
    let rows = move || {
        (0..count.get())
            .map(|i| {
                view! {
                    <div class="fx-list-row">
                        <Text
                            label="Chapter title"
                            value=chapter(i, "title")
                            on_set=Callback::new(move |v: String| {
                                ed.edit_att("chapter_title", id, n, |a| {
                                    if let Attachment::Video { chapters, .. } = a {
                                        if let Some(c) = chapters.get_mut(i) {
                                            c.title = v;
                                        }
                                    }
                                })
                            })
                        />
                        {move || {
                            ed.read_att(id, n, |a| match a {
                                    Attachment::Video { chapters, .. } => {
                                        chapters.get(i).map(|c| c.video.is_nil())
                                    }
                                    _ => None,
                                })
                                .flatten()
                                .unwrap_or(false)
                                .then(|| view! { <p class="fx-hint">"Choose a video first"</p> })
                        }}
                        <MediaField
                            kinds=ed.kinds
                            label="Video"
                            accept=Accept::Video
                            value=Signal::derive(move || {
                                ed.read_att(id, n, |a| match a {
                                        Attachment::Video { chapters, .. } => chapters.get(i).map(|c| c.video),
                                        _ => None,
                                    })
                                    .flatten()
                            })
                            on_set=Callback::new(move |v: Option<Uuid>| {
                                ed.edit_att("", id, n, |a| {
                                    if let (Attachment::Video { chapters, .. }, Some(v)) = (a, v) {
                                        if let Some(c) = chapters.get_mut(i) {
                                            c.video = v;
                                        }
                                    }
                                })
                            })
                        />
                        <MediaField
                            kinds=ed.kinds
                            label="Voice-over (optional)"
                            accept=Accept::Audio
                            remove_label="Remove voice-over"
                            value=Signal::derive(move || {
                                ed.read_att(id, n, |a| match a {
                                        Attachment::Video { chapters, .. } => chapters.get(i).and_then(|c| c.voice_over),
                                        _ => None,
                                    })
                                    .flatten()
                            })
                            on_set=Callback::new(move |v: Option<Uuid>| {
                                ed.edit_att("", id, n, |a| {
                                    if let Attachment::Video { chapters, .. } = a {
                                        if let Some(c) = chapters.get_mut(i) {
                                            c.voice_over = v;
                                        }
                                    }
                                })
                            })
                        />
                        <Text
                            label="Captions / transcript"
                            multiline=true
                            value=chapter(i, "transcript")
                            on_set=Callback::new(move |v: String| {
                                ed.edit_att("chapter_transcript", id, n, |a| {
                                    if let Attachment::Video { chapters, .. } = a {
                                        if let Some(c) = chapters.get_mut(i) {
                                            c.transcript = v;
                                        }
                                    }
                                })
                            })
                        />
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit_att("", id, n, |a| {
                                    if let Attachment::Video { chapters, .. } = a {
                                        if i < chapters.len() {
                                            chapters.remove(i);
                                        }
                                    }
                                })
                            }
                        >
                            "Remove chapter"
                        </crate::ui::Button>
                    </div>
                }
            })
            .collect_view()
    };
    // An empty slot: a film becomes the first chapter, a picture joins the item's pictures.
    let slot = RwSignal::new(None::<Uuid>);
    let empty_slot = move || {
        (count.get() == 0).then(|| {
            view! {
                <MediaField
                    kinds=ed.kinds
                    label="Add picture or video"
                    accept=Accept::Any
                    value=slot
                    on_set=Callback::new(move |v: Option<Uuid>| {
                        let Some(media) = v else { return };
                        if ed.kinds.with_untracked(|k| k.is_video(media)) {
                            ed.edit_att("", id, n, |a| {
                                if let Attachment::Video { chapters, .. } = a {
                                    let mut chapter = model::new_chapter();
                                    chapter.video = media;
                                    chapters.push(chapter);
                                }
                            });
                        } else {
                            ed.edit_detail("", id, |d| {
                                d.media.push(MediaRef { id: media, headline: String::new(), caption: String::new(), voice_over: None, title: String::new(), rotate: 0, map: None })
                            });
                        }
                        slot.set(None);
                    })
                />
            }
        })
    };
    view! {
        {move || (count.get() == 0).then(|| view! { <p class="fx-hint">"Choose a video first"</p> })}
        {empty_slot}
        <Check
            label="Play the next chapter automatically"
            checked=Signal::derive(move || {
                ed.read_att(id, n, |a| matches!(a, Attachment::Video { auto_advance: true, .. })).unwrap_or(false)
            })
            on_set=Callback::new(move |v| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Video { auto_advance, .. } = a {
                        *auto_advance = v;
                    }
                })
            })
        />
        <h3 class="fx-props-sub">"Chapters"</h3>
        <div class="fx-props-group">{rows}</div>
        <crate::ui::Button
            on:click=move |_| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Video { chapters, .. } = a {
                        chapters.push(model::new_chapter());
                    }
                })
            }
        >
            "Add chapter"
        </crate::ui::Button>
    }
}

#[component]
fn TouchProps(ed: Editor, id: Uuid, n: usize) -> impl IntoView {
    let pad_points = Signal::derive(move || {
        ed.read_att(id, n, |a| match a {
            Attachment::Touchpoints { points, .. } => points.iter().map(|p| p.at).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
    });
    let pad_image = Signal::derive(move || {
        ed.read_att(id, n, |a| match a {
            Attachment::Touchpoints { image, .. } => *image,
            _ => None,
        })
        .flatten()
    });
    let count = Memo::new(move |_| {
        ed.read_att(id, n, |a| match a {
            Attachment::Touchpoints { points, .. } => points.len(),
            _ => 0,
        })
        .unwrap_or(0)
    });
    let text = move |i: usize, title: bool| -> Signal<String> {
        Signal::derive(move || {
            ed.read_att(id, n, |a| match a {
                Attachment::Touchpoints { points, .. } => points.get(i).map(|p| {
                    if title {
                        p.title.clone()
                    } else {
                        p.body.clone()
                    }
                }),
                _ => None,
            })
            .flatten()
            .unwrap_or_default()
        })
    };
    let rows = move || {
        (0..count.get())
            .map(|i| {
                view! {
                    <div class="fx-list-row">
                        {point_fields(
                            ed,
                            id,
                            n,
                            i,
                            |a, i| match a {
                                Attachment::Touchpoints { points, .. } => points.get(i).map(|p| p.at),
                                _ => None,
                            },
                            |a, i, p| {
                                if let Attachment::Touchpoints { points, .. } = a {
                                    if let Some(x) = points.get_mut(i) {
                                        x.at = p;
                                    }
                                }
                            },
                        )}
                        <Text
                            label="Title"
                            value=text(i, true)
                            on_set=Callback::new(move |v: String| {
                                ed.edit_att("tp_title", id, n, |a| {
                                    if let Attachment::Touchpoints { points, .. } = a {
                                        if let Some(p) = points.get_mut(i) {
                                            p.title = v;
                                        }
                                    }
                                })
                            })
                        />
                        <Text
                            label="Text"
                            multiline=true
                            value=text(i, false)
                            on_set=Callback::new(move |v: String| {
                                ed.edit_att("tp_body", id, n, |a| {
                                    if let Attachment::Touchpoints { points, .. } = a {
                                        if let Some(p) = points.get_mut(i) {
                                            p.body = v;
                                        }
                                    }
                                })
                            })
                        />
                        <crate::ui::Button
                            on:click=move |_| {
                                ed.edit_att("", id, n, |a| {
                                    if let Attachment::Touchpoints { points, .. } = a {
                                        if i < points.len() {
                                            points.remove(i);
                                        }
                                    }
                                })
                            }
                        >
                            "Remove touchpoint"
                        </crate::ui::Button>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <MediaField
            kinds=ed.kinds
            label="Image"
            accept=Accept::Image
            value=Signal::derive(move || {
                ed.read_att(id, n, |a| match a {
                        Attachment::Touchpoints { image, .. } => *image,
                        _ => None,
                    })
                    .flatten()
            })
            on_set=Callback::new(move |v: Option<Uuid>| {
                ed.edit_att("", id, n, |a| {
                    if let Attachment::Touchpoints { image, .. } = a {
                        *image = v;
                    }
                })
            })
        />
        <Show
            when=move || pad_image.get().is_some()
            fallback=|| view! { <p class="fx-hint">"Add an image to place touchpoints"</p> }
        >
            <PointPad
                image=pad_image
                points=pad_points
                join=Join::None
                on_move=Callback::new(move |(i, p): (usize, Point)| {
                    ed.edit_att(
                        "drag",
                        id,
                        n,
                        |a| {
                            if let Attachment::Touchpoints { points, .. } = a {
                                if let Some(t) = points.get_mut(i) {
                                    t.at = p;
                                }
                            }
                        },
                    )
                })
                on_add=Callback::new(move |p: Point| {
                    ed.edit_att(
                        "",
                        id,
                        n,
                        |a| {
                            if let Attachment::Touchpoints { points, .. } = a {
                                let mut t = model::new_touchpoint();
                                t.at = p;
                                points.push(t);
                            }
                        },
                    )
                })
            />
            <h3 class="fx-props-sub">"Touchpoints"</h3>
            <p class="fx-hint">
                "Click the picture to add a touchpoint and drag it to move. Or type exact positions below."
            </p>
            <div class="fx-props-group">{rows}</div>
            <crate::ui::Button
                on:click=move |_| {
                    ed.edit_att("", id, n, |a| {
                        if let Attachment::Touchpoints { points, .. } = a {
                            points.push(model::new_touchpoint());
                        }
                    })
                }
            >
                "Add touchpoint"
            </crate::ui::Button>
        </Show>
    }
}

fn new_region() -> Region {
    Region {
        points: vec![],
        label: String::new(),
    }
}
