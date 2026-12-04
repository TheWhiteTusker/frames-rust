//! The right pane (the properties of the one selected part) and the contents of the rail panels.

use super::{
    fields::{Accept, Check, ColorInput, MediaField, MediaPicker, Num, Pick, Text},
    model,
    pad::{Join, PointPad},
    state::{Editor, Sel},
};
use crate::icons::Icon;
use frames_core::{
    Attachment, Filter, Interaction, LayerKind, MainView, MapMode, MediaRef, Pin, Point, Region,
};
use leptos::prelude::*;
use uuid::Uuid;

#[component]
pub fn Props(ed: Editor) -> impl IntoView {
    // Rebuilt only when the selection changes; the fields inside read the frame reactively.
    let sel = Memo::new(move |_| ed.valid_sel());
    let free = Memo::new(move |_| {
        let id = ed.layer.get()?;
        ed.frame.with(|f| {
            super::model::find_layer(f, id).map(|l| match l.kind {
                LayerKind::Text { .. } => "Text",
                LayerKind::Image { .. } => "Picture",
                LayerKind::Logo => "Logo",
                LayerKind::Shape { .. } => "Shape",
            })
        })
    });
    move || match sel.get() {
        _ if free.get().is_some() => view! {
            <h2 class="fx-props-title">{free.get()}</h2>
            <p class="fx-hint">
                "Drag to move it and use the corners to resize. Its options are above the canvas."
            </p>
        }
        .into_any(),
        Sel::Welcome => view! { <WelcomeProps ed /> }.into_any(),
        Sel::Main => view! { <MainProps ed /> }.into_any(),
        Sel::Item(id) => view! { <ItemProps ed id /> }.into_any(),
        Sel::Attach(id, n) => view! { <AttachProps ed id n /> }.into_any(),
    }
}

fn parse_point(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().map(|v| v.clamp(0.0, 100.0))
}

fn heading(text: &'static str) -> impl IntoView {
    view! { <h2 class="fx-props-title">{text}</h2> }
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
    if !ed.template {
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

// -------------------------------------------------------------- Settings

#[component]
pub fn SettingsPanel(ed: Editor) -> impl IntoView {
    let mode_options = vec![
        ("touch".to_string(), "Touch".to_string()),
        ("auto_play".to_string(), "Auto-play".to_string()),
        ("remote".to_string(), "Remote".to_string()),
    ];
    let mode_value = Signal::derive(move || {
        match ed.frame.with(|f| f.interaction) {
            Interaction::Touch => "touch",
            Interaction::AutoPlay => "auto_play",
            Interaction::Remote => "remote",
        }
        .to_string()
    });
    view! {
        <div class="fx-props-group">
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
            <Check
                label="Show item details in auto-play"
                checked=Signal::derive(move || ed.frame.with(|f| f.autoplay_show_details))
                on_set=Callback::new(move |v| ed.edit("", |f| f.autoplay_show_details = v))
            />
            <Check
                label="Welcome loop"
                checked=Signal::derive(move || !ed.frame.with(|f| f.idle.off))
                on_set=Callback::new(move |v: bool| ed.edit("", |f| f.idle.off = !v))
            />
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
            <span class="fx-label-text">"Extras items can have"</span>
            <Check
                label="Video"
                checked=Signal::derive(move || ed.frame.with(|f| f.extras.video))
                on_set=Callback::new(move |v| ed.edit("", |f| f.extras.video = v))
            />
            <Check
                label="Touchpoints"
                checked=Signal::derive(move || ed.frame.with(|f| f.extras.touchpoints))
                on_set=Callback::new(move |v| ed.edit("", |f| f.extras.touchpoints = v))
            />
        </div>
    }
}

// --------------------------------------------------------------- Welcome

#[component]
fn WelcomeProps(ed: Editor) -> impl IntoView {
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
                        <Text
                            label="Headline"
                            value=Signal::derive(move || {
                                ed.frame.with(|f| f.idle.slides.get(i).map(|s| s.headline.clone()).unwrap_or_default())
                            })
                            on_set=Callback::new(move |v: String| {
                                ed.edit("slide_headline", |f| {
                                    if let Some(s) = f.idle.slides.get_mut(i) {
                                        s.headline = v;
                                    }
                                })
                            })
                        />
                        <Text
                            label="Caption"
                            value=Signal::derive(move || {
                                ed.frame.with(|f| f.idle.slides.get(i).map(|s| s.caption.clone()).unwrap_or_default())
                            })
                            on_set=Callback::new(move |v: String| {
                                ed.edit("slide_caption", |f| {
                                    if let Some(s) = f.idle.slides.get_mut(i) {
                                        s.caption = v;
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
        {heading("Welcome loop")}
        <p class="fx-hint">"What the screen shows while nobody is using it."</p>
        {move || {
            ed.frame
                .with(|f| f.idle.off)
                .then(|| view! { <p class="fx-banner">"The welcome loop is off. Switch it on in Settings."</p> })
        }}
        <Text
            label="Prompt"
            value=Signal::derive(move || ed.frame.with(|f| f.idle.prompt.clone()))
            on_set=Callback::new(move |v: String| ed.edit("prompt", |f| f.idle.prompt = v))
        />
        <div class="fx-props-group">{slides}</div>
        <MediaField
            kinds=ed.kinds
            label="Add a slide"
            accept=Accept::Any
            value=new_slide
            on_set=Callback::new(move |id: Option<Uuid>| {
                if let Some(id) = id {
                    ed.edit("", |f| f.idle.slides.push(MediaRef { id, headline: String::new(), caption: String::new(), voice_over: None, map: None }));
                }
                new_slide.set(None);
            })
        />
    }
}

// ------------------------------------------------------------------ Main

/// The timeline's style, chosen from live thumbnails of every style on the frame's own size and
/// look. Switching is an ordinary edit (undoable) and never changes the items.
#[component]
pub fn StylePicker(ed: Editor) -> impl IntoView {
    let current = move || {
        ed.frame.with(|f| match &f.main {
            MainView::Timeline { layout, .. } => *layout,
            MainView::Showcase { .. } => frames_core::TimelineLayout::Cards,
        })
    };
    // The thumbnails are drawn like the built-in templates, in the template brand.
    let look = RwSignal::new(None::<frames_core::Theme>);
    leptos::task::spawn_local(async move {
        let theme = crate::api::template_look().await.ok().flatten();
        look.try_set(Some(theme.map(|t| t.theme).unwrap_or_default()));
    });
    let options = move || {
        let theme = look.get()?;
        Some(
            frames_core::TimelineLayout::ALL
                .into_iter()
                .map(|layout| {
                    let mut thumb = ed
                        .frame
                        .with_untracked(|f| crate::wizard::preview::style_sample(f, layout));
                    thumb.theme = theme.clone();
                    view! {
                        <button
                            type="button"
                            class="fx-style-opt"
                            class:on=move || current() == layout
                            aria-pressed=move || (current() == layout).to_string()
                            on:click=move |_| ed.edit("", |f| model::set_layout(f, layout))
                        >
                            <crate::wizard::preview::PlainStill frame=thumb />
                            <span>{layout.label()}</span>
                        </button>
                    }
                })
                .collect_view(),
        )
    };
    view! {
        <div class="fx-style-grid">{options}</div>
    }
}

#[component]
fn MainProps(ed: Editor) -> impl IntoView {
    let title = if ed
        .frame
        .with_untracked(|f| matches!(f.main, MainView::Timeline { .. }))
    {
        "Timeline"
    } else {
        "Showcase"
    };
    view! {
        <h2 class="fx-props-title">{title}</h2>
        <div class="fx-props-group">
            <Text
                label="Heading"
                value=Signal::derive(move || ed.frame.with(|f| f.heading.clone()))
                on_set=Callback::new(move |v: String| ed.edit("heading", |f| f.heading = v))
            />
            <Text
                label="Subtitle"
                value=Signal::derive(move || ed.frame.with(|f| f.subtitle.clone()))
                on_set=Callback::new(move |v: String| ed.edit("subtitle", |f| f.subtitle = v))
            />
        </div>
    }
}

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
        <p class="fx-hint">"Filters let visitors show only some items. Choose each item's filter on the right."</p>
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
            for i in items.iter_mut().filter(|i| i.filter == Some(gone)) {
                i.filter = None;
            }
        }
    }
}

// ------------------------------------------------------------------ Item

fn set_item_filter(f: &mut frames_core::InteractiveFrame, id: Uuid, value: Option<Uuid>) {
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

/// The label beside an item: its step number or year, or words of the author's own.
fn label_field(ed: Editor, id: Uuid) -> impl IntoView {
    let value = move || {
        ed.frame.with(|f| match &f.main {
            MainView::Timeline { events, .. } => events
                .iter()
                .find(|e| e.id == id)
                .map(|e| {
                    if e.date_label.is_empty() {
                        e.year.to_string()
                    } else {
                        e.date_label.clone()
                    }
                })
                .unwrap_or_default(),
            _ => String::new(),
        })
    };
    let state = Memo::new(move |_| ed.frame.with(|f| model::label_state(f, id)));
    let note = move || match state.get() {
        (true, _) => view! {
            <span class="fx-help">
                "Custom label · "
                <button
                    type="button"
                    class="fx-text-btn"
                    on:click=move |_| ed.edit("", |f| model::use_automatic_label(f, id))
                >
                    "Use automatic"
                </button>
            </span>
        }
        .into_any(),
        (false, true) => view! { <span class="fx-help">"Numbered automatically"</span> }.into_any(),
        _ => ().into_any(),
    };
    view! {
        <div class="fx-field">
            <label class="fx-label">
                <span class="fx-label-text">"Label"</span>
                <crate::ui::Input
                    prop:value=value
                    on:change=move |e| {
                        let text = event_target_value(&e);
                        ed.edit("label", |f| model::set_year_text(f, id, &text));
                    } {..} type="text" />
            </label>
            {note}
        </div>
    }
}

/// The item's pictures and videos as thumbnails with a "+" tile; click one to edit it.
#[component]
fn Pictures(ed: Editor, id: Uuid) -> impl IntoView {
    let open = RwSignal::new(None::<usize>);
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
    let tiles = move || {
        entries
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, (media, map))| {
                let src = format!("/media/{media}");
                let video = ed
                    .kinds
                    .with(|k| k.0.get(&media).is_some_and(|m| m.starts_with("video/")));
                let name = if map { "Map" } else if video { "Video" } else { "Picture" };
                view! {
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
                                open.set(None);
                                ed.edit_detail("", id, |d| model::move_media(d, from, i));
                            }
                        }
                        on:click=move |_| {
                            if map {
                                open.set(None);
                                mapping.set(Some(Some(i)));
                            } else {
                                open.update(|o| *o = if *o == Some(i) { None } else { Some(i) });
                            }
                        }
                    >
                        {if video {
                            view! { <video src=src preload="metadata" muted=true></video> }.into_any()
                        } else {
                            view! { <img src=src alt="" draggable="false" /> }.into_any()
                        }}
                        {map.then(|| view! { <span class="fx-tile-map">"Map"</span> })}
                    </button>
                }
            })
            .collect_view()
    };
    let editor = move || {
        let i = open.get().filter(|i| *i < entries.with(Vec::len))?;
        let is_video = entries.with(|e| {
            e.get(i).is_some_and(|(media, _)| {
                ed.kinds
                    .with(|k| k.0.get(media).is_some_and(|m| m.starts_with("video/")))
            })
        });
        let voice = is_video.then(|| {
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
        Some(view! {
            <div class="fx-list-row">
                <Text
                    label="Caption"
                    value=Signal::derive(move || {
                        ed.read_detail(id, |d| d.media.get(i).map(|m| m.caption.clone())).flatten().unwrap_or_default()
                    })
                    on_set=Callback::new(move |v: String| {
                        ed.edit_detail("media_caption", id, |d| {
                            if let Some(m) = d.media.get_mut(i) {
                                m.caption = v;
                            }
                        })
                    })
                />
                {voice}
                <crate::ui::Button
                    on:click=move |_| {
                        open.set(None);
                        ed.edit_detail("", id, |d| {
                            if i < d.media.len() {
                                d.media.remove(i);
                            }
                        })
                    }
                >
                    "Remove"
                </crate::ui::Button>
            </div>
        })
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
        {editor}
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
                        <super::map_dialog::MapDialog
                            ed
                            item=id
                            at
                            on_close=Callback::new(move |()| mapping.set(None))
                        />
                    }
                })
        }}
    }
}

#[component]
fn ItemProps(ed: Editor, id: Uuid) -> impl IntoView {
    let timeline = ed
        .frame
        .with_untracked(|f| matches!(f.main, MainView::Timeline { .. }));

    let filter_options = move || {
        let mut opts = vec![(String::new(), "No filter".to_string())];
        ed.frame.with(|f| {
            opts.extend(
                model::filters(f)
                    .iter()
                    .map(|x| (x.id.to_string(), x.label.clone())),
            );
        });
        opts
    };
    let filter_value = Signal::derive(move || {
        ed.frame.with(|f| {
            match &f.main {
                MainView::Timeline { events, .. } => {
                    events.iter().find(|e| e.id == id).and_then(|e| e.filter)
                }
                MainView::Showcase { items, .. } => {
                    items.iter().find(|i| i.id == id).and_then(|i| i.filter)
                }
            }
            .map(|x| x.to_string())
            .unwrap_or_default()
        })
    });

    let title = move || {
        view! {
            <Text
                label="Title"
                value=Signal::derive(move || ed.read_detail(id, |d| d.title.clone()).unwrap_or_default())
                on_set=Callback::new(move |v: String| ed.edit_detail("title", id, |d| d.title = v))
            />
        }
    };
    let attached = move || {
        ed.read_detail(id, |d| {
            d.attachments
                .iter()
                .map(model::attachment_name)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(n, name)| {
            view! {
                <crate::ui::Button on:click=move |_| ed.select(Sel::Attach(id, n))>
                    {format!("Edit {}", name.to_lowercase())}
                </crate::ui::Button>
            }
        })
        .collect_view()
    };
    // Every kind the item does not have yet; adding one switches that extra on.
    let add_buttons = move || {
        // Maps are added to an item's media now; the old map attachment can't be made any more.
        let all = frames_core::Extras {
            map: false,
            video: true,
            touchpoints: true,
        };
        ed.read_detail(id, |d| model::addable(all, d))
            .unwrap_or_default()
            .into_iter()
            .map(|kind| {
                let label = match kind {
                    "video" => "+ Video",
                    _ => "+ Touchpoints",
                };
                view! {
                    <crate::ui::Button
                        on:click=move |_| {
                            ed.edit(
                                "",
                                |f| match kind {
                                    "video" => f.extras.video = true,
                                    _ => f.extras.touchpoints = true,
                                },
                            );
                            model::add_attachment(ed, id, kind);
                        }
                    >
                        {label}
                    </crate::ui::Button>
                }
            })
            .collect_view()
    };

    view! {
        <h2 class="fx-props-title">"Item"</h2>
        <h3 class="fx-props-sub">{if timeline { "On the timeline" } else { "On the grid" }}</h3>
        <div class="fx-props-group">
            {if timeline {
                view! {
                    {label_field(ed, id)}
                    {title()}
                    <Text
                        label="Short line"
                        value=Signal::derive(move || {
                            ed.frame.with(|f| match &f.main {
                                MainView::Timeline { events, .. } => {
                                    events.iter().find(|e| e.id == id).map(|e| e.text.clone()).unwrap_or_default()
                                }
                                _ => String::new(),
                            })
                        })
                        on_set=Callback::new(move |v: String| ed.edit("text", |f| model::set_text(f, id, &v)))
                    />
                }
                    .into_any()
            } else {
                title().into_any()
            }}
            {move || {
                ed.frame
                    .with(|f| !model::filters(f).is_empty())
                    .then(|| {
                        view! {
                            <Pick
                                label="Filter"
                                value=filter_value
                                options=filter_options()
                                on_set=Callback::new(move |v: String| {
                                    ed.edit("", |f| set_item_filter(f, id, v.parse().ok()))
                                })
                            />
                        }
                    })
            }}
        </div>
        <h3 class="fx-props-sub">"When tapped"</h3>
        <div class="fx-props-group">
            <Text
                label="Subtitle"
                value=Signal::derive(move || ed.read_detail(id, |d| d.subtitle.clone()).unwrap_or_default())
                on_set=Callback::new(move |v: String| ed.edit_detail("subtitle", id, |d| d.subtitle = v))
            />
            <Text
                label="Longer text"
                multiline=true
                value=Signal::derive(move || ed.read_detail(id, |d| d.body.clone()).unwrap_or_default())
                on_set=Callback::new(move |v: String| ed.edit_detail("body", id, |d| d.body = v))
            />
        </div>
        <h3 class="fx-props-sub">"Pictures and videos"</h3>
        <Pictures ed id />
        <h3 class="fx-props-sub">"Attachments"</h3>
        <div class="fx-props-group fx-button-row">{attached} {add_buttons}</div>
        <crate::ui::Button
            kind=crate::ui::Kind::Text
            small=true
            danger=true
            class="fx-delete-item"
            attr:title="Delete item (Del)"
            on:click=move |_| {
                ed.edit("", |f| model::remove_item(f, id));
                ed.select(Sel::Main);
            }
        >
            <Icon name="trash" />
            "Delete item"
        </crate::ui::Button>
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
    view! {
        <h2 class="fx-props-title">{title}</h2>
        <crate::ui::Button on:click=move |_| ed.select(Sel::Item(id))>
            "Back to the item"
        </crate::ui::Button>
        {body}
        <crate::ui::Button danger=true
            on:click=move |_| {
                ed.edit_detail("", id, |d| {
                    if n < d.attachments.len() {
                        d.attachments.remove(n);
                    }
                });
                ed.select(Sel::Item(id));
            }
        >
            "Remove this attachment"
        </crate::ui::Button>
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
                                d.media.push(MediaRef { id: media, headline: String::new(), caption: String::new(), voice_over: None, map: None })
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
