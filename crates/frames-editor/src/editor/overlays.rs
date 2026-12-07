//! The editor's "save as template" dialog and the right end of its top bar.

use super::state::Sheet;
use super::{save_label, state::Save};
use crate::{api, dialogs::Modal, icons::Icon, pickers::BrandOptions};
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

/// The top bar of every editor: back, breadcrumbs, name, undo and redo on the left; the save
/// status in the middle; a frame's actions on the right.
#[component]
pub fn EditorHeader(
    template: bool,
    name: RwSignal<String>,
    /// The name was typed in.
    on_type: Callback<()>,
    /// The name box was left.
    on_rename: Callback<()>,
    #[prop(into)] can_undo: Signal<bool>,
    #[prop(into)] can_redo: Signal<bool>,
    on_undo: Callback<()>,
    on_redo: Callback<()>,
    #[prop(into)] save: Signal<Save>,
    on_retry: Callback<()>,
    on_save_template: Callback<()>,
    on_push: Callback<()>,
    /// Shows the "Preview" button. The DIY editor has its own switch instead.
    #[prop(optional)]
    on_preview: Option<Callback<()>>,
    /// "Brand…" and "Settings…" in the menu. The DIY editor has its own panels.
    #[prop(optional)]
    on_sheet: Option<Callback<Sheet>>,
) -> impl IntoView {
    let back = if template {
        ("/frames", "Back to templates")
    } else {
        ("/frames", "Back to frames")
    };
    view! {
        <header class="fx-editor-bar fx-v2">
            <div class="fx-bar-start">
                <a class="fx-icon-btn" href=back.0 title=back.1 aria-label=back.1>
                    <Icon name="back" />
                </a>
                <crate::shell::EditorCrumbs />
                <crate::ui::Input class="fx-editor-name"
                    attr:aria-label="Frame name"
                    attr:placeholder="Untitled"
                    attr:title=move || name.get()
                    prop:value=move || name.get()
                    on:input=move |e| {
                        name.set(event_target_value(&e));
                        on_type.run(());
                    }
                    on:change=move |_| on_rename.run(()) {..} type="text" />
                <button
                    type="button"
                    class="fx-icon-btn"
                    title="Undo (Ctrl+Z)"
                    aria-label="Undo"
                    disabled=move || !can_undo.get()
                    on:click=move |_| on_undo.run(())
                >
                    <Icon name="undo" />
                </button>
                <button
                    type="button"
                    class="fx-icon-btn"
                    title="Redo (Ctrl+Shift+Z or Ctrl+Y)"
                    aria-label="Redo"
                    disabled=move || !can_redo.get()
                    on:click=move |_| on_redo.run(())
                >
                    <Icon name="redo" />
                </button>
            </div>
            <div class="fx-bar-middle">
                {template
                    .then(|| view! { <span class="fx-badge fx-template-badge">"Template"</span> })}
                <span
                    class="fx-save-icon"
                    class:fx-error=move || save.get() == Save::Failed
                    role="status"
                >
                    {move || save_label(save.get())}
                </span>
                {move || {
                    (save.get() == Save::Failed)
                        .then(|| {
                            view! {
                                <crate::ui::Button on:click=move |_| on_retry.run(())>
                                    "Try again"
                                </crate::ui::Button>
                            }
                        })
                }}
            </div>
            <div class="fx-bar-end">
                {(!template || on_sheet.is_some())
                    .then(|| {
                        view! {
                            <More
                                on_save_template=(!template).then_some(on_save_template)
                                on_sheet
                            />
                        }
                    })}
                {on_preview.map(|run| view! { <PreviewButton run /> })}
                {(!template)
                    .then(|| {
                        view! {
                            <crate::ui::Button
                                kind=crate::ui::Kind::Primary
                                on:click=move |_| on_push.run(())
                            >
                                "Push to screen"
                            </crate::ui::Button>
                        }
                    })}
            </div>
        </header>
    }
}

#[component]
fn PreviewButton(run: Callback<()>) -> impl IntoView {
    view! { <crate::ui::Button on:click=move |_| run.run(())>"Preview"</crate::ui::Button> }
}

/// The header's menu. A template cannot be saved as a template again.
#[component]
fn More(
    on_save_template: Option<Callback<()>>,
    on_sheet: Option<Callback<Sheet>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let row = move |words: &'static str, run: Callback<()>| {
        view! {
            <button
                type="button"
                role="menuitem"
                on:click=move |_| {
                    open.set(false);
                    run.run(());
                }
            >
                {words}
            </button>
        }
    };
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
                <Icon name="more" />
            </button>
            <Show when=move || open.get()>
                <crate::ui::Menu on_close=Callback::new(move |()| open.set(false))>
                    {on_sheet
                        .map(|show| {
                            view! {
                                {row("Brand…", Callback::new(move |()| show.run(Sheet::Brand)))}
                                {row("Settings…", Callback::new(move |()| show.run(Sheet::Settings)))}
                            }
                        })}
                    {on_save_template.map(|run| row("Save as template", run))}
                </crate::ui::Menu>
            </Show>
        </div>
    }
}

/// Edit | Preview, above the canvas and again above the preview that covers it.
#[component]
pub fn ViewSwitch(
    previewing: RwSignal<bool>,
    /// Preview was asked for and is waiting for the save.
    want_preview: RwSignal<bool>,
    on_preview: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="fx-switch" role="group" aria-label="Edit or preview">
            <button
                type="button"
                title=move || previewing.get().then_some("Close preview (Esc)")
                class:on=move || !previewing.get() && !want_preview.get()
                on:click=move |_| {
                    want_preview.set(false);
                    previewing.set(false);
                }
            >
                "Edit"
            </button>
            <button
                type="button"
                class:on=move || previewing.get()
                on:click=move |_| on_preview.run(())
            >
                "Preview"
            </button>
        </div>
    }
}

/// The size and zoom under the canvas.
#[component]
pub fn ZoomBar(zoom: RwSignal<Option<f64>>, #[prop(into)] size: Signal<String>) -> impl IntoView {
    view! {
        <div class="fx-preview-caption">
            <span>{move || size.get()}</span>
            <span class="fx-seg fx-zoom" role="group" aria-label="Zoom">
                {[("Fit", None), ("50%", Some(0.5)), ("100%", Some(1.0))]
                    .into_iter()
                    .map(|(label, z)| {
                        view! {
                            <button
                                type="button"
                                class="fx-zoom-btn"
                                class:on=move || zoom.get() == z
                                on:click=move |_| zoom.set(z)
                            >
                                {label}
                            </button>
                        }
                    })
                    .collect_view()}
            </span>
        </div>
    }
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
