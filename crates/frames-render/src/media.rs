use frames_core::MediaId;
use leptos::prelude::*;
use std::{collections::HashMap, sync::Arc};

pub fn media_url(id: MediaId) -> String {
    format!("/media/{id}")
}

/// Which media ids are video, from the media library's mime types. Unknown ids are images.
#[derive(Clone, Default)]
pub struct MediaKinds(pub Arc<HashMap<MediaId, String>>);

impl MediaKinds {
    pub fn is_video(&self, id: MediaId) -> bool {
        self.0.get(&id).is_some_and(|m| m.starts_with("video/"))
    }
}

/// `MediaView` turned by `rotate` degrees, still shown whole. `class` goes on the box it fills,
/// which has to get its size from the layout around it.
#[component]
pub fn Turned(id: MediaId, rotate: u16, #[prop(into)] class: String) -> impl IntoView {
    if rotate.is_multiple_of(360) {
        return view! { <MediaView id class /> }.into_any();
    }
    view! {
        <div class=format!("{class} {}", turn_class(rotate)) style=format!("--turn:{rotate}deg")>
            <MediaView id />
        </div>
    }
    .into_any()
}

/// The classes of a box whose picture or video is turned.
pub(crate) fn turn_class(rotate: u16) -> &'static str {
    match rotate % 360 {
        0 => "",
        180 => "turned",
        _ => "turned turned-side",
    }
}

/// Provided under Auto-play: while it runs, an item's video plays once and says when it is over.
#[derive(Clone, Copy)]
pub(crate) struct PlayOnce {
    pub ended: Callback<()>,
    pub running: Signal<bool>,
}

/// An image, or a muted looping video, by the media's type.
#[component]
pub fn MediaView(id: MediaId, #[prop(optional, into)] class: String) -> impl IntoView {
    let is_video = use_context::<MediaKinds>().is_some_and(|k| k.is_video(id));
    let src = media_url(id);
    if is_video {
        view! {
            <video
                class=class
                src=src
                autoplay=true
                loop=true
                prop:muted=true
                playsinline=""
            />
        }
        .into_any()
    } else {
        view! { <img class=class src=src alt="" draggable="false" /> }.into_any()
    }
}
