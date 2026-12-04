//! Modal dialogs: push to a screen, rename, delete.

use crate::{
    api::{self, FrameItem, Screen},
    dom::{focus_first_in, trap_tab},
};
use leptos::{ev, html, prelude::*, task::spawn_local, wasm_bindgen::JsCast};

thread_local! {
    /// The open dialogs, oldest first: one opened over another takes the keys.
    static OPEN: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A dialog over a dimmed page. Escape or a click outside closes it; Tab stays inside it.
#[component]
pub fn Modal(
    #[prop(into)] title: String,
    on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    let panel = NodeRef::<html::Div>::new();
    let me = NEXT.with(|n| n.replace(n.get() + 1));
    OPEN.with(|o| o.borrow_mut().push(me));
    on_cleanup(move || OPEN.with(|o| o.borrow_mut().retain(|d| *d != me)));
    let keys = window_event_listener(ev::keydown, move |e| match e.key().as_str() {
        _ if OPEN.with(|o| o.borrow().last() != Some(&me)) => {}
        "Escape" => {
            e.prevent_default();
            on_close.run(());
        }
        "Tab" => {
            if let Some(panel) = panel.get_untracked() {
                trap_tab(&panel, &e);
            }
        }
        _ => {}
    });
    on_cleanup(move || keys.remove());
    Effect::new(move |_| {
        if let Some(panel) = panel.get() {
            // A confirmation starts on its confirm button, so Enter confirms and Esc cancels.
            let confirm = panel
                .query_selector("[data-confirm]:not([disabled])")
                .ok()
                .flatten()
                .and_then(|el| el.dyn_into::<leptos::web_sys::HtmlElement>().ok());
            match confirm {
                Some(button) => {
                    let _ = button.focus();
                }
                None => focus_first_in(&panel),
            }
        }
    });
    view! {
        <div
            class="fx-backdrop"
            on:mousedown=move |e| {
                if e.target() == e.current_target() {
                    on_close.run(());
                }
            }
        >
            <div
                class="fx-modal"
                role="dialog"
                aria-modal="true"
                aria-labelledby="fx-modal-title"
                node_ref=panel
            >
                <h2 class="fx-modal-title" id="fx-modal-title">
                    {title}
                </h2>
                <div class="fx-modal-body">{children()}</div>
            </div>
        </div>
    }
}

fn origin() -> String {
    leptos::web_sys::window()
        .and_then(|w| w.location().origin().ok())
        .unwrap_or_default()
}

/// Lists the screens (from the screen provider) and sends the frame to the one picked.
#[component]
pub fn PushDialog(frame: FrameItem, on_close: Callback<()>) -> impl IntoView {
    let screens = RwSignal::new(None::<Result<Vec<Screen>, String>>);
    spawn_local(async move { screens.set(Some(api::screens().await)) });

    let busy = RwSignal::new(None::<String>);
    // (screen name, result) of the last push.
    let outcome = RwSignal::new(None::<(String, Result<String, String>)>);
    let frame_id = frame.id;

    let push = move |screen: Screen| {
        busy.set(Some(screen.id.clone()));
        outcome.set(None);
        spawn_local(async move {
            let result = api::push(frame_id, &screen.id).await;
            outcome.set(Some((screen.name, result)));
            busy.set(None);
        });
    };

    let list = move || match screens.get() {
        None => view! { <p>"Loading screens…"</p> }.into_any(),
        Some(Err(e)) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        Some(Ok(list)) if list.is_empty() => {
            view! { <p>"No screens are set up yet."</p> }.into_any()
        }
        Some(Ok(list)) => {
            let rows = list
                .into_iter()
                .map(|screen| {
                    let meta = format!(
                        "{}×{} · {}{}",
                        screen.width,
                        screen.height,
                        if screen.touch { "Touch" } else { "No touch" },
                        match screen.now_showing {
                            Some(id) if id == frame_id => " · Showing this frame",
                            Some(_) => " · Showing another frame",
                            None => "",
                        }
                    );
                    let id = screen.id.clone();
                    let name = screen.name.clone();
                    view! {
                        <li class="fx-screen">
                            <span class="fx-screen-info">
                                <span class="fx-screen-name">{name}</span>
                                <span class="fx-screen-meta">{meta}</span>
                            </span>
                            <crate::ui::Button kind=crate::ui::Kind::Primary
                                attr:disabled=move || busy.get().is_some()
                                on:click={
                                    let screen = screen.clone();
                                    move |_| push(screen.clone())
                                }
                            >
                                {move || if busy.get().as_deref() == Some(id.as_str()) { "Sending…" } else { "Push" }}
                            </crate::ui::Button>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="fx-screens">{rows}</ul> }.into_any()
        }
    };

    let result = move || {
        outcome.get().map(|(name, result)| match result {
            Ok(url) => view! {
                <p class="fx-ok" role="status">
                    {format!("Sent to {name}. The screen plays {}{url}", origin())}
                </p>
            }
            .into_any(),
            Err(e) => view! { <p class="fx-error" role="alert">{e}</p> }.into_any(),
        })
    };

    view! {
        <Modal title=format!("Push “{}” to a screen", frame.name) on_close>
            {list} {result}
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "Close"
                </crate::ui::Button>
            </div>
        </Modal>
    }
}

#[component]
pub fn RenameDialog(
    frame: FrameItem,
    on_close: Callback<()>,
    /// Called after the rename succeeded.
    on_done: Callback<()>,
) -> impl IntoView {
    let name = RwSignal::new(frame.name.clone());
    let error = RwSignal::new(None::<String>);
    let saving = RwSignal::new(false);
    let input = NodeRef::<html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = input.get() {
            let _ = input.focus();
            input.select();
        }
    });
    let id = frame.id;
    let save = move || {
        if saving.get_untracked() {
            return;
        }
        saving.set(true);
        spawn_local(async move {
            match api::rename(id, &name.get_untracked()).await {
                Ok(()) => on_done.run(()),
                Err(e) => {
                    error.set(Some(e));
                    saving.set(false);
                }
            }
        });
    };

    view! {
        <Modal title="Rename frame" on_close>
            <form on:submit=move |e| {
                e.prevent_default();
                save();
            }>
                <crate::ui::Input
                    attr:aria-label="Frame name"
                                        prop:value=move || name.get()
                    on:input=move |e| name.set(event_target_value(&e)) {..} type="text" node_ref=input />
                {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
                <div class="fx-actions">
                    <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                        "Cancel"
                    </crate::ui::Button>
                    <crate::ui::Button kind=crate::ui::Kind::Primary submit=true attr:disabled=move || saving.get()>
                        "Save"
                    </crate::ui::Button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
pub fn DeleteDialog(
    frame: FrameItem,
    on_close: Callback<()>,
    /// Called after the frame was deleted.
    on_done: Callback<()>,
) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let deleting = RwSignal::new(false);
    let id = frame.id;
    let confirm = move |_| {
        deleting.set(true);
        spawn_local(async move {
            match api::delete(id).await {
                Ok(()) => on_done.run(()),
                Err(e) => {
                    error.set(Some(e));
                    deleting.set(false);
                }
            }
        });
    };
    let label = if frame.name.is_empty() {
        "this frame".to_string()
    } else {
        format!("“{}”", frame.name)
    };

    view! {
        <Modal title="Delete frame?" on_close>
            <p>
                {format!(
                    "Delete {label}? It disappears from the gallery. Screens that are showing it will lose it.",
                )}
            </p>
            {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
            <div class="fx-actions">
                <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                    "Cancel"
                </crate::ui::Button>
                <crate::ui::Button danger=true attr:data-confirm="" attr:disabled=move || deleting.get() on:click=confirm>
                    "Delete"
                </crate::ui::Button>
            </div>
        </Modal>
    }
}
