//! A non-interactive picture of a frame, for gallery thumbnails. Same views as the player, drawn
//! once at the frame's own aspect ratio and scaled to fit (letterboxed) inside whatever box it is
//! placed in. Nothing in it can be focused, clicked or played.

use crate::layer::{FrameLook, Layer};
use crate::{
    items::{items_of, layout_of},
    media::MediaKinds,
    showcase::ShowState,
    stage::theme_vars,
    views::{Browse, Idle, ItemDetail},
};
use frames_core::InteractiveFrame;
use leptos::{
    html,
    prelude::*,
    wasm_bindgen::{closure::Closure, JsCast},
};
use send_wrapper::SendWrapper;
use std::sync::Arc;

/// The renderer's stylesheet. The player's `Stage` includes it itself; an app that only shows
/// `Still` frames puts this on the page once.
#[component]
pub fn Styles() -> impl IntoView {
    view! { <style>{crate::fonts::CSS}{crate::views::CSS}{crate::design::CSS}{crate::timeline::CSS}{crate::styled::CSS}{crate::pan::CSS}{crate::mapview::CSS}{crate::video::CSS}{crate::layer::CSS}{crate::showcase::CSS}{crate::touch::CSS}{crate::cases::CSS}{crate::welcome::CSS}{crate::deck::CSS}</style> }
}

/// The box a still is placed in and its size, measured again whenever it changes (window
/// resize, sidebar collapse...).
pub(crate) fn measured_area() -> (NodeRef<html::Div>, RwSignal<(f64, f64)>) {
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
    (area, size)
}

/// A screen a still can show.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum StillScreen {
    #[default]
    Main,
    Welcome,
    /// The details of the item at this position.
    Detail(usize),
}

#[component]
pub fn Still(
    frame: InteractiveFrame,
    #[prop(into)] title: String,
    #[prop(optional)] kinds: MediaKinds,
    /// Makes the thumbnail clickable: called with the position of the item that was clicked.
    #[prop(optional)]
    on_pick: Option<Callback<usize>>,
    #[prop(optional)] marked: Signal<Option<usize>>,
    /// A fixed zoom (1.0 = actual size); 0 fits the frame inside its box.
    #[prop(optional)]
    zoom: f64,
    /// Which of the frame's screens to draw.
    #[prop(optional)]
    screen: StillScreen,
) -> impl IntoView {
    provide_context(kinds);
    provide_context(FrameLook::new(
        &frame.theme,
        frame.width,
        frame.height,
        frame.text_styles.clone(),
    ));
    provide_context(frame.showcase.kind);
    provide_context(frame.wall.clone());
    provide_context(frame.welcome.clone());
    let zoom = (zoom > 0.0).then_some(zoom);
    let browse_theme = frame.item_theme();
    let look = frame.showcase;
    let idle = frame.idle.clone();
    let logo = frame.theme.logo;

    let InteractiveFrame {
        width,
        height,
        theme,
        main,
        heading,
        subtitle,
        layer: frame_layer,
        ..
    } = frame;
    let title = if heading.is_empty() { title } else { heading };
    let (is_timeline, filters, items) = items_of(&main);
    let style = layout_of(&main);
    let (filters, items) = (Arc::new(filters), Arc::new(items));
    let shows = ShowState::new();
    let cases = look.kind == frames_core::ShowKind::CaseStudies;
    if let StillScreen::Detail(ix) = screen {
        if cases {
            shows.at.set(ix as f64);
            shows.open.set(Some(ix));
        }
    }
    provide_context(shows);
    provide_context(crate::views::OnTimeline(is_timeline));
    let vars = format!(
        "{}{}",
        theme_vars(&theme),
        frames_core::ContentScale::of(width, height).css()
    );
    // The free-hand items of the screen being shown, and the colour they are over.
    let (layer, under) = match screen {
        StillScreen::Welcome => (
            idle.layer.clone(),
            if idle.slides.is_empty() {
                theme.background.clone()
            } else {
                "#101114".into()
            },
        ),
        StillScreen::Detail(ix) if ix < items.len() => {
            (items[ix].detail.layer.clone(), theme.background.clone())
        }
        _ => (frame_layer, theme.background.clone()),
    };

    let (area, size) = measured_area();

    // Design pixels per screen pixel, so editor controls can be sized for the person using them.
    let px = Signal::derive(move || {
        let (box_w, box_h) = size.get();
        let scale =
            zoom.unwrap_or_else(|| (box_w / f64::from(width)).min(box_h / f64::from(height)));
        if scale > 0.0 {
            1.0 / scale
        } else {
            1.0
        }
    });

    let layout = move || {
        let (box_w, box_h) = size.get();
        if box_w <= 0.0 || box_h <= 0.0 {
            return "visibility:hidden".to_string();
        }
        if let Some(z) = zoom {
            return format!(
                "width:{width}px;height:{height}px;left:0;top:0;transform:scale({z});{vars}--px:{:.3}px",
                px.get()
            );
        }
        let scale = (box_w / f64::from(width)).min(box_h / f64::from(height));
        let left = (box_w - f64::from(width) * scale) / 2.0;
        let top = (box_h - f64::from(height) * scale) / 2.0;
        format!(
            "width:{width}px;height:{height}px;left:{left}px;top:{top}px;transform:scale({scale});{vars}--px:{:.3}px",
            px.get()
        )
    };

    let interactive = on_pick.is_some() || crate::edit::edit_ctx().is_some();
    let area_style = zoom.map_or(String::new(), |_| "overflow:auto".to_string());
    let sizer = zoom.map_or(String::new(), |z| {
        format!(
            "position:relative;width:{}px;height:{}px",
            f64::from(width) * z,
            f64::from(height) * z
        )
    });
    view! {
        <div class="still-area" node_ref=area style=area_style>
            <div style=sizer>
            <div class="stage still" class:live=interactive style=layout inert=(!interactive).then_some("") aria-hidden=(!interactive).then_some("true")>
                {match screen {
                    StillScreen::Welcome => {
                        view! {
                            <Idle
                                slides=idle.slides
                                prompt=idle.prompt
                                logo
                                tick=RwSignal::new(0)
                                on_start=Callback::new(|()| {})
                            />
                        }
                            .into_any()
                    }
                    StillScreen::Detail(ix) if ix < items.len() && !cases => {
                        view! {
                            <ItemDetail
                                item=items[ix].clone()
                                attach=RwSignal::new(None)
                                on_close=Callback::new(|()| {})
                                place=(ix, items.len())
                                logo
                            />
                        }
                            .into_any()
                    }
                    _ => {
                        view! {
                <Browse
                    is_timeline
                    title=title
                    subtitle
                    filters
                    items
                    filter=RwSignal::new(None)
                    on_open=on_pick.unwrap_or_else(|| Callback::new(|_: usize| {}))
                    marked
                    width
                    height
                    style
                    theme=browse_theme.clone()
                    look
                />
                        }
                            .into_any()
                    }
                }}
                <Layer items=layer screen=under width height />
            </div>
            </div>
        </div>
    }
}
