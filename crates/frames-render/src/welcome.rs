//! Welcome screens: one screen greeting up to six guests, in three designs.

use crate::{
    edit::{edit_ctx, style_of, styled_text, EditText, Field, NodePath, ScreenText},
    items::Item,
    media::{media_url, MediaView},
};
use frames_core::{MediaId, Theme, Welcome, WelcomeDesign};
use leptos::prelude::*;
use std::{sync::Arc, time::Duration};

/// How long each of several guests stays up on Spotlight, in seconds.
const GUEST_SECS: u64 = 8;

#[derive(Clone)]
struct Guest {
    name: String,
    designation: String,
    company: String,
}

impl Guest {
    fn is_empty(&self) -> bool {
        [&self.name, &self.designation, &self.company]
            .iter()
            .all(|s| s.trim().is_empty())
    }
}

/// A picture shown whole, never cropped.
fn picture(id: MediaId, class: &'static str) -> AnyView {
    view! { <MediaView id class=class /> }.into_any()
}

/// A guest's words. Where `hints` is on (the editor and its pictures), what is still empty shows
/// in grey; on a screen it takes no room.
fn guest_words(guest: &Guest, id: uuid::Uuid, hints: bool) -> AnyView {
    let editing = edit_ctx().is_some();
    let part = |field: Field, value: &str, hint: &'static str, class: &'static str| {
        let value = value.trim().to_string();
        let path = NodePath::ItemField(id, field);
        if editing {
            Some(view! { <EditText path value placeholder=hint class /> }.into_any())
        } else if !value.is_empty() {
            let words = crate::edit::field_words(path, value);
            let part = crate::edit::part_of(path);
            Some(view! { <span class=class data-part=part>{words}</span> }.into_any())
        } else {
            hints.then(|| view! { <span class=format!("{class} wl-hint")>{hint}</span> }.into_any())
        }
    };
    let designation = part(
        Field::Designation,
        &guest.designation,
        "Designation",
        "wl-role",
    );
    let company = part(Field::Company, &guest.company, "Company", "wl-company");
    let dot = (designation.is_some() && company.is_some())
        .then(|| view! { <span class="wl-dot">" · "</span> });
    view! {
        {part(Field::Title, &guest.name, "Guest name", "wl-name")}
        <span class="wl-detail">{designation}{dot}{company}</span>
    }
    .into_any()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn welcome_main(
    welcome: Welcome,
    items: Arc<Vec<Item>>,
    theme: Theme,
    size: (u32, u32),
    marked: Signal<Option<usize>>,
    on_open: Callback<usize>,
    live: bool,
) -> AnyView {
    let (width, height) = size;
    let tall = height > width;
    let u = f64::from(width.min(height)) / 1080.0;
    let editing = edit_ctx().is_some();
    let hints = !live;
    let guests: Vec<(usize, uuid::Uuid, Guest)> = items
        .iter()
        .enumerate()
        .map(|(ix, i)| {
            let guest = Guest {
                name: i.detail.title.clone(),
                designation: i.detail.said.designation.clone(),
                company: i.detail.said.company.clone(),
            };
            (ix, i.id, guest)
        })
        .filter(|(_, _, g)| hints || !g.is_empty())
        .collect();
    let count = guests.len();
    // One guest, which the editor selects when clicked.
    let entry = move |ix: usize, id: uuid::Uuid, guest: &Guest, class: String, delay: f64| {
        view! {
            <div
                class=class
                class:wl-marked=move || editing && marked.get() == Some(ix)
                style=format!("animation-delay:{delay:.2}s")
                data-item=editing.then(|| id.to_string())
                data-pin=format!("item:{id}")
                on:click=move |e| {
                    if editing {
                        e.stop_propagation();
                        on_open.run(ix);
                    }
                }
            >
                {guest_words(guest, id, hints)}
            </div>
        }
        .into_any()
    };
    let headline = welcome.headline_for(&theme.brand_name);
    let headline = (editing || !headline.trim().is_empty()).then(|| {
        let path = NodePath::Screen(ScreenText::Headline);
        if editing {
            view! { <EditText path value=headline placeholder="Add a headline" class="wl-headline wl-in" /> }
                .into_any()
        } else {
            let words = styled_text(style_of(path), headline);
            let part = crate::edit::part_of(path);
            view! { <h1 class="wl-headline wl-in" data-part=part>{words}</h1> }.into_any()
        }
    });
    let line = welcome.line_shown().to_string();
    let line = (editing || !line.trim().is_empty()).then(|| {
        let path = NodePath::Screen(ScreenText::Line);
        if editing {
            view! { <EditText path value=line placeholder="Add a line" class="wl-line wl-in" /> }
                .into_any()
        } else {
            let words = styled_text(style_of(path), line);
            let part = crate::edit::part_of(path);
            view! { <p class="wl-line wl-in" data-part=part>{words}</p> }.into_any()
        }
    });
    let host = theme.logo.map(|id| picture(id, "wl-logo"));
    let client = match welcome.client_logo {
        Some(id) => Some(picture(id, "wl-logo")),
        None => hints
            .then(|| view! { <span class="wl-logo-empty wl-hint">"Client logo"</span> }.into_any()),
    };
    let style = format!("--wu:{u}px");
    let shape = if tall { " wl-tall" } else { "" };
    let size_class = match count {
        0..=2 => "wl-few",
        3..=4 => "wl-some",
        _ => "wl-many",
    };

    match welcome.design {
        WelcomeDesign::Spotlight => {
            let at = RwSignal::new(0usize);
            if live && count > 1 {
                if let Ok(timer) = set_interval_with_handle(
                    move || at.update(|n| *n = (*n + 1) % count),
                    Duration::from_secs(GUEST_SECS),
                ) {
                    on_cleanup(move || timer.clear());
                }
            }
            // In the editor the selected guest is the one up.
            let up = move |place: usize, ix: usize| match marked.get() {
                Some(m) if !live => m == ix,
                _ => at.get() == place,
            };
            let all = guests
                .iter()
                .enumerate()
                .map(|(place, (ix, id, guest))| {
                    let ix = *ix;
                    let inner = entry(ix, *id, guest, "wl-guest".into(), 0.0);
                    view! { <div class="wl-slot" class:wl-up=move || up(place, ix)>{inner}</div> }
                })
                .collect_view();
            let behind = welcome.background.map(|id| {
                let src = media_url(id);
                view! {
                    <img class="wl-blur" src=src alt="" />
                    {picture(id, "wl-whole")}
                }
            });
            view! {
                <div class=format!("wl wl-spot{shape}") style=style>
                    {behind}
                    <div class="wl-shade"></div>
                    <div class="wl-top">
                        <span>{host}</span>
                        <span>{client}</span>
                    </div>
                    <div class="wl-centre">
                        {headline}
                        <div class="wl-stack wl-in">{all}</div>
                        {line}
                    </div>
                </div>
            }
            .into_any()
        }
        WelcomeDesign::Split => {
            let list = guests
                .iter()
                .enumerate()
                .map(|(place, (ix, id, guest))| {
                    let delay = 0.1 * place as f64;
                    entry(*ix, *id, guest, "wl-guest wl-in".into(), delay)
                })
                .collect_view();
            let behind = welcome.background.map(|id| picture(id, "wl-whole"));
            view! {
                <div class=format!("wl wl-split {size_class}{shape}") style=style>
                    <div class="wl-panel">
                        <div class="wl-panel-logo">{client}</div>
                        <div class="wl-panel-words">
                            {headline}
                            <div class="wl-list">{list}</div>
                            {line}
                        </div>
                        <div class="wl-panel-logo">{host}</div>
                    </div>
                    <div class="wl-side">{behind}</div>
                </div>
            }
            .into_any()
        }
        WelcomeDesign::Together => {
            let list = guests
                .iter()
                .enumerate()
                .map(|(place, (ix, id, guest))| {
                    let delay = 0.4 + 0.5 * place as f64;
                    entry(*ix, *id, guest, "wl-guest wl-in".into(), delay)
                })
                .collect_view();
            let cross = client
                .is_some()
                .then(|| view! { <span class="wl-cross">"×"</span> });
            view! {
                <div class=format!("wl wl-together {size_class}{shape}") style=style>
                    <div class="wl-lockup wl-in">{host}{cross}{client}</div>
                    {headline}
                    <div class="wl-list">{list}</div>
                    {line}
                </div>
            }
            .into_any()
        }
    }
}

pub(crate) const CSS: &str = r#"
.stage .wl{position:absolute;inset:0;overflow:hidden;font-family:var(--font-body);background:var(--bg);color:var(--on-bg)}
.stage .wl *{box-sizing:border-box}
.stage .wl-headline{margin:0;font-family:var(--font-heading);font-weight:700;font-size:calc(var(--wu) * 54);line-height:1.15;overflow-wrap:anywhere}
.stage .wl-line{margin:0;font-weight:300;font-size:calc(var(--wu) * 30);line-height:1.4;max-width:calc(var(--wu) * 1100);overflow-wrap:anywhere}
.stage .wl-guest{display:flex;flex-direction:column;align-items:center;gap:calc(var(--wu) * 8);min-width:0;overflow-wrap:anywhere}
.stage .wl-name{font-family:var(--font-heading);font-weight:700;line-height:1.1}
.stage .wl-detail{display:block;line-height:1.3}
.stage .wl-hint{opacity:.55}
.stage .wl-detail .tl2-field{display:inline-block}
.stage .wl-headline.tl2-field,.stage .wl-line.tl2-field{min-width:8em}
.stage .wl-marked{outline:calc(var(--wu) * 4) dashed currentColor;outline-offset:calc(var(--wu) * 6)}
.stage .wl-logo{max-width:calc(var(--wu) * 280);max-height:calc(var(--wu) * 110);object-fit:contain;display:block}
.stage .wl-logo-empty{display:block;padding:calc(var(--wu) * 26) calc(var(--wu) * 36);border:calc(var(--wu) * 2) dashed currentColor;font-size:calc(var(--wu) * 24)}
.stage .wl-whole{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.stage .wl-blur{position:absolute;inset:-6%;width:112%;height:112%;object-fit:cover;filter:blur(40px)}
@keyframes wl-in{from{opacity:0;transform:translateY(calc(var(--wu) * 24))}to{opacity:1;transform:none}}
.stage:not(.still) .wl-in{animation:wl-in .8s ease-out both}

.stage .wl-spot{color:#fff;background:#101114}
.stage .wl-shade{position:absolute;inset:0;background:rgba(0,0,0,.62)}
.stage .wl-top{position:absolute;left:calc(var(--wu) * 64);right:calc(var(--wu) * 64);top:calc(var(--wu) * 56);bottom:calc(var(--wu) * 56);display:flex;justify-content:space-between;align-items:flex-start;pointer-events:none}
.stage .wl-top>span:first-child{align-self:flex-end}
.stage .wl-centre{position:absolute;inset:calc(var(--wu) * 190) calc(var(--wu) * 80);display:flex;flex-direction:column;align-items:center;justify-content:center;gap:calc(var(--wu) * 44);text-align:center}
.stage .wl-stack{display:grid;justify-items:center;width:100%}
.stage .wl-slot{grid-area:1/1;max-width:100%;opacity:0;pointer-events:none;transition:opacity 1s ease}
.stage .wl-slot.wl-up{opacity:1;pointer-events:auto}
.stage .wl-spot .wl-name{font-size:calc(var(--wu) * 128)}
.stage .wl-spot .wl-detail{font-size:calc(var(--wu) * 38)}

.stage .wl-split{display:flex}
.stage .wl-split.wl-tall{flex-direction:column}
.stage .wl-panel{flex:0 0 45%;min-width:0;min-height:0;display:flex;flex-direction:column;justify-content:space-between;gap:calc(var(--wu) * 24);padding:calc(var(--wu) * 56) calc(var(--wu) * 64);background:var(--accent);color:var(--on-accent)}
.stage .wl-panel-logo{min-height:calc(var(--wu) * 80)}
.stage .wl-panel-words{display:flex;flex-direction:column;gap:calc(var(--wu) * 22);min-height:0}
.stage .wl-side{flex:1;position:relative;min-width:0;min-height:0;background:var(--accent)}
.stage .wl-split .wl-list{display:flex;flex-direction:column;gap:calc(var(--wu) * 22)}
.stage .wl-split .wl-guest{align-items:flex-start;gap:calc(var(--wu) * 4)}
.stage .wl-split .wl-line{margin-top:calc(var(--wu) * 12)}
.stage .wl-split .wl-name{font-size:calc(var(--wu) * 58)}
.stage .wl-split .wl-detail{font-size:calc(var(--wu) * 30)}
.stage .wl-split.wl-some .wl-name{font-size:calc(var(--wu) * 44)}
.stage .wl-split.wl-some .wl-detail{font-size:calc(var(--wu) * 26)}
.stage .wl-split.wl-many .wl-name{font-size:calc(var(--wu) * 34)}
.stage .wl-split.wl-many .wl-detail{font-size:calc(var(--wu) * 24)}
.stage .wl-split.wl-many .wl-list{gap:calc(var(--wu) * 14)}
.stage .wl-split.wl-many .wl-headline{font-size:calc(var(--wu) * 44)}
.stage .wl-split.wl-many .wl-line{font-size:calc(var(--wu) * 26)}
.stage .wl-split.wl-tall .wl-panel{padding:calc(var(--wu) * 36) calc(var(--wu) * 56);gap:calc(var(--wu) * 12)}
.stage .wl-split.wl-tall.wl-some .wl-list,.stage .wl-split.wl-tall.wl-many .wl-list{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}

.stage .wl-together{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:calc(var(--wu) * 48);padding:calc(var(--wu) * 72);text-align:center}
.stage .wl-lockup{display:flex;align-items:center;justify-content:center;gap:calc(var(--wu) * 48)}
.stage .wl-cross{font-size:calc(var(--wu) * 48);font-weight:300}
.stage .wl-together .wl-list{display:flex;flex-wrap:wrap;justify-content:center;gap:calc(var(--wu) * 36) calc(var(--wu) * 56);width:100%}
.stage .wl-together .wl-guest{max-width:100%}
.stage .wl-together .wl-name{font-size:calc(var(--wu) * 72)}
.stage .wl-together .wl-detail{font-size:calc(var(--wu) * 30)}
.stage .wl-together.wl-some .wl-guest,.stage .wl-together.wl-many .wl-guest{flex:0 1 calc(33.3% - var(--wu) * 40)}
.stage .wl-together.wl-some .wl-name{font-size:calc(var(--wu) * 54)}
.stage .wl-together.wl-many .wl-name{font-size:calc(var(--wu) * 44)}
.stage .wl-together.wl-many .wl-detail{font-size:calc(var(--wu) * 26)}
.stage .wl-together.wl-tall.wl-some .wl-guest,.stage .wl-together.wl-tall.wl-many .wl-guest{flex-basis:calc(50% - var(--wu) * 32)}
"#;
