//! The media library page (/frames/media).

use crate::{
    api::{self, MediaFile},
    icons::Icon,
};
use leptos::{ev, prelude::*, task::spawn_local};

fn page_head(title: &'static str, text: &'static str) -> impl IntoView {
    view! {
        <header class="fx-page-head">
            <h1 class="fx-page-title">{title}</h1>
            <p class="fx-hint">{text}</p>
        </header>
    }
}

fn size_text(bytes: i64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    }
}

#[component]
pub fn MediaPage() -> impl IntoView {
    let files = RwSignal::new(None::<Result<Vec<MediaFile>, String>>);
    let busy = RwSignal::new(0u32);
    let error = RwSignal::new(None::<String>);
    let reload = move || spawn_local(async move { files.set(Some(api::media_files().await)) });
    reload();

    let pick = move |e: ev::Event| {
        let input = event_target::<leptos::web_sys::HtmlInputElement>(&e);
        let Some(list) = input.files() else { return };
        error.set(None);
        for i in 0..list.length() {
            let Some(file) = list.get(i) else { continue };
            busy.update(|n| *n += 1);
            spawn_local(async move {
                if let Err(e) = api::upload(&file).await {
                    error.set(Some(format!("{}: {e}", file.name())));
                }
                busy.update(|n| *n -= 1);
                if busy.get_untracked() == 0 {
                    reload();
                }
            });
        }
        input.set_value("");
    };

    let grid = move || {
        match files.get() {
        None => view! { <p class="fx-hint" role="status">"Loading media…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(list)) if list.iter().all(|m| m.template_asset) => view! {
            <p class="fx-hint">"Nothing here yet. Upload images, videos and audio to use in your frames."</p>
        }
        .into_any(),
        Some(Ok(list)) => list
            .into_iter()
            .filter(|m| !m.template_asset)
            .map(|m| {
                let src = frames_render::api_url(&format!("/media/{}", m.id));
                let preview = if m.mime.starts_with("audio/") {
                    view! { <audio class="fx-media-thumb" src=src controls=true preload="metadata"></audio> }
                        .into_any()
                } else if m.mime.starts_with("video/") {
                    view! { <video class="fx-media-thumb" src=src preload="metadata" muted=true></video> }
                        .into_any()
                } else {
                    view! { <img class="fx-media-thumb" src=src alt="" loading="lazy" /> }.into_any()
                };
                let sure = RwSignal::new(false);
                let mid = m.id;
                view! {
                    <article class="fx-card fx-media-card">
                        {preview} <div class="fx-choice-text">
                            <strong class="fx-upload-name">{m.filename.clone()}</strong>
                            <small>{format!("{} · {}", m.mime, size_text(m.size_bytes))}</small>
                            {m
                                .only_deleted_frames
                                .then(|| view! { <small>"Only used by deleted frames"</small> })}
                        </div>
                        <crate::ui::Button
                            on:click=move |_| {
                                if !sure.get_untracked() {
                                    sure.set(true);
                                    return;
                                }
                                spawn_local(async move {
                                    match api::delete_media(mid).await {
                                        Ok(()) => reload(),
                                        Err(e) => error.set(Some(e)),
                                    }
                                });
                            }
                            on:blur=move |_| sure.set(false)
                        >
                            {move || if sure.get() { "Really delete?" } else { "Delete" }}
                        </crate::ui::Button>
                    </article>
                }
            })
            .collect_view()
            .into_any(),
    }
    };

    view! {
        <section class="fx-library">
            {page_head("Media", "Images, videos and audio uploaded from your computer.")}
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-toolbar">
                <label class="fx-btn fx-btn-primary fx-upload-btn">
                    <Icon name="plus" /> {move || if busy.get() > 0 { "Uploading…" } else { "Upload files" }}
                    <input
                        class="fx-visually-hidden"
                        type="file"
                        multiple=true
                        accept="image/*,video/*,audio/*,.mp3,.m4a,.wav,.aac"
                        on:change=pick
                    />
                </label>
            </div>
            <div class="fx-choice-grid fx-media-grid">{grid}</div>
        </section>
    }
}
