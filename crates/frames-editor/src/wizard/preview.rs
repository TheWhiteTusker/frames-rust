//! The live preview beside the steps: the frame drawn at the chosen screen shape, filling in as
//! choices are made. It uses the same renderer as the gallery thumbnails and the player.

use super::{presets::shape_name, state::Wizard};
use crate::templates::open_preview_window;
use frames_core::{Detail, FrameKind, InteractiveFrame, MainType, MainView, ShowcaseItem};
use frames_render::{media_url, theme_vars, MediaKinds, Still};
use leptos::prelude::*;
use uuid::Uuid;

fn sample_detail(title: &str) -> Detail {
    Detail {
        title: title.to_string(),
        subtitle: "A short description".to_string(),
        ..Detail::default()
    }
}

/// A new frame has no items yet, so the preview shows a few samples (they are not saved).
pub fn with_samples(mut frame: InteractiveFrame) -> InteractiveFrame {
    match &mut frame.main {
        MainView::Timeline { events, layout, .. } if events.is_empty() => {
            *events = frames_core::placeholder_timeline(*layout, 6);
        }
        MainView::Showcase { items, .. } if items.is_empty() => {
            for i in 0..6u32 {
                items.push(ShowcaseItem {
                    text: String::new(),
                    picture_focus: Default::default(),
                    cover_rotate: 0,
                    more_filters: Vec::new(),
                    id: Uuid::from_u128(u128::from(i) + 1),
                    cover: None,
                    filter: None,
                    detail: sample_detail("Sample section"),
                });
            }
        }
        _ => {}
    }
    frame
}

/// A template's frame (or an empty one) at the chosen size and look, ready to draw.
pub fn framed(w: Wizard, main: MainType, content: Option<&serde_json::Value>) -> InteractiveFrame {
    let (width, height) = w.size.get();
    themed(content, main, width, height, w.theme())
}

/// Template content at a given size and look, with sample items if it has none.
pub fn themed(
    content: Option<&serde_json::Value>,
    main: MainType,
    width: u32,
    height: u32,
    theme: frames_core::Theme,
) -> InteractiveFrame {
    let mut frame = content
        .and_then(|c| serde_json::from_value::<InteractiveFrame>(c.clone()).ok())
        .filter(|f| f.main_type() == main)
        .unwrap_or_else(|| InteractiveFrame::new(main, width, height, theme.clone()));
    frame.width = width;
    frame.height = height;
    frame.theme = theme;
    with_samples(frame)
}

#[component]
pub fn Preview(
    w: Wizard,
    /// On the template step a click opens the chosen template in its own window.
    #[prop(into)]
    opens: Signal<bool>,
) -> impl IntoView {
    let chosen = move || {
        let id = w.template.get()?;
        w.templates.with(|t| match t {
            Some(Ok(list)) => list.iter().find(|x| x.id == id).cloned(),
            _ => None,
        })
    };
    let stage = move || {
        let (width, height) = w.size.get();
        // A frame is drawn only once there is a style to draw: a layout and one of its templates.
        // Design pages start empty.
        let chosen = w
            .main_type
            .get()
            .filter(|_| w.kind.get() == Some(FrameKind::Interactive) && !w.blank.get())
            .zip(w.template.get());
        let content = chosen.and_then(|(main, id)| {
            w.templates.with(|t| match t {
                Some(Ok(list)) => list
                    .iter()
                    .find(|x| x.id == id)
                    .map(|x| (main, x.content.clone())),
                _ => None,
            })
        });
        match content {
            Some((main, content)) => {
                let name = w.name.get();
                let title = if name.trim().is_empty() {
                    "Your frame".to_string()
                } else {
                    name
                };
                let frame = framed(w, main, Some(&content));
                view! {
                    <div class="fx-preview-fill">
                        <Still frame title kinds=MediaKinds::default() />
                    </div>
                }
                .into_any()
            }
            None => {
                // The screen's shape with the chosen brand: its background, logo at the top right
                // and a heading in its font. Without a brand, a neutral card.
                let shape = format!("aspect-ratio:{width}/{height}");
                if w.brand.get().is_none() {
                    return view! { <div class="fx-preview-blank" style=shape></div> }.into_any();
                }
                let theme = w.theme();
                let style = format!("{shape};{}background:var(--bg)", theme_vars(&theme));
                view! {
                    <div class="fx-preview-blank branded" style=style>
                        {theme.logo.map(|id| view! { <img src=media_url(id) alt="" /> })}
                        <span>"Heading"</span>
                    </div>
                }
                .into_any()
            }
        }
    };
    // A tall screen has a tall card, as high as a wide screen's card is allowed to be.
    let card = move || {
        let (width, height) = w.size.get();
        if height > width {
            let ratio = f64::from(width) / f64::from(height);
            format!("width:calc(15rem * {ratio:.4});margin:0 auto;padding:0;overflow:hidden")
        } else {
            String::new()
        }
    };

    let caption = move || {
        let (width, height) = w.size.get();
        format!("{width} × {height} · {}", shape_name(width, height))
    };

    view! {
        <aside class="fx-wiz-preview" aria-label="Live preview">
            <div class="fx-preview-box" style=card>
                {stage}
                <Show when=move || opens.get() && chosen().is_some()>
                    <button
                        type="button"
                        class="fx-preview-open"
                        aria-label="Preview the chosen template"
                        title="Preview"
                        on:click=move |_| {
                            if let Some(t) = untrack(chosen) {
                                open_preview_window(&t, untrack(|| w.theme()), w.brand.get_untracked(), w.size.get_untracked())
                            }
                        }
                    ></button>
                </Show>
            </div>
            <p class="fx-preview-caption">{caption}</p>
        </aside>
    }
}
