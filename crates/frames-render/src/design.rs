//! Drawing Design frames: pages of text, pictures, video and shapes. `DesignPage` is the one
//! drawing routine; the thumbnail, the editor canvas and the player all use it.

use crate::{
    media::{media_url, MediaKinds},
    stage::{css_safe, theme_vars, Stage},
};
use frames_core::{Align, DesignFrame, Element, ElementKind, Interaction, Page, ShapeKind, Theme};
use leptos::{
    html,
    prelude::*,
    wasm_bindgen::{closure::Closure, JsCast},
};
use send_wrapper::SendWrapper;
use std::time::Duration;

pub const CSS: &str = r#"
.dz-page{position:absolute;inset:0;overflow:hidden;background:var(--bg);color:var(--text)}
.dz-bg{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.dz-bg-back{position:absolute;inset:0;overflow:hidden}
.dz-bg-back img{width:100%;height:100%;object-fit:cover;display:block;transform:scale(1.2);
  filter:blur(48px) brightness(.8)}
.dz-el{position:absolute;overflow:hidden}
.dz-text{white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.15;font-family:var(--font-body)}
.dz-text.dz-heading{font-family:var(--font-heading)}
.dz-media{width:100%;height:100%;display:block}
.dz-nav{position:absolute;bottom:40px;left:0;right:0;display:flex;justify-content:center;align-items:center;gap:28px;pointer-events:none}
.dz-nav>*{pointer-events:auto}
.stage .dz-arrow{width:96px;height:96px;border-radius:50%;border:0;background:var(--accent);color:var(--accent-text);font-size:44px;line-height:1}
.dz-arrow[disabled]{opacity:.3}
.dz-dots{display:flex;gap:16px}
.stage .dz-dot{width:20px;height:20px;border-radius:50%;border:0;padding:0;background:var(--muted);opacity:.5}
.dz-dot.on{background:var(--accent);opacity:1}
"#;

fn font_weight(bold: bool) -> &'static str {
    if bold {
        "700"
    } else {
        "400"
    }
}

fn element_view(e: &Element, live: bool) -> impl IntoView {
    let place = format!("left:{}%;top:{}%;width:{}%;height:{}%;", e.x, e.y, e.w, e.h);
    let inner = match &e.kind {
        ElementKind::Text {
            text,
            size,
            bold,
            align,
            color,
            heading,
        } => {
            let align = match align {
                Align::Left => "left",
                Align::Center => "center",
                Align::Right => "right",
            };
            let color = color
                .as_deref()
                .map(|c| format!("color:{};", css_safe(c)))
                .unwrap_or_default();
            let style = format!(
                "font-size:{size}px;font-weight:{};text-align:{align};{color}",
                font_weight(*bold)
            );
            view! {
                <div class="dz-text" class:dz-heading=*heading style=style>
                    {text.clone()}
                </div>
            }
            .into_any()
        }
        ElementKind::Image { media, radius } => {
            let style = format!("object-fit:contain;border-radius:{radius}px");
            match media {
                Some(id) => view! {
                    <img class="dz-media" src=media_url(*id) alt="" draggable="false" style=style />
                }
                .into_any(),
                None => ().into_any(),
            }
        }
        ElementKind::Video { media, looped } => {
            let style = "object-fit:contain";
            match media {
                Some(id) => view! {
                    <video
                        class="dz-media"
                        src=media_url(*id)
                        style=style
                        autoplay=live
                        loop=*looped
                        prop:muted=true
                        playsinline=""
                        preload="metadata"
                    />
                }
                .into_any(),
                None => ().into_any(),
            }
        }
        ElementKind::Shape {
            shape,
            fill,
            radius,
        } => {
            let radius = match shape {
                ShapeKind::Ellipse => "50%".to_string(),
                ShapeKind::Rect => format!("{radius}px"),
            };
            let style = format!(
                "width:100%;height:100%;background:{};border-radius:{radius}",
                css_safe(fill)
            );
            view! { <div style=style></div> }.into_any()
        }
    };
    view! { <div class="dz-el" style=place data-id=e.id.to_string()>{inner}</div> }
}

/// One page, filling the stage it is placed in. `live` lets videos play.
#[component]
pub fn DesignPage(page: Page, #[prop(optional)] live: bool) -> impl IntoView {
    let style = page
        .background
        .as_deref()
        .map(|c| format!("background:{}", css_safe(c)))
        .unwrap_or_default();
    let background = page.background_media.map(|id| {
        view! {
            <div class="dz-bg-back" aria-hidden="true">
                <img src=media_url(id) alt="" draggable="false" />
            </div>
            <img class="dz-bg" src=media_url(id) alt="" draggable="false" />
        }
    });
    let elements = page
        .elements
        .iter()
        .map(|e| element_view(e, live))
        .collect_view();
    view! {
        <div class="dz-page" style=style>
            {background} {elements}
        </div>
    }
}

/// Measures the box it is placed in and scales a width x height surface to fit inside it
/// (letterboxed). Shared by thumbnails and the editor canvas.
#[component]
pub fn Letterbox(
    width: u32,
    height: u32,
    theme: Theme,
    #[prop(optional)] inert: bool,
    children: Children,
) -> impl IntoView {
    let vars = theme_vars(&theme);
    let area = NodeRef::<html::Div>::new();
    let size = RwSignal::new((0.0f64, 0.0f64));
    Effect::new(move |_| {
        let Some(el) = area.get() else { return };
        let target = el.clone();
        let measure = move || {
            size.set((
                f64::from(target.client_width()),
                f64::from(target.client_height()),
            ));
        };
        measure();
        let callback = Closure::<dyn FnMut()>::new(measure);
        let Ok(observer) = web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) else {
            return;
        };
        observer.observe(&el);
        let guard = SendWrapper::new((observer, callback));
        on_cleanup(move || guard.0.disconnect());
    });
    let layout = move || {
        let (box_w, box_h) = size.get();
        if box_w <= 0.0 || box_h <= 0.0 {
            return "visibility:hidden".to_string();
        }
        let scale = (box_w / f64::from(width)).min(box_h / f64::from(height));
        let left = (box_w - f64::from(width) * scale) / 2.0;
        let top = (box_h - f64::from(height) * scale) / 2.0;
        format!(
            "width:{width}px;height:{height}px;left:{left}px;top:{top}px;transform:scale({scale});{vars}"
        )
    };
    view! {
        <div class="still-area" node_ref=area>
            <div
                class="stage still"
                style=layout
                inert=inert.then_some("")
                aria-hidden=inert.then_some("true")
            >
                {children()}
            </div>
        </div>
    }
}

/// A non-interactive picture of one page of a design, for gallery thumbnails.
#[component]
pub fn DesignStill(
    frame: DesignFrame,
    #[prop(optional)] page: usize,
    #[prop(optional)] kinds: MediaKinds,
) -> impl IntoView {
    provide_context(kinds);
    let DesignFrame {
        width,
        height,
        theme,
        mut pages,
        ..
    } = frame;
    let page = if pages.is_empty() {
        Page::new("")
    } else {
        let at = page.min(pages.len() - 1);
        pages.swap_remove(at)
    };
    view! {
        <Letterbox width height theme inert=true>
            <DesignPage page />
        </Letterbox>
    }
}

/// Plays a design on a screen: pages one after another.
#[component]
pub fn DesignPlayer(frame: DesignFrame, #[prop(optional)] kinds: MediaKinds) -> impl IntoView {
    provide_context(kinds);
    let DesignFrame {
        width,
        height,
        theme,
        pages,
        interaction,
        page_secs,
        ..
    } = frame;
    let pages = std::sync::Arc::new(pages);
    let count = pages.len().max(1);
    let at = RwSignal::new(0usize);
    let next = move || at.update(|a| *a = (*a + 1) % count);
    let prev = move || at.update(|a| *a = (*a + count - 1) % count);

    if interaction == Interaction::AutoPlay && count > 1 {
        let handle = set_interval_with_handle(next, Duration::from_secs(u64::from(page_secs))).ok();
        on_cleanup(move || {
            if let Some(h) = handle {
                h.clear();
            }
        });
    }
    window_event_listener(leptos::ev::keydown, move |e| match e.key().as_str() {
        "ArrowRight" | "PageDown" => {
            e.prevent_default();
            next();
        }
        "ArrowLeft" | "PageUp" => {
            e.prevent_default();
            prev();
        }
        _ => {}
    });

    // Swipe left or right to change page.
    let start = RwSignal::new(None::<i32>);
    let show_nav = interaction != Interaction::AutoPlay && count > 1;
    let page_view = {
        let pages = pages.clone();
        move || {
            let page = pages
                .get(at.get())
                .cloned()
                .unwrap_or_else(|| Page::new(""));
            view! { <DesignPage page live=true /> }
        }
    };
    let nav = move || {
        show_nav.then(|| {
            let dots = (0..count)
                .map(|i| {
                    view! {
                        <button
                            class="dz-dot"
                            class:on=move || at.get() == i
                            aria-label=format!("Page {}", i + 1)
                            on:click=move |_| at.set(i)
                        ></button>
                    }
                })
                .collect_view();
            view! {
                <div class="dz-nav">
                    <button class="dz-arrow" aria-label="Previous page" on:click=move |_| prev()>
                        "‹"
                    </button>
                    <div class="dz-dots">{dots}</div>
                    <button class="dz-arrow" aria-label="Next page" on:click=move |_| next()>
                        "›"
                    </button>
                </div>
            }
        })
    };

    view! {
        <Stage width height theme>
            <style>{CSS}</style>
            <div
                class="dz-root"
                style="position:absolute;inset:0"
                on:pointerdown=move |e| start.set(Some(e.client_x()))
                on:pointerup=move |e| {
                    if let Some(x0) = start.get_untracked() {
                        let dx = e.client_x() - x0;
                        if dx.abs() > 50 && show_nav {
                            if dx < 0 { next() } else { prev() }
                        }
                    }
                    start.set(None);
                }
            >
                {page_view} {nav}
            </div>
        </Stage>
    }
}
