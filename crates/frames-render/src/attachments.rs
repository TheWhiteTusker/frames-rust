//! What an item opens into: a map, a video with chapters, or touchpoints on an image.

use crate::{
    media::{media_url, MediaView},
    video::SlideVideo,
};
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

/// Leaves only what a screen can show: chapters that have their video, a video attachment with at
/// least one such chapter, and touchpoints that have their image.
pub(crate) fn screen_ready(attachments: &mut Vec<Attachment>) {
    attachments.retain_mut(|a| match a {
        Attachment::Video { chapters, .. } => {
            chapters.retain(|c| !c.video.is_nil());
            !chapters.is_empty()
        }
        Attachment::Touchpoints { image, .. } => image.is_some_and(|i| !i.is_nil()),
        Attachment::Map { .. } => true,
    });
}

#[component]
pub fn AttachmentView(
    attachment: Attachment,
    #[prop(into)] heading: String,
    on_close: Callback<()>,
) -> impl IntoView {
    let description = attachment.words().1.to_string();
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
            ..
        } => view! { <VideoView chapters auto_advance /> }.into_any(),
        Attachment::Touchpoints { image, points, .. } => {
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
            {(!description.is_empty()).then(|| view! { <p class="attach-desc">{description}</p> })}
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
    // Only the editor opens one without an image.
    if image.is_none_or(|i| i.is_nil()) {
        return view! { <p class="map-label">"Add an image to place touchpoints"</p> }.into_any();
    }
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
    .into_any()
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
                // Only the editor has a chapter without its video.
                if c.video.is_nil() {
                    return view! { <p class="map-label">"Choose a video first"</p> }.into_any();
                }
                let on_ended = Callback::new(move |()| {
                    if auto_advance && current.get_untracked() + 1 < count {
                        current.update(|i| *i += 1);
                    }
                });
                // With a voice-over, our own controls: the browser's would work the video's
                // sound, which is off, and leave the voice-over alone.
                if let Some(voice_over) = c.voice_over {
                    return view! {
                        <SlideVideo
                            id=c.video
                            voice_over=Some(voice_over)
                            swiped=StoredValue::new(false)
                            covered=Signal::derive(|| false)
                            autoplay=true
                            on_ended
                        />
                        <p class="transcript">{c.transcript.clone()}</p>
                    }
                    .into_any();
                }
                view! {
                    <video
                        class="chapter-video"
                        src=media_url(c.video)
                        autoplay=true
                        controls=true
                        on:ended=move |_| on_ended.run(())
                    />
                    <p class="transcript">{c.transcript.clone()}</p>
                }
                .into_any()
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

#[cfg(test)]
mod tests {
    use super::*;
    use frames_core::MediaId;

    #[test]
    fn screens_leave_out_unfinished_attachments() {
        let chapter = |video| Chapter {
            title: String::new(),
            video,
            voice_over: None,
            transcript: String::new(),
        };
        let video = |chapters| Attachment::Video {
            chapters,
            auto_advance: false,
            title: String::new(),
            description: String::new(),
        };
        let touch = |image| Attachment::Touchpoints {
            image,
            points: vec![],
            title: String::new(),
            description: String::new(),
        };
        let (none, film) = (MediaId::default(), MediaId::from_u128(7));
        let mut list = vec![
            video(vec![]),
            video(vec![chapter(none)]),
            video(vec![chapter(none), chapter(film)]),
            touch(None),
            touch(Some(film)),
        ];
        screen_ready(&mut list);
        assert_eq!(list.len(), 2);
        assert!(matches!(&list[0], Attachment::Video { chapters, .. } if chapters.len() == 1));
        assert!(matches!(&list[1], Attachment::Touchpoints { .. }));
    }
}
