//! The editor's shared controls. Each has one component and one style (`style/ui.css`); screens
//! place them but don't restyle them. Attributes and events given to a component go to its element,
//! so `on:click`, `prop:value` and `attr:disabled` work as on the plain tag.

use crate::dom::{focus_first_in, step_focus_in};
use leptos::{ev, html, prelude::*};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Secondary,
    Primary,
    Text,
}

/// A button, 40 px high or 32 px when small.
#[component]
pub fn Button(
    #[prop(optional)] kind: Kind,
    #[prop(optional)] small: bool,
    /// Red words, for something that can't be taken back.
    #[prop(optional)]
    danger: bool,
    /// Submits the form it is in.
    #[prop(optional)]
    submit: bool,
    /// Where it sits; never how it looks.
    #[prop(optional, into)]
    class: String,
    children: Children,
) -> impl IntoView {
    let mut classes = String::from("fx-btn");
    match kind {
        Kind::Primary => classes.push_str(" fx-btn-primary"),
        Kind::Text => classes.push_str(" fx-btn-text"),
        Kind::Secondary => {}
    }
    if small {
        classes.push_str(" fx-btn-sm");
    }
    if danger {
        classes.push_str(" fx-danger");
    }
    if !class.is_empty() {
        classes.push(' ');
        classes.push_str(&class);
    }
    view! {
        <button type=if submit { "submit" } else { "button" } class=classes>
            {children()}
        </button>
    }
}

#[component]
pub fn Select(#[prop(optional, into)] class: String, children: Children) -> impl IntoView {
    view! { <select class=format!("fx-input fx-select {class}")>{children()}</select> }
}

#[component]
pub fn Input(#[prop(optional, into)] class: String) -> impl IntoView {
    view! { <input class=format!("fx-input {class}") /> }
}

#[component]
pub fn TextArea(#[prop(optional, into)] class: String) -> impl IntoView {
    view! { <textarea class=format!("fx-input {class}")></textarea> }
}

/// Shows a font's name in that font.
pub fn typeface(font: &str) -> String {
    format!("font-family:'{}'", frames_core::nearest_font(font))
}

/// A label above its control, with an optional line of help under it.
#[component]
pub fn Field(
    #[prop(into)] label: String,
    #[prop(optional, into)] help: String,
    /// Label beside the control, for a row of controls above a page's content.
    #[prop(optional)]
    inline: bool,
    children: Children,
) -> impl IntoView {
    view! {
        <div class="fx-field" class:fx-field-inline=inline>
            <label class="fx-label">
                <span class="fx-label-text">{label}</span>
                {children()}
            </label>
            {(!help.is_empty()).then(|| view! { <span class="fx-help">{help}</span> })}
        </div>
    }
}

/// Puts a floating box 8 px from `anchor`: below it, or above when there is no room, and always
/// wholly inside the window.
fn place(el: &web_sys::HtmlElement, anchor: &web_sys::DomRect) {
    const GAP: f64 = 8.0;
    let (vw, vh) = window_size();
    let (w, h) = (f64::from(el.offset_width()), f64::from(el.offset_height()));
    let below = anchor.bottom() + GAP;
    let above = anchor.top() - GAP - h;
    let top = if below + h <= vh - GAP {
        below
    } else if above >= GAP {
        above
    } else {
        (vh - GAP - h).max(GAP)
    };
    let left = (anchor.right() - w).clamp(GAP, (vw - GAP - w).max(GAP));
    show(el, left, top);
}

/// Puts a floating box under the rectangle `[left, top, bottom]` of the window, its left side on
/// `left`; above when there is no room, and always wholly inside the window. A rectangle of no
/// height is the pointer.
fn place_at(el: &web_sys::HtmlElement, [x, top, bottom]: [f64; 3]) {
    const EDGE: f64 = 8.0;
    let (vw, vh) = window_size();
    let (w, h) = (f64::from(el.offset_width()), f64::from(el.offset_height()));
    let gap = if bottom > top { 4.0 } else { 0.0 };
    let below = bottom + gap;
    let above = top - gap - h;
    let y = if below + h <= vh - EDGE {
        below
    } else if above >= EDGE {
        above
    } else {
        (vh - EDGE - h).max(EDGE)
    };
    show(el, x.clamp(EDGE, (vw - EDGE - w).max(EDGE)), y);
}

fn window_size() -> (f64, f64) {
    let size = |v: Result<leptos::wasm_bindgen::JsValue, leptos::wasm_bindgen::JsValue>| {
        v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0)
    };
    (size(window().inner_width()), size(window().inner_height()))
}

fn show(el: &web_sys::HtmlElement, left: f64, top: f64) {
    let style = web_sys::HtmlElement::style(el);
    let _ = style.set_property("left", &format!("{left:.0}px"));
    let _ = style.set_property("top", &format!("{top:.0}px"));
    let _ = style.set_property("visibility", "visible");
}

/// A floating box beside whatever it is rendered next to (its parent element is the trigger's
/// wrapper). A click outside or Escape closes it.
#[component]
fn Floating(
    class: &'static str,
    role: &'static str,
    #[prop(optional, into)] label: String,
    on_close: Callback<()>,
    at: Option<[f64; 3]>,
    children: Children,
) -> impl IntoView {
    let panel = NodeRef::<html::Div>::new();
    let escape = window_event_listener(ev::keydown, move |e| {
        if e.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || escape.remove());
    Effect::new(move |_| {
        let Some(el) = panel.get() else { return };
        // After this turn, so the contents have their size.
        request_animation_frame(move || {
            match (at, el.parent_element()) {
                (Some(at), _) => place_at(&el, at),
                (None, Some(anchor)) => place(&el, &anchor.get_bounding_client_rect()),
                (None, None) => return,
            }
            // While text is being typed the cursor stays in it, or opening a list from the
            // toolbar would end the typing.
            let typing = document()
                .active_element()
                .is_some_and(|a| a.has_attribute("contenteditable"));
            if !typing {
                focus_first_in(&el);
            }
        });
    });
    view! {
        <div
            class="fx-menu-backdrop"
            on:click=move |e| {
                e.stop_propagation();
                on_close.run(());
            }
        ></div>
        <div
            class=class
            role=role
            aria-label=(!label.is_empty()).then_some(label)
            node_ref=panel
            style="left:0;top:0;visibility:hidden"
            on:keydown=move |e| {
                let delta = match e.key().as_str() {
                    "ArrowDown" if role == "menu" => 1,
                    "ArrowUp" if role == "menu" => -1,
                    _ => return,
                };
                e.prevent_default();
                if let Some(panel) = panel.get_untracked() {
                    step_focus_in(&panel, delta);
                }
            }
        >
            {children()}
        </div>
    }
}

/// A list of actions. Either put it inside a `fx-menu-wrap` together with the button that opens it,
/// or give it `at` (`[left, top, bottom]` on the window) and put it outside anything scaled or
/// clipped.
#[component]
pub fn Menu(
    on_close: Callback<()>,
    #[prop(optional)] at: Option<[f64; 3]>,
    children: Children,
) -> impl IntoView {
    match at {
        Some(at) => view! { <Floating class="fx-menu" role="menu" on_close at=Some(at)>{children()}</Floating> }.into_any(),
        None => view! { <Floating class="fx-menu" role="menu" on_close at=None>{children()}</Floating> }.into_any(),
    }
}

/// A small panel of controls, placed like a menu.
#[component]
pub fn Popover(
    #[prop(into)] label: String,
    on_close: Callback<()>,
    children: Children,
) -> impl IntoView {
    view! {
        <Floating class="fx-popover" role="dialog" label on_close at=None>
            {children()}
        </Floating>
    }
}
