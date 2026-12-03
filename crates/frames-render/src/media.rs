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

/// Provided around an item opened by Auto-play: its video plays once and says when it is over.
#[derive(Clone, Copy)]
pub(crate) struct PlayOnce(pub Callback<()>);

/// An image, or a muted looping video, by the media's type.
#[component]
pub fn MediaView(
    id: MediaId,
    #[prop(optional, into)] class: String,
    #[prop(optional)] controls: bool,
) -> impl IntoView {
    let is_video = use_context::<MediaKinds>().is_some_and(|k| k.is_video(id));
    let src = media_url(id);
    if is_video {
        // Only the large picture in an item's details (the one with controls) is waited for.
        let once = use_context::<PlayOnce>().filter(|_| controls);
        view! {
            <video
                class=class
                src=src
                autoplay=true
                loop=once.is_none()
                controls=controls
                prop:muted=true
                playsinline=""
                on:ended=move |_| {
                    if let Some(PlayOnce(ended)) = once {
                        ended.run(());
                    }
                }
            />
        }
        .into_any()
    } else {
        view! { <img class=class src=src alt="" draggable="false" /> }.into_any()
    }
}
