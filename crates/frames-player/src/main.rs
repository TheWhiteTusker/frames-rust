use frames_core::{Deck, DesignFrame, FrameKind, Interaction, InteractiveFrame, MediaId};
use frames_render::{DeckPlayer, DesignPlayer, MediaKinds, Player};
use gloo_net::http::Request;
use leptos::{prelude::*, task::spawn_local};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct PlayResponse {
    name: String,
    kind: FrameKind,
    content: serde_json::Value,
    /// Only in a template preview: where "Use template" goes.
    #[serde(default)]
    use_url: Option<String>,
}

#[derive(Deserialize)]
struct MediaRow {
    id: MediaId,
    mime: String,
}

#[derive(Clone)]
enum Load {
    Loading,
    Failed(String),
    Design {
        frame: Box<DesignFrame>,
        kinds: HashMap<MediaId, String>,
    },
    /// A frame converted to slides and played as slides. Nothing is saved.
    Slides {
        deck: Box<Deck>,
        name: String,
        kinds: HashMap<MediaId, String>,
    },
    Ready {
        name: String,
        frame: Box<InteractiveFrame>,
        kinds: HashMap<MediaId, String>,
    },
}

/// The frame the editor left for `/play/draft` to show: a template in the brand and size chosen.
fn draft() -> Option<PlayResponse> {
    let store = web_sys::window()?.session_storage().ok()??;
    let text = store.get_item("frames-draft").ok()??;
    serde_json::from_str(&text).ok()
}

/// The new editor's trial copy of a frame, kept in this browser.
#[derive(Deserialize)]
struct Trial {
    name: String,
    deck: Deck,
}

fn trial(slug: &str) -> Option<Trial> {
    let store = web_sys::window()?.local_storage().ok()??;
    let text = store.get_item(&format!("frames-deck:{slug}")).ok()??;
    serde_json::from_str(&text).ok()
}

async fn media_types() -> HashMap<MediaId, String> {
    match Request::get("/api/media").send().await {
        Ok(r) if r.ok() => r
            .json::<Vec<MediaRow>>()
            .await
            .map(|rows| rows.into_iter().map(|m| (m.id, m.mime)).collect())
            .unwrap_or_default(),
        _ => HashMap::new(),
    }
}

/// The slug in `/play/{slug}`. The editor previews a template as `template:{id}`, and a template
/// with its chosen look as `draft`. `preview` is that draft in a window of its own.
fn slug_from_url() -> Option<String> {
    let path = leptos::web_sys::window()?.location().pathname().ok()?;
    let slug = path.strip_prefix("/play/")?.trim_matches('/');
    (!slug.is_empty()).then(|| slug.to_string())
}

/// The screen size in `?size=1920x1080`.
fn size_from_url() -> Option<(u32, u32)> {
    let query = web_sys::window()?.location().search().ok()?;
    let size = query
        .trim_start_matches('?')
        .split('&')
        .find_map(|p| p.strip_prefix("size="))?;
    let (width, height) = size.split_once('x')?;
    Some((width.parse().ok()?, height.parse().ok()?))
}

async fn load(slug: &str) -> Result<Load, String> {
    // `slides/{slug}` or `slides/template:{id}`: the same frame converted to slides.
    let (slug, slides) = match slug.strip_prefix("slides/") {
        Some(rest) => (rest, true),
        None => (slug, false),
    };
    // `slides/trial/{slug}`: the new editor's preview.
    if let Some(slug) = slug.strip_prefix("trial/").filter(|_| slides) {
        let t = trial(slug).ok_or_else(|| "Nothing to preview.".to_string())?;
        return Ok(Load::Slides {
            deck: Box::new(t.deck),
            name: t.name,
            kinds: media_types().await,
        });
    }
    let url = match slug.strip_prefix("template:") {
        Some(id) => format!("/api/templates/{id}"),
        None => format!("/api/play/{slug}"),
    };
    let preview = slug == "preview";
    let play: PlayResponse = if slug == "draft" || preview {
        draft().ok_or_else(|| "Nothing to preview.".to_string())?
    } else {
        let resp = Request::get(&url)
            .send()
            .await
            .map_err(|e| format!("Could not reach the server: {e}"))?;
        if resp.status() == 404 {
            return Err(format!("No frame called \"{slug}\"."));
        }
        if !resp.ok() {
            return Err(format!("Server error {}.", resp.status()));
        }
        resp.json()
            .await
            .map_err(|e| format!("Unreadable frame: {e}"))?
    };
    let design = play.kind == FrameKind::Design;
    if slides && design {
        return Err("DIY frames do not change.".into());
    }
    let original = slides.then(|| play.content.clone());
    let (frame, design_frame) = if design {
        let d: DesignFrame =
            serde_json::from_value(play.content).map_err(|e| format!("Unreadable frame: {e}"))?;
        (None, Some(d))
    } else {
        let f: InteractiveFrame =
            serde_json::from_value(play.content).map_err(|e| format!("Unreadable frame: {e}"))?;
        (Some(f), None)
    };

    // Only needed to tell videos from images; the frame still plays without it.
    let kinds = media_types().await;
    if let Some(frame) = design_frame {
        return Ok(Load::Design {
            frame: Box::new(frame),
            kinds,
        });
    }
    let mut frame = frame.ok_or_else(|| "Unreadable frame".to_string())?;
    if preview {
        if let Some((width, height)) = size_from_url() {
            (frame.width, frame.height) = (width, height);
        }
        document().set_title(&format!("{} · Preview", play.name));
    }
    // Made in the new editor. A frame set to Auto-play keeps its old screen: slides cannot yet.
    if frame.interaction != Interaction::AutoPlay {
        if let Some(mut deck) = frame.deck.take() {
            // The frame's own look and size are the ones that count.
            deck.theme = frame.theme.clone();
            (deck.width, deck.height) = (frame.width, frame.height);
            return Ok(Load::Slides {
                deck,
                name: play.name,
                kinds,
            });
        }
    }
    if let Some(original) = original {
        let video = |id| kinds.get(&id).is_some_and(|m| m.starts_with("video/"));
        let (deck, _) = Deck::from_frame(&frame, original, &video)?;
        return Ok(Load::Slides {
            deck: Box::new(deck),
            name: play.name,
            kinds,
        });
    }
    Ok(Load::Ready {
        name: play.name,
        frame: Box::new(frame),
        kinds,
    })
}

#[component]
fn Message(text: String) -> impl IntoView {
    view! {
        <div style="position:fixed;inset:0;display:flex;align-items:center;justify-content:center;\
                    background:#101418;color:#f4f6f8;font:32px system-ui,sans-serif;text-align:center;padding:40px">
            {text}
        </div>
    }
}

/// The one control over a template preview. Frames on screens never have it.
#[component]
fn UseTemplate(url: String) -> impl IntoView {
    view! {
        <a
            href=url
            style="position:fixed;top:16px;right:16px;z-index:2147483647;padding:10px 18px;                   border-radius:8px;background:#101418;color:#f4f6f8;border:1px solid #f4f6f8;                   font:600 16px system-ui,sans-serif;text-decoration:none"
        >
            "Use template"
        </a>
    }
}

#[component]
fn App() -> impl IntoView {
    let state = RwSignal::new(Load::Loading);
    let slug = slug_from_url();
    let use_template = (slug.as_deref() == Some("preview"))
        .then(draft)
        .flatten()
        .and_then(|d| d.use_url)
        .map(|url| view! { <UseTemplate url /> });
    match slug {
        Some(slug) => spawn_local(async move {
            state.set(load(&slug).await.unwrap_or_else(Load::Failed));
        }),
        None => state.set(Load::Failed(
            "Open /play/ followed by a frame's slug.".into(),
        )),
    }

    let screen = move || match state.get() {
        Load::Loading => view! { <Message text="Loading…".to_string() /> }.into_any(),
        Load::Failed(text) => view! { <Message text /> }.into_any(),
        Load::Design { frame, kinds } => {
            view! { <DesignPlayer frame=*frame kinds=MediaKinds(std::sync::Arc::new(kinds)) /> }
                .into_any()
        }
        Load::Slides { deck, name, kinds } => view! {
            <DeckPlayer deck=*deck title=name kinds=MediaKinds(std::sync::Arc::new(kinds)) />
        }
        .into_any(),
        Load::Ready { name, frame, kinds } => {
            view! { <Player frame=*frame title=name kinds /> }.into_any()
        }
    };
    view! {
        {screen}
        {use_template}
    }
}

fn main() {
    console_error_panic_hook::set_once();
    mount_to_body(App);
}
