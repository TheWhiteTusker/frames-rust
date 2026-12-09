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
pub fn Turned(
    id: MediaId,
    rotate: u16,
    #[prop(into)] class: String,
    /// Width over height of the box it fills, so a slanted picture is made small enough to stay whole.
    #[prop(optional)]
    aspect: Option<f64>,
    /// Rounded edges (a CSS length): the picture's own edges, not its box's.
    #[prop(optional, into)]
    corner: String,
    /// How see-through it is, 0 (solid) to 1.
    #[prop(default = 1.0)]
    opacity: f64,
) -> impl IntoView {
    if rotate.is_multiple_of(360) && corner.is_empty() && opacity >= 1.0 {
        return view! { <MediaView id class /> }.into_any();
    }
    let mut style = format!(
        "--turn:{rotate}deg;--fit:{:.4}",
        fit_scale(rotate, aspect.unwrap_or(1.0))
    );
    if !corner.is_empty() {
        style.push_str(&format!(";--corner:{corner}"));
    }
    if opacity < 1.0 {
        style.push_str(&format!(";opacity:{opacity}"));
    }
    view! {
        <div class=format!("{class} {}", turn_classes(rotate, !corner.is_empty())) style=style>
            <MediaView id />
        </div>
    }
    .into_any()
}

/// The classes of a box whose picture is turned, and maybe has rounded edges.
pub(crate) fn turn_classes(rotate: u16, round: bool) -> String {
    let base = match rotate % 360 {
        90 | 270 => "turned turned-side",
        _ => "turned",
    };
    if round {
        format!("{base} turned-round")
    } else {
        base.to_string()
    }
}

/// How much smaller a picture turned by `rotate` degrees must be drawn to stay inside a box that
/// is `aspect` times as wide as tall. Quarter turns are handled by swapping the sides instead.
pub(crate) fn fit_scale(rotate: u16, aspect: f64) -> f64 {
    if rotate.is_multiple_of(90) {
        return 1.0;
    }
    let (s, c) = f64::from(rotate % 360).to_radians().sin_cos();
    let (s, c) = (s.abs(), c.abs());
    let a = aspect.max(0.01);
    (a / (a * c + s)).min(1.0 / (a * s + c)).min(1.0)
}

/// The classes of a box whose picture or video is turned.
pub(crate) fn turn_class(rotate: u16) -> &'static str {
    match rotate % 360 {
        0 => "",
        90 | 270 => "turned turned-side",
        _ => "turned",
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

#[cfg(test)]
mod turn_tests {
    use super::fit_scale;

    #[test]
    fn a_slanted_picture_fits_inside_its_box() {
        assert_eq!(fit_scale(0, 2.0), 1.0);
        // 45 degrees, square box: the corners reach 1.414 times as far.
        assert!((fit_scale(45, 1.0) - std::f64::consts::FRAC_1_SQRT_2).abs() < 0.001);
        // A wide box and a slight turn: both sides must still fit.
        let f = fit_scale(20, 2.0);
        let (s, c) = 20f64.to_radians().sin_cos();
        assert!(f * (2.0 * c + s) <= 2.0 + 1e-9 && f * (2.0 * s + c) <= 1.0 + 1e-9);
    }
}
