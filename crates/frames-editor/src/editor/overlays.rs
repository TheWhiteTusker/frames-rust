//! The editor's "save as template" dialog and the right end of its top bar.

use crate::{api, dialogs::Modal, pickers::BrandOptions};
use leptos::{
    prelude::*,
    task::spawn_local,
    wasm_bindgen::{closure::Closure, JsCast},
    web_sys,
};
use uuid::Uuid;

/// "Save as template": a name, and the brand the template belongs to.
#[component]
pub fn TemplateDialog(
    frame: Uuid,
    brand: Option<Uuid>,
    default_name: String,
    on_close: Callback<()>,
) -> impl IntoView {
    let name = RwSignal::new(default_name);
    let groups = RwSignal::new(Vec::<api::BrandGroup>::new());
    let chosen = RwSignal::new(brand.map(|b| b.to_string()).unwrap_or_default());
    let themes = RwSignal::new(Vec::<api::ThemeItem>::new());
    let theme = RwSignal::new(None::<Uuid>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let done = RwSignal::new(false);
    spawn_local(async move {
        if let Ok(list) = api::brand_groups().await {
            groups.try_set(list);
        }
    });
    // The chosen brand's themes, with its default one preselected.
    Effect::new(move |_| {
        themes.set(Vec::new());
        theme.set(None);
        let Ok(id) = chosen.get().parse::<Uuid>() else {
            return;
        };
        spawn_local(async move {
            if let Ok(list) = api::themes(id).await {
                if chosen.try_get_untracked() == Some(id.to_string()) {
                    theme.set(list.iter().find(|t| t.is_default).map(|t| t.id));
                    themes.set(list);
                }
            }
        });
    });
    let save = move |_| {
        let value = name.get_untracked().trim().to_string();
        if value.is_empty() {
            error.set(Some("Give the template a name.".into()));
            return;
        }
        let Ok(owner) = chosen.get_untracked().parse::<Uuid>() else {
            error.set(Some("Choose a brand for the template.".into()));
            return;
        };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            match api::save_template(frame, &value, owner, theme.get_untracked()).await {
                Ok(()) => done.set(true),
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal title="Save as template" on_close>
            {move || {
                if done.get() {
                    view! {
                        <p class="fx-ok" role="status">"Saved. It will be offered when creating a new frame."</p>
                        <div class="fx-actions">
                            <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                                "Close"
                            </crate::ui::Button>
                        </div>
                    }
                        .into_any()
                } else {
                    view! {
                        <div class="fx-form">
                            <crate::ui::Field label="Name">
                                <crate::ui::Input
                                    prop:value=move || name.get()
                                    on:input=move |e| name.set(event_target_value(&e)) {..} type="text" />
                            </crate::ui::Field>
                            <crate::ui::Field label="Brand">
                                <crate::ui::Select
                                    attr:required=true
                                    prop:value=move || {
                                        groups.track();
                                        chosen.get()
                                    }
                                    on:change=move |e| chosen.set(event_target_value(&e))
                                >
                                    <option value="" disabled=true>"Choose a brand"</option>
                                    <BrandOptions groups selected=chosen />
                                </crate::ui::Select>
                            </crate::ui::Field>
                            {crate::pickers::SHOW_THEMES
                                .then(|| {
                                    view! {
                            <crate::ui::Field label="Theme">
                                <crate::ui::Select
                                    attr:disabled=move || themes.with(Vec::is_empty)
                                    on:change=move |e| theme.set(event_target_value(&e).parse().ok())
                                >
                                    {move || {
                                        themes
                                            .get()
                                            .into_iter()
                                            .map(|t| {
                                                let on = theme.get_untracked() == Some(t.id);
                                                view! { <option value=t.id.to_string() selected=on>{t.name}</option> }
                                            })
                                            .collect_view()
                                    }}
                                </crate::ui::Select>
                            </crate::ui::Field>
                                    }
                                })}
                        </div>
                        <p class="fx-hint">
                            "The template keeps this frame's sections and welcome loop as they are now."
                        </p>
                        {move || error.get().map(|e| view! { <p class="fx-error" role="alert">{e}</p> })}
                        <div class="fx-actions">
                            <crate::ui::Button attr:title="Close (Esc)" on:click=move |_| on_close.run(())>
                                "Cancel"
                            </crate::ui::Button>
                            <crate::ui::Button kind=crate::ui::Kind::Primary
                                attr:disabled=move || busy.get()
                                on:click=save
                            >
                                {move || if busy.get() { "Saving…" } else { "Save template" }}
                            </crate::ui::Button>
                        </div>
                    }
                        .into_any()
                }
            }}
        </Modal>
    }
}

/// The top bar's frame actions: a menu (Save as template) and push to screen. A template can do
/// neither, so it shows a badge instead.
#[component]
pub fn BarActions(
    template: bool,
    on_save_template: Callback<()>,
    on_push: Callback<()>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    if template {
        return view! { <span class="fx-badge fx-template-badge">"Template"</span> }.into_any();
    }
    view! {
        <div class="fx-menu-wrap">
            <button
                type="button"
                class="fx-icon-btn"
                aria-label="More actions"
                aria-haspopup="menu"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <crate::icons::Icon name="more" />
            </button>
            <Show when=move || open.get()>
                <crate::ui::Menu on_close=Callback::new(move |()| open.set(false))>
                    <button
                        type="button"
                        role="menuitem"
                        on:click=move |_| {
                            open.set(false);
                            on_save_template.run(());
                        }
                    >
                        "Save as template"
                    </button>
                </crate::ui::Menu>
            </Show>
        </div>
        <crate::ui::Button kind=crate::ui::Kind::Primary on:click=move |_| on_push.run(())>
            "Push to screen"
        </crate::ui::Button>
    }
    .into_any()
}

/// Shown above the editor while it is open on a template.
#[component]
pub fn TemplateBanner() -> impl IntoView {
    view! {
        <p class="fx-banner fx-template-banner" role="status">
            "You're editing a template, not a frame. Frames already made from it won't change."
        </p>
    }
}

/// The frame as a screen plays it, over the editor. Esc closes it even after clicking inside, where
/// the keys no longer reach the editor's own window.
#[component]
pub fn PreviewFrame(slug: String, on_close: Callback<()>) -> impl IntoView {
    let node = NodeRef::<leptos::html::Iframe>::new();
    let listen = move |_| {
        let Some(inside) = node.get_untracked().and_then(|f| f.content_document()) else {
            return;
        };
        let keys =
            Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(move |e: web_sys::KeyboardEvent| {
                if e.key() == "Escape" {
                    e.prevent_default();
                    e.stop_immediate_propagation();
                    // Not from inside the page that closing takes away.
                    set_timeout(
                        move || {
                            on_close.try_run(());
                        },
                        std::time::Duration::ZERO,
                    );
                }
            });
        // Ahead of the player's own keys, which use Esc for "back".
        let _ = inside.add_event_listener_with_callback_and_bool(
            "keydown",
            keys.into_js_value().unchecked_ref(),
            true,
        );
    };
    view! {
        <iframe class="fx-preview-mode" node_ref=node src=format!("/play/{slug}") title="Preview" on:load=listen></iframe>
    }
}
