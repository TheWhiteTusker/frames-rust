//! A video among an item's pictures: its first frame and a large play button, then simple controls.
//! Also what keeps a voice-over with its video.

use crate::media::{media_url, PlayOnce};
use frames_core::MediaId;
use leptos::{html, prelude::*};
use std::time::Duration;

/// Whether the voice-over should be sounding: its video is moving, and it has not run out.
fn voice_wanted(video_moving: bool, at: f64, voice_length: f64) -> bool {
    // The length is not a number until the file's details have arrived.
    video_moving && (voice_length.is_nan() || at < voice_length)
}

/// Brings the voice-over to where the video is: same place, and playing only while it plays.
/// Call it on every change of the video; `stalled` while the video is waiting for data.
pub(crate) fn sync_voice(video: NodeRef<html::Video>, voice: NodeRef<html::Audio>, stalled: bool) {
    let (Some(video), Some(voice)) = (video.get_untracked(), voice.get_untracked()) else {
        return;
    };
    let at = video.current_time();
    // Small differences are left alone, or the sound would stutter.
    if (voice.current_time() - at).abs() > 0.3 {
        voice.set_current_time(at);
    }
    let moving = !stalled && !video.paused() && !video.seeking() && !video.ended();
    if !voice_wanted(moving, at, voice.duration()) {
        let _ = voice.pause();
    } else if voice.paused() {
        let _ = voice.play();
    }
}

#[derive(Clone, Copy)]
enum Glyph {
    Play,
    Pause,
    Sound,
    Muted,
    Full,
}

fn glyph(g: Glyph) -> impl IntoView {
    let d = match g {
        Glyph::Play => "M7 4l13 8-13 8z",
        Glyph::Pause => "M6 4h4v16H6zM14 4h4v16h-4z",
        Glyph::Sound => "M3 9h4l5-4v14l-5-4H3zM15 8.5a5 5 0 010 7M17.5 6a8.5 8.5 0 010 12",
        Glyph::Muted => "M3 9h4l5-4v14l-5-4H3zM16 9l5 6M21 9l-5 6",
        Glyph::Full => "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5",
    };
    let filled = matches!(g, Glyph::Play | Glyph::Pause);
    view! {
        <svg viewBox="0 0 24 24" aria-hidden="true" class:filled=filled>
            <path d=d />
        </svg>
    }
}

/// An address that shows the video's first frame, standing still.
pub(crate) fn first_frame(id: MediaId) -> String {
    format!("{}#t=0.001", media_url(id))
}

#[component]
pub(crate) fn SlideVideo(
    id: MediaId,
    voice_over: Option<MediaId>,
    /// Set when the last drag across the pictures was a swipe, so it is not also a tap.
    swiped: StoredValue<bool>,
    /// Something is open over the pictures.
    covered: Signal<bool>,
    /// Start by itself, with sound (a video chapter).
    #[prop(optional)]
    autoplay: bool,
    #[prop(optional)] on_ended: Option<Callback<()>>,
    /// Degrees the picture is turned; the controls stay as they are.
    #[prop(optional)]
    rotate: u16,
    /// Rounded edges (a CSS length) and how solid it is (0 to 1).
    #[prop(optional, into)]
    corner: String,
    #[prop(default = 1.0)] opacity: f64,
) -> impl IntoView {
    let picture_class = if !corner.is_empty() {
        format!("vid-picture {}", crate::media::turn_classes(rotate, true))
    } else {
        format!("vid-picture {}", crate::media::turn_class(rotate))
    };
    let mut picture_style = format!(
        "--turn:{rotate}deg;--fit:{:.4}",
        crate::media::fit_scale(rotate, 1.0)
    );
    if !corner.is_empty() {
        picture_style.push_str(&format!(";--corner:{corner}"));
    }
    if opacity < 1.0 {
        picture_style.push_str(&format!(";opacity:{opacity}"));
    }
    // Videos wait to be asked. Only a running Auto-play, with nobody there to ask, starts one.
    let once = use_context::<PlayOnce>().filter(|p| p.running.get_untracked());
    let auto = once.is_some();
    let area = NodeRef::<html::Div>::new();
    let video = NodeRef::<html::Video>::new();
    let voice = NodeRef::<html::Audio>::new();
    let toggle_button = NodeRef::<html::Button>::new();
    let playing = RwSignal::new(false);
    let started = RwSignal::new(false);
    let muted = RwSignal::new(auto && !autoplay);
    // One loudness for what is heard: the video's own sound, or its voice-over.
    let volume = RwSignal::new(1.0f64);
    Effect::new(move |_| {
        let to = volume.get();
        if let Some(v) = video.get() {
            v.set_volume(to);
        }
        if let Some(a) = voice.get() {
            a.set_volume(to);
        }
    });
    let at = RwSignal::new(0.0f64);
    let length = RwSignal::new(0.0f64);
    let sync = move |stalled: bool| sync_voice(video, voice, stalled);

    let toggle = move || {
        let Some(v) = video.get_untracked() else {
            return;
        };
        if v.paused() {
            let _ = v.play();
        } else {
            let _ = v.pause();
        }
    };
    Effect::new(move |_| {
        if covered.get() {
            if let Some(v) = video.get_untracked() {
                let _ = v.pause();
            }
        }
    });
    let full_screen = move |_| {
        let Some(el) = area.get_untracked() else {
            return;
        };
        if !crate::remote::close_full_screen() {
            let _ = el.request_fullscreen();
        }
    };

    view! {
        <div class="vid" node_ref=area>
            <div
                class=picture_class
                style=picture_style
            >
                <video
                    node_ref=video
                    src=first_frame(id)
                    preload="metadata"
                    autoplay=auto || autoplay
                    playsinline=""
                    // With a voice-over the video's own sound is off.
                    prop:muted=move || muted.get() || voice_over.is_some()
                    on:click=move |_| {
                        if !swiped.get_value() {
                            toggle();
                        }
                    }
                    on:loadedmetadata=move |_| {
                        if let Some(v) = video.get_untracked() {
                            length.set(v.duration());
                        }
                    }
                    on:play=move |_| {
                        playing.set(true);
                        started.set(true);
                    }
                    on:playing=move |_| sync(false)
                    on:pause=move |_| {
                        playing.set(false);
                        sync(false);
                    }
                    on:waiting=move |_| sync(true)
                    on:seeking=move |_| sync(false)
                    on:seeked=move |_| sync(false)
                    on:timeupdate=move |_| {
                        if let Some(v) = video.get_untracked() {
                            at.set(v.current_time());
                        }
                        sync(false);
                    }
                    on:ended=move |_| {
                        sync(false);
                        // A chapter's video moves on to the next chapter, not the next item.
                        match (on_ended, once) {
                            (Some(then), _) => then.run(()),
                            (None, Some(p)) => p.ended.run(()),
                            (None, None) => {}
                        }
                    }
                />
                <button
                    type="button"
                    class="vid-play-big"
                    aria-label="Play video"
                    hidden=move || playing.get()
                    on:click=move |_| {
                        if swiped.get_value() {
                            return;
                        }
                        toggle();
                        // This button goes away, so the focus moves on to pause.
                        set_timeout(
                            move || {
                                if let Some(b) = toggle_button.get_untracked() {
                                    let _ = b.focus();
                                }
                            },
                            Duration::from_millis(60),
                        );
                    }
                >
                    {glyph(Glyph::Play)}
                </button>
            </div>
            {voice_over
                .map(|v| {
                    view! {
                        <audio
                            node_ref=voice
                            src=media_url(v)
                            preload="auto"
                            prop:muted=move || muted.get()
                        />
                    }
                })}
            <div class="vid-foot">
                <div class="vid-bar" hidden=move || !started.get()>
                    <button
                        type="button"
                        class="vid-btn vid-toggle"
                        node_ref=toggle_button
                        aria-label=move || if playing.get() { "Pause" } else { "Play" }
                        on:click=move |_| toggle()
                    >
                        {move || glyph(if playing.get() { Glyph::Pause } else { Glyph::Play })}
                    </button>
                    <input
                        type="range"
                        class="vid-seek"
                        aria-label="Position in the video"
                        min="0"
                        step="0.1"
                        max=move || length.get().to_string()
                        prop:value=move || at.get().to_string()
                        on:input=move |e| {
                            let to = event_target_value(&e).parse::<f64>().ok();
                            if let (Some(v), Some(to)) = (video.get_untracked(), to) {
                                v.set_current_time(to);
                                at.set(to);
                            }
                        }
                    />
                    <button
                        type="button"
                        class="vid-btn"
                        aria-label=move || if muted.get() { "Sound on" } else { "Mute" }
                        on:click=move |_| muted.update(|m| *m = !*m)
                    >
                        {move || glyph(if muted.get() { Glyph::Muted } else { Glyph::Sound })}
                    </button>
                    <input
                        type="range"
                        class="vid-volume"
                        aria-label="Volume"
                        min="0"
                        max="1"
                        step="0.05"
                        prop:value=move || {
                            if muted.get() { "0".to_string() } else { volume.get().to_string() }
                        }
                        on:input=move |e| {
                            if let Ok(to) = event_target_value(&e).parse::<f64>() {
                                volume.set(to.clamp(0.0, 1.0));
                                muted.set(to <= 0.0);
                            }
                        }
                    />
                    <button type="button" class="vid-btn" aria-label="Full screen" on:click=full_screen>
                        {glyph(Glyph::Full)}
                    </button>
                </div>
            </div>
        </div>
    }
}

pub const CSS: &str = r#"
.vid{flex:1;min-height:0;display:flex;flex-direction:column;border-radius:var(--radius);overflow:hidden;
  background:color-mix(in srgb,var(--bg) 94%,var(--text))}
.vid-picture{position:relative;flex:1;min-height:0}
.vid-picture video{width:100%;height:100%;object-fit:contain;display:block}
.vid svg{width:50%;height:50%;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.vid svg.filled{fill:currentColor;stroke:none}
.vid-play-big{position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);width:160px;height:160px;
  border-radius:50%;padding:0;display:flex;align-items:center;justify-content:center;
  border:3px solid rgba(255,255,255,.85);background:rgba(0,0,0,.55);color:#fff!important}
.vid-play-big[hidden],.vid-bar[hidden]{display:none}
.vid-foot{flex:0 0 auto;min-height:80px}
.vid-bar{display:flex;align-items:center;gap:16px;height:80px;padding:8px 16px;background:#101114}
.vid-btn{flex:0 0 auto;width:64px;height:64px;padding:0;border:0;border-radius:50%;background:transparent;
  color:#fff!important;display:flex;align-items:center;justify-content:center}
.vid-seek{flex:1;min-width:0;height:48px;accent-color:var(--accent);cursor:pointer;touch-action:none}
.vid-volume{flex:0 0 auto;width:140px;height:48px;accent-color:var(--accent);cursor:pointer;touch-action:none}
.vid:fullscreen{border-radius:0;background:#000}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_over_sounds_only_while_its_video_moves() {
        assert!(voice_wanted(true, 1.0, 10.0));
        assert!(voice_wanted(true, 1.0, f64::NAN));
        assert!(!voice_wanted(false, 1.0, 10.0));
        // Run out: playing it again would start it over.
        assert!(!voice_wanted(true, 12.0, 10.0));
    }
}
