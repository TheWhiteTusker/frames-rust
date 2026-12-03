//! What an item opens into: a map, a video with chapters, or touchpoints on an image.

use crate::media::{media_url, MediaView};
use frames_core::{Attachment, Chapter, MapMode, MediaId, Pin, Point, Region, Touchpoint};
use leptos::prelude::*;
use std::sync::Arc;

pub fn attachment_kind(a: &Attachment) -> &'static str {
    match a {
        Attachment::Map { .. } => "Map",
        Attachment::Video { .. } => "Video",
        Attachment::Touchpoints { .. } => "Touchpoints",
    }
}

#[component]
pub fn AttachmentView(
    attachment: Attachment,
    #[prop(into)] heading: String,
    on_close: Callback<()>,
) -> impl IntoView {
    let body = match attachment {
        Attachment::Map {
            image,
            mode,
            pins,
            regions,
        } => view! { <MapView image mode pins regions /> }.into_any(),
        Attachment::Video {
            chapters,
            auto_advance,
        } => view! { <VideoView chapters auto_advance /> }.into_any(),
        Attachment::Touchpoints { image, points } => {
            view! { <TouchpointsView image points /> }.into_any()
        }
    };
    view! {
        <div class="attach">
            <div class="attach-head">
                <button class="back" on:click=move |_| on_close.run(())>
                    "← Back"
                </button>
                <h2>{heading}</h2>
            </div>
            <div class="attach-body">{body}</div>
        </div>
    }
}

fn pos(p: Point) -> String {
    format!("left:{}%;top:{}%", p.x, p.y)
}

/// The image with a layer on top that uses the same 0 to 100 % coordinates as the content.
#[component]
fn Picture(image: Option<MediaId>, children: Children) -> impl IntoView {
    view! {
        <div class="map-frame">
            {image.map(|id| view! { <MediaView id class="map-img" /> })}
            <div class="map-layer">{children()}</div>
        </div>
    }
}

#[component]
fn MapView(
    image: Option<MediaId>,
    mode: MapMode,
    pins: Vec<Pin>,
    regions: Vec<Region>,
) -> impl IntoView {
    let selected = RwSignal::new(if mode == MapMode::Journey {
        Some(0usize)
    } else {
        None
    });
    let pins = Arc::new(pins);
    let regions = Arc::new(regions);

    let layer = match mode {
        MapMode::Regions => {
            let polys = regions
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let points = r
                        .points
                        .iter()
                        .map(|p| format!("{},{}", p.x, p.y))
                        .collect::<Vec<_>>()
                        .join(" ");
                    view! {
                        <polygon
                            class="region"
                            class:on=move || selected.get() == Some(i)
                            points=points
                            on:click=move |_| selected.set(Some(i))
                        />
                    }
                })
                .collect_view();
            view! {
                <svg class="regions" viewBox="0 0 100 100" preserveAspectRatio="none">
                    {polys}
                </svg>
            }
            .into_any()
        }
        MapMode::Pins | MapMode::Journey => {
            let path = (mode == MapMode::Journey).then(|| {
                let points = pins
                    .iter()
                    .map(|p| format!("{},{}", p.at.x, p.at.y))
                    .collect::<Vec<_>>()
                    .join(" ");
                view! {
                    <svg class="regions" viewBox="0 0 100 100" preserveAspectRatio="none">
                        <polyline class="route" points=points vector-effect="non-scaling-stroke" />
                    </svg>
                }
            });
            let dots = pins
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    view! {
                        <button
                            class="pin"
                            class:on=move || selected.get() == Some(i)
                            style=pos(p.at)
                            on:click=move |_| selected.set(Some(i))
                        >
                            {i + 1}
                        </button>
                    }
                })
                .collect_view();
            view! { {path} {dots} }.into_any()
        }
    };

    let label = {
        let (pins, regions) = (pins.clone(), regions.clone());
        move || {
            let text = selected.get().and_then(|i| match mode {
                MapMode::Regions => regions.get(i).map(|r| r.label.clone()),
                _ => pins.get(i).map(|p| p.label.clone()),
            });
            text.unwrap_or_else(|| "Tap a point on the map".to_string())
        }
    };

    // Regions are drawn as shapes, so also list them as buttons (reachable from a remote).
    let region_list = (mode == MapMode::Regions).then(|| {
        regions
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let name = r.label.clone();
                view! {
                    <button
                        class="chip"
                        class:on=move || selected.get() == Some(i)
                        on:click=move |_| selected.set(Some(i))
                    >
                        {name}
                    </button>
                }
            })
            .collect_view()
    });

    // Journey: step through the pins in order.
    let steps = (mode == MapMode::Journey).then(|| {
        let count = pins.len();
        view! {
            <button
                class="chip"
                on:click=move |_| {
                    selected.update(|s| *s = Some(s.unwrap_or(0).saturating_sub(1)))
                }
            >
                "Previous"
            </button>
            <button
                class="chip on"
                on:click=move |_| {
                    selected
                        .update(|s| {
                            *s = Some((s.unwrap_or(0) + 1).min(count.saturating_sub(1)))
                        })
                }
            >
                "Next"
            </button>
        }
    });

    view! {
        <div class="map-layout">
            <Picture image>{layer}</Picture>
            <div class="map-side">
                <div class="map-label">{label}</div>
                <div class="chips">{region_list} {steps}</div>
            </div>
        </div>
    }
}

#[component]
fn TouchpointsView(image: Option<MediaId>, points: Vec<Touchpoint>) -> impl IntoView {
    let selected = RwSignal::new(None::<usize>);
    let points = Arc::new(points);
    let dots = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            view! {
                <button
                    class="pin"
                    class:on=move || selected.get() == Some(i)
                    style=pos(p.at)
                    on:click=move |_| selected.set(Some(i))
                >
                    {i + 1}
                </button>
            }
        })
        .collect_view();
    let card = {
        let points = points.clone();
        move || match selected.get().and_then(|i| points.get(i)) {
            Some(p) => view! {
                <h3>{p.title.clone()}</h3>
                <p>{p.body.clone()}</p>
            }
            .into_any(),
            None => view! { <p class="map-label">"Tap a point on the image"</p> }.into_any(),
        }
    };
    view! {
        <div class="map-layout">
            <Picture image>{dots}</Picture>
            <div class="map-side touch-card">{card}</div>
        </div>
    }
}

#[component]
fn VideoView(chapters: Vec<Chapter>, auto_advance: bool) -> impl IntoView {
    let count = chapters.len();
    let chapters = Arc::new(chapters);
    let current = RwSignal::new(0usize);

    let player = {
        let chapters = chapters.clone();
        move || {
            chapters.get(current.get()).cloned().map(|c| {
                // With a voice-over the video's own sound is muted.
                let muted = c.voice_over.is_some();
                view! {
                    <video
                        class="chapter-video"
                        src=media_url(c.video)
                        autoplay=true
                        controls=true
                        prop:muted=muted
                        on:ended=move |_| {
                            if auto_advance && current.get_untracked() + 1 < count {
                                current.update(|i| *i += 1);
                            }
                        }
                    />
                    {c.voice_over.map(|id| view! { <audio src=media_url(id) autoplay=true /> })}
                    <p class="transcript">{c.transcript.clone()}</p>
                }
            })
        }
    };
    let list = chapters
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let title = c.title.clone();
            view! {
                <button
                    class="chip"
                    class:on=move || current.get() == i
                    on:click=move |_| current.set(i)
                >
                    {title}
                </button>
            }
        })
        .collect_view();

    view! {
        <div class="video-layout">
            <div class="video-main">{player}</div>
            <div class="chips">{list}</div>
        </div>
    }
}
