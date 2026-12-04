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
