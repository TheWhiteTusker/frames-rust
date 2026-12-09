use crate::{
    attachments::screen_ready,
    items::{items_of, layout_of, Item},
    layer::{FrameLook, Layer},
    media::{MediaKinds, PlayOnce},
    pan::Playing,
    remote::{close_full_screen, focus_first, is_back, map_is_open, move_focus, Dir},
    showcase::ShowState,
    stage::Stage,
    views::{Browse, Idle, ItemDetail, SLIDE_SECS},
};
use frames_core::{FilterId, Interaction, InteractiveFrame, ItemId, MediaId};
use leptos::prelude::*;
use std::{collections::HashMap, sync::Arc, time::Duration};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Idle,
    Main,
    /// Index into the frame's items.
    Detail(usize),
}

/// One stop in the Auto-play tour.
#[derive(Clone, Copy)]
struct Step {
    screen: Screen,
    attach: Option<usize>,
    /// On the main view of a timeline: the item to pan to before opening it.
    pan_to: Option<ItemId>,
    secs: u32,
}

/// A timeline step ends when the pan has arrived, not after a set time.
const UNTIL_PANNED: u32 = 3600;
const DETAIL_SECS: u32 = 8;
/// A video is watched to its end, but no longer than this.
const VIDEO_MAX_SECS: u32 = 30;
const ATTACH_SECS: u32 = 14;

/// The Auto-play loop, starting at the welcome loop.
///
/// With details on, a timeline pans to each item and opens it; a showcase opens each item and then
/// its attachments. With details off, a timeline pans along once and a showcase stays on its grid.
fn tour(
    items: &[Item],
    is_timeline: bool,
    details: bool,
    idle_secs: u32,
    videos: &[bool],
    welcome: bool,
) -> Vec<Step> {
    let step = |screen, attach, pan_to, secs| Step {
        screen,
        attach,
        pan_to,
        secs,
    };
    let mut steps = vec![step(Screen::Idle, None, None, idle_secs)];
    if !details || items.is_empty() {
        let secs = if is_timeline { UNTIL_PANNED } else { 20 };
        steps.push(step(Screen::Main, None, None, secs));
        return without_welcome(steps, welcome);
    }
    if !is_timeline {
        steps.push(step(Screen::Main, None, None, 6));
    }
    for (ix, item) in items.iter().enumerate() {
        if is_timeline {
            steps.push(step(Screen::Main, None, Some(item.id), UNTIL_PANNED));
        }
        let secs = if videos.get(ix) == Some(&true) {
            VIDEO_MAX_SECS
        } else {
            DETAIL_SECS
        };
        steps.push(step(Screen::Detail(ix), None, None, secs));
        if !is_timeline {
            for a in 0..item.detail.attachments.len() {
                steps.push(step(Screen::Detail(ix), Some(a), None, ATTACH_SECS));
            }
        }
    }
    without_welcome(steps, welcome)
}

/// A tour with the welcome loop switched off starts on the main view.
fn without_welcome(mut steps: Vec<Step>, welcome: bool) -> Vec<Step> {
    if !welcome {
        steps.remove(0);
    }
    steps
}

/// Sent to the player's window by a page showing it, to move to the next or previous screen.
pub const STEP_NEXT: &str = "frames:next";
pub const STEP_PREVIOUS: &str = "frames:previous";

/// Plays an interactive frame: welcome loop, then the main view, then an item's detail. After a
/// set time with no input it returns to the welcome loop. Touch, Auto-play and Remote differ only
/// in how people (or nobody) move through it.
#[component]
pub fn Player(
    frame: InteractiveFrame,
    #[prop(into)] title: String,
    #[prop(optional)] kinds: HashMap<MediaId, String>,
) -> impl IntoView {
    provide_context(MediaKinds(Arc::new(kinds)));
    provide_context(FrameLook::new(
        &frame.theme,
        frame.width,
        frame.height,
        frame.text_styles.clone(),
    ));
    provide_context(frame.showcase.kind);
    provide_context(frame.wall.clone());
    provide_context(frame.welcome.clone());
    let background = frame.theme.background.clone();
    let browse_theme = frame.item_theme();
    let look = frame.showcase;

    let InteractiveFrame {
        width,
        height,
        theme,
        idle,
        main,
        interaction,
        autoplay_show_details,
        heading,
        subtitle,
        layer: frame_layer,
        ..
    } = frame;
    let title = if heading.is_empty() { title } else { heading };
    let logo = theme.logo;
    let (is_timeline, filters, mut items) = items_of(&main);
    items
        .iter_mut()
        .for_each(|i| screen_ready(&mut i.detail.attachments));
    let style = layout_of(&main);
    let (filters, items) = (Arc::new(filters), Arc::new(items));
    let timeout = idle.timeout_secs.max(5);
    let auto = interaction == Interaction::AutoPlay;
    let remote = interaction == Interaction::Remote;

    let attach = RwSignal::new(None::<usize>);
    let filter = RwSignal::new(None::<FilterId>);
    let tick = RwSignal::new(0u64);
    let quiet_secs = RwSignal::new(0u32);

    let videos: Vec<bool> = {
        let kinds = use_context::<MediaKinds>().unwrap_or_default();
        items
            .iter()
            .map(|i| i.detail.media.iter().any(|m| kinds.is_video(m.id)))
            .collect()
    };
    let loops = frames_core::SHOW_WELCOME_LOOP && !idle.off;
    let plan = Arc::new(tour(
        &items,
        is_timeline,
        // A feedback wall has no details screens to tour.
        autoplay_show_details
            && !matches!(
                look.kind,
                frames_core::ShowKind::Feedback | frames_core::ShowKind::Welcome
            ),
        (idle.slides.len() as u32 * SLIDE_SECS as u32).max(8),
        &videos,
        loops,
    ));
    // Where the screen rests when nobody is using it.
    let rest = if loops { Screen::Idle } else { Screen::Main };
    let screen = RwSignal::new(plan[0].screen);
    let plan_ix = RwSignal::new(0usize);
    let left = RwSignal::new(plan[0].secs);

    // Strips and folders open a section where it is.
    let shows = ShowState::new();
    provide_context(shows);

    // A case study has no screen of its own: it opens beside the wheel.
    let cases = look.kind == frames_core::ShowKind::CaseStudies;
    let go = move |to: Screen| {
        if !cases {
            screen.set(to);
            return;
        }
        let to = match to {
            Screen::Detail(ix) => {
                shows.at.set(ix as f64);
                shows.open.set(Some(ix));
                Screen::Main
            }
            other => {
                shows.open.set(None);
                other
            }
        };
        if screen.get_untracked() != to {
            screen.set(to);
        }
    };

    // A touch stops Auto-play until nobody has touched it for the idle timeout.
    let touched = RwSignal::new(false);
    let running = Signal::derive(move || auto && !touched.get());
    let pos = RwSignal::new(0.0f64);
    let dragged = RwSignal::new(false);
    let target = {
        let plan = plan.clone();
        Signal::derive(move || plan[plan_ix.get()].pan_to)
    };
    provide_context(Playing {
        pos,
        dragged,
        auto: running,
        remote,
        target,
        done: Callback::new(move |()| {
            if screen.get_untracked() == Screen::Main {
                // A moment on the item before it opens, or at the end of the whole pan.
                left.set(if target.get_untracked().is_some() {
                    2
                } else {
                    3
                });
            }
        }),
    });
    if auto {
        let ended = Callback::new(move |()| {
            let on_item = (matches!(screen.get_untracked(), Screen::Detail(_))
                || (cases && shows.open.get_untracked().is_some()))
                && attach.get_untracked().is_none();
            if running.get_untracked() && on_item {
                left.set(1);
            }
        });
        provide_context(PlayOnce { ended, running });
    }

    // One clock drives the welcome-loop slides, the idle timeout and the Auto-play tour.
    {
        let plan = plan.clone();
        set_interval(
            move || {
                tick.update(|t| *t += 1);
                if auto && !touched.get_untracked() {
                    if left.get_untracked() <= 1 {
                        let next = (plan_ix.get_untracked() + 1) % plan.len();
                        if next == 0 {
                            // Each round starts at the beginning of the timeline.
                            pos.set(0.0);
                        }
                        plan_ix.set(next);
                        left.set(plan[next].secs);
                        attach.set(plan[next].attach);
                        go(plan[next].screen);
                    } else {
                        left.update(|l| *l -= 1);
                    }
                } else if screen.get_untracked() != rest || auto || rest == Screen::Main {
                    quiet_secs.update(|q| *q += 1);
                    if quiet_secs.get_untracked() >= timeout {
                        attach.set(None);
                        filter.set(None);
                        shows.open.set(None);
                        shows.attach.set(None);
                        shows.at.set(0.0);
                        screen.set(rest);
                        // The next visitor starts at the beginning, with the hint.
                        pos.set(0.0);
                        dragged.set(false);
                        if auto {
                            touched.set(false);
                            plan_ix.set(0);
                            left.set(plan[0].secs);
                        }
                    }
                }
            },
            Duration::from_secs(1),
        );
    }

    let start = Callback::new(move |()| {
        if !running.get_untracked() {
            screen.set(Screen::Main);
        }
    });
    let open = Callback::new(move |ix: usize| {
        if !running.get_untracked() {
            attach.set(None);
            screen.set(Screen::Detail(ix));
        }
    });
    let close = Callback::new(move |()| {
        attach.set(None);
        screen.set(Screen::Main);
    });

    // A page showing this player inside it (the template preview) moves through the screens:
    // the main view, then each section's own.
    {
        let count = items.len();
        let in_place = matches!(
            look.style,
            frames_core::ShowcaseStyle::Strips | frames_core::ShowcaseStyle::Folders
        ) && !is_timeline;
        let no_details = matches!(
            look.kind,
            frames_core::ShowKind::Feedback | frames_core::ShowKind::Welcome
        );
        let sections = if no_details { 0 } else { count };
        window_event_listener(leptos::ev::message, move |e| {
            let delta: isize = match e.data().as_string().as_deref() {
                Some(STEP_NEXT) => 1,
                Some(STEP_PREVIOUS) => -1,
                _ => return,
            };
            quiet_secs.set(0);
            // 0 is the main view; n is the nth section.
            let at = match (screen.get_untracked(), shows.open.get_untracked()) {
                (Screen::Detail(ix), _) => ix + 1,
                (Screen::Main, Some(ix)) => ix + 1,
                _ => 0,
            };
            let to = (at as isize + delta).rem_euclid(sections as isize + 1) as usize;
            attach.set(None);
            shows.attach.set(None);
            match to.checked_sub(1) {
                None => {
                    shows.open.set(None);
                    screen.set(Screen::Main);
                }
                Some(ix) if in_place => {
                    screen.set(Screen::Main);
                    shows.open.set(Some(ix));
                }
                Some(ix) => go(Screen::Detail(ix)),
            }
        });
    }

    // Remote: arrows move focus, OK (Enter) activates the focused button, Back goes up a level.
    let back = move || {
        if attach.get_untracked().is_some() {
            attach.set(None);
        } else if shows.attach.get_untracked().is_some() {
            shows.attach.set(None);
        } else if screen.get_untracked() == Screen::Main && shows.open.get_untracked().is_some() {
            shows.open.set(None);
        } else {
            match screen.get_untracked() {
                Screen::Detail(_) => screen.set(Screen::Main),
                Screen::Main => {
                    filter.set(None);
                    screen.set(rest);
                }
                Screen::Idle => {}
            }
        }
    };
    window_event_listener(leptos::ev::keydown, move |e| {
        quiet_secs.set(0);
        if auto {
            touched.set(true);
        }
        // An open popup takes the keys: Back closes it, left and right move its slides.
        if crate::remote::popup_key(&e) {
            e.prevent_default();
            return;
        }
        if !remote {
            return;
        }
        let dir = match e.key().as_str() {
            "ArrowLeft" => Some(Dir::Left),
            "ArrowRight" => Some(Dir::Right),
            "ArrowUp" => Some(Dir::Up),
            "ArrowDown" => Some(Dir::Down),
            _ => None,
        };
        if let Some(dir) = dir {
            e.prevent_default();
            move_focus(dir);
            return;
        }
        if is_back(&e) {
            e.prevent_default();
            if close_full_screen() {
                return;
            }
            // A map over the whole screen closes itself; the item stays.
            if map_is_open() {
                set_timeout(focus_first, Duration::from_millis(60));
                return;
            }
            back();
        }
    });
    if remote {
        // Put focus on the first button whenever the view changes, so the ring is always visible.
        Effect::new(move |_| {
            screen.track();
            attach.track();
            // Turning the wheel changes the open case study: the ring stays where it is.
            if !cases {
                shows.open.track();
            }
            set_timeout(focus_first, Duration::from_millis(60));
        });
    }

    // The free-hand items of whichever screen is up.
    let layer = {
        let items = items.clone();
        let welcome = idle.layer.clone();
        let over_welcome = if idle.slides.is_empty() {
            background.clone()
        } else {
            "#101114".into()
        };
        move || {
            let (own, under) = match screen.get() {
                Screen::Idle => (welcome.clone(), over_welcome.clone()),
                // An open case study brings its own free-hand items.
                Screen::Main => (
                    cases
                        .then(|| shows.open.get())
                        .flatten()
                        .and_then(|ix| items.get(ix))
                        .map_or_else(|| frame_layer.clone(), |i| i.detail.layer.clone()),
                    background.clone(),
                ),
                Screen::Detail(ix) => (
                    items
                        .get(ix)
                        .map(|i| i.detail.layer.clone())
                        .unwrap_or_default(),
                    background.clone(),
                ),
            };
            view! { <Layer items=own screen=under width height /> }
        }
    };

    view! {
        <Stage width height theme>
            <div
                class="player"
                on:pointerdown=move |_| {
                    quiet_secs.set(0);
                    if auto {
                        touched.set(true);
                    }
                }
                on:pointermove=move |_| quiet_secs.set(0)
                on:wheel=move |_| {
                    quiet_secs.set(0);
                    if auto {
                        touched.set(true);
                    }
                }
            >
                {move || match screen.get() {
                    Screen::Idle => {
                        view! {
                            <Idle
                                slides=idle.slides.clone()
                                prompt=idle.prompt.clone()
                                logo
                                tick
                                on_start=start
                            />
                        }
                            .into_any()
                    }
                    Screen::Main => {
                        view! {
                            <Browse
                                is_timeline
                                title=title.clone()
                                subtitle=subtitle.clone()
                                filters=filters.clone()
                                items=items.clone()
                                filter
                                on_open=open
                                width
                                height
                                style
                                theme=browse_theme.clone()
                                look
                                animate=true
                            />
                        }
                            .into_any()
                    }
                    Screen::Detail(ix) => {
                        match items.get(ix) {
                            Some(item) => {
                                // Previous and next move through the items the filter shows.
                                let wanted = filter.get_untracked();
                                let shown: Vec<usize> = (0..items.len())
                                    .filter(|&i| items[i].is_in(wanted))
                                    .collect();
                                let place = shown
                                    .iter()
                                    .position(|&i| i == ix)
                                    .map_or((ix, items.len()), |at| (at, shown.len()));
                                let on_step = Callback::new(move |by: isize| {
                                    let at = shown.iter().position(|&i| i == ix);
                                    let next = at
                                        .and_then(|at| at.checked_add_signed(by))
                                        .and_then(|n| shown.get(n));
                                    if let Some(&next) = next {
                                        attach.set(None);
                                        screen.set(Screen::Detail(next));
                                    }
                                });
                                view! {
                                    <ItemDetail
                                        item=item.clone()
                                        attach
                                        on_close=close
                                        place
                                        on_step
                                        logo
                                    />
                                }
                                    .into_any()
                            }
                            None => ().into_any(),
                        }
                    }
                }}
                {layer}
            </div>
        </Stage>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tour_with_the_welcome_loop_off_never_shows_it() {
        let with = tour(&[], true, false, 10, &[], true);
        let without = tour(&[], true, false, 10, &[], false);
        assert!(with[0].screen == Screen::Idle);
        assert_eq!(without.len(), with.len() - 1);
        assert!(without.iter().all(|s| s.screen != Screen::Idle));
    }
}
