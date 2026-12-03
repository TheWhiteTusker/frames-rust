//! The live preview beside the steps: the frame drawn at the chosen screen shape, filling in as
//! choices are made. It uses the same renderer as the gallery thumbnails and the player.

use super::{presets::shape_name, state::Wizard};
use frames_core::{Detail, FrameKind, InteractiveFrame, MainType, MainView, ShowcaseItem};
use frames_render::{EditOff, MediaKinds, Still};
use leptos::prelude::*;
use uuid::Uuid;

/// Theme values come from the database, so keep only characters a colour needs.
pub fn safe_css(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric() || " #.,()%-_".contains(*c))
        .collect()
}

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
                    id: Uuid::from_u128(u128::from(i) + 1),
                    cover: None,
                    filter: None,
                    detail: sample_detail("Sample item"),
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
pub fn Preview(w: Wizard) -> impl IntoView {
    let stage = move || {
        let (width, height) = w.size.get();
        let kind = w.kind.get();
        let title = {
            let name = w.name.get();
            if name.trim().is_empty() {
                "Your frame".to_string()
            } else {
                name
            }
        };
        match (kind, w.main_type.get()) {
            (Some(FrameKind::Interactive), Some(main)) => {
                let content = w.template.get().and_then(|id| {
                    w.templates.with(|t| match t {
                        Some(Ok(list)) => {
                            list.iter().find(|x| x.id == id).map(|x| x.content.clone())
                        }
                        _ => None,
                    })
                });
                let frame = framed(w, main, content.as_ref());
                view! {
                    <div class="fx-preview-fill">
                        <Still frame title kinds=MediaKinds::default() />
                    </div>
                }
                .into_any()
            }
            _ => {
                // Nothing to draw yet: the screen's shape in the brand's colours.
                let theme = w.theme();
                let style = format!(
                    "aspect-ratio:{width}/{height};background:{};color:{};border-radius:{}px",
                    safe_css(&theme.background),
                    safe_css(&theme.muted),
                    theme.radius.min(48) / 4,
                );
                let label = match kind {
                    Some(FrameKind::Design) => "Design page",
                    _ => "",
                };
                view! {
                    <div class="fx-preview-blank" style=style>
                        {label}
                    </div>
                }
                .into_any()
            }
        }
    };

    let caption = move || {
        let (width, height) = w.size.get();
        format!("{width} × {height} · {}", shape_name(width, height))
    };

    view! {
        <aside class="fx-wiz-preview" aria-label="Live preview">
            <div class="fx-preview-box">{stage}</div>
            <p class="fx-preview-caption">{caption}</p>
        </aside>
    }
}

/// The frame's size and look with one timeline style and placeholder items, for a style thumbnail.
pub fn style_sample(
    frame: &InteractiveFrame,
    layout: frames_core::TimelineLayout,
) -> InteractiveFrame {
    let mut sample = InteractiveFrame::new(
        MainType::Timeline,
        frame.width,
        frame.height,
        frame.theme.clone(),
    );
    if let MainView::Timeline {
        layout: l, events, ..
    } = &mut sample.main
    {
        *l = layout;
        *events = frames_core::placeholder_timeline(layout, 6);
    }
    sample
}

/// A still that is never editable, even when drawn inside the editor.
#[component]
pub fn PlainStill(frame: InteractiveFrame) -> impl IntoView {
    provide_context(EditOff);
    view! { <Still frame title="Timeline" kinds=MediaKinds::default() /> }
}
