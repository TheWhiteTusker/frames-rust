use frames_core::MediaId;
use leptos::prelude::*;
use std::{collections::HashMap, sync::Arc};

pub fn media_url(id: MediaId) -> String {
    let url = api_url(&format!("/media/{id}"));
    if small_pictures() {
        format!("{url}?w=480")
    } else {
        url
    }
}

/// The full address of a server path. The server is the page's own unless the page names another
/// in `<meta name="frames-api-base" content="https://…">`.
pub fn api_url(path: &str) -> String {
    format!("{}{path}", api_base())
}

#[cfg(target_arch = "wasm32")]
fn api_base() -> String {
    thread_local! {
        static BASE: std::cell::OnceCell<String> = const { std::cell::OnceCell::new() };
    }
    BASE.with(|base| {
        base.get_or_init(|| {
            document()
                .query_selector("meta[name=frames-api-base]")
                .ok()
                .flatten()
                .and_then(|meta| meta.get_attribute("content"))
                .map(|url| url.trim_end_matches('/').to_string())
                .unwrap_or_default()
        })
        .clone()
    })
}

/// Tests run outside a browser, where there is no page to name a server.
#[cfg(not(target_arch = "wasm32"))]
fn api_base() -> String {
    String::new()
}

/// Marks everything drawn inside as a card picture: small copies, loaded when scrolled near, and
/// videos left still.
#[derive(Clone, Copy)]
struct Small;

pub(crate) fn small_pictures() -> bool {
    use_context::<Small>().is_some()
}

/// Draws its children with small pictures.
#[component]
pub fn SmallPictures<Chil>(children: TypedChildren<Chil>) -> impl IntoView
where
    Chil: IntoView + 'static,
{
    // A provider keeps it to what is inside; a plain `provide_context` would reach the neighbours.
    let children = children.into_inner();
    view! { <leptos::context::Provider value=Small>{children()}</leptos::context::Provider> }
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
    let small = small_pictures();
    if is_video && small {
        // The first frame, without fetching the whole video.
        view! {
            <video class=class src=format!("{src}#t=0.001") preload="metadata" prop:muted=true />
        }
        .into_any()
    } else if is_video {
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
        view! {
            <img class=class src=src alt="" draggable="false" loading=small.then_some("lazy") />
        }
        .into_any()
    }
}
