//! The toolbar controls of text and button words: size, bold, italic, underline, alignment and
//! lists. They show the style the words have now (a template's too) and change the whole box.

use super::{
    measure,
    tools::{change_style, choice, swatches},
    SlideElement, SlideKind, State,
};
use crate::{icons::Icon, ui};
use frames_core::{
    clamp_px, size_px, Align, CardField, FontRole, ListStyle, Paragraph, RunStyle, Spacing,
    TextRole, TextStyle, MAX_PX, MIN_PX, SIZE_LIST,
};
use leptos::{
    leptos_dom::helpers::{
        set_interval_with_handle, set_timeout_with_handle, IntervalHandle, WindowListenerHandle,
    },
    prelude::*,
    web_sys,
};
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::slides) enum Face {
    Bold,
    Italic,
    Underline,
}

/// The style of the words of an element, as drawn: a text's own, or a button's.
#[derive(Clone, Copy)]
struct Words {
    style: TextStyle,
    role: TextRole,
    button: bool,
}

impl Words {
    fn of(e: &SlideElement) -> Option<Self> {
        match &e.kind {
            SlideKind::Text { style, role, .. } => Some(Self {
                style: *style,
                role: *role,
                button: false,
            }),
            _ => None,
        }
    }

    /// Bold as it is drawn when the style does not say.
    fn bold(&self) -> bool {
        self.style.bold.unwrap_or(
            self.button
                || matches!(
                    self.role,
                    TextRole::Heading | TextRole::Title | TextRole::Label
                ),
        )
    }
}

impl State {
    /// One text or button is selected: the keys B, I and U style its words.
    pub(in crate::editor::slides) fn words_selected(self) -> bool {
        self.words().is_some()
    }

    fn words(self) -> Option<(Uuid, Words)> {
        // The words of a card are a text too.
        if let Some((id, field)) = self.card_text() {
            return self.card_words(id, field).map(|w| (id, w));
        }
        let sel = self.sel.get_untracked();
        let [id] = sel.as_slice() else { return None };
        let slide = self.slide_now()?;
        Words::of(slide.element(*id)?).map(|w| (*id, w))
    }

    fn frame_size(self) -> (u32, u32) {
        self.deck.with_untracked(|d| (d.width, d.height))
    }

    /// The style of a card's words as shown in the panel: what the block or the card says, and for
    /// what it says nothing about, how they are drawn (the template's style).
    fn card_words(self, id: Uuid, field: CardField) -> Option<Words> {
        let mut style = self.block_now()?.card_style(id, field);
        let (w, h) = self.frame_size();
        let (size, bold, italic, underline) = measure::drawn_look(id, field).unwrap_or_else(|| {
            (
                size_px(&TextStyle::default(), TextRole::Plain, w, h),
                false,
                false,
                false,
            )
        });
        style.px = style.px.or(Some(size));
        style.bold = style.bold.or(Some(bold));
        style.italic |= italic;
        style.underline |= underline;
        Some(Words {
            style,
            role: TextRole::Plain,
            button: false,
        })
    }

    /// The words of the element `id`, or of the card with that id when its words are the selected.
    fn words_of(self, id: Uuid) -> Option<Words> {
        match self.card_text() {
            Some((card, field)) if card == id => self.card_words(card, field),
            _ => Words::of(self.slide_now()?.element(id)?),
        }
    }
}

/// What the box itself draws: the numbers a run that says nothing has.
pub(in crate::editor::slides) fn base_of(state: State, id: Uuid) -> Option<frames_core::Base> {
    let (w, h) = state.frame_size();
    let words = state.words_of(id)?;
    Some(frames_core::Base {
        size: size_px(&words.style, words.role, w, h),
        bold: words.bold(),
        italic: words.style.italic,
        underline: words.style.underline,
        ink: words.style.ink,
    })
}

/// One change to the style of the words of `id`, for the whole box. A run that says otherwise by
/// itself gives way (`clear`), so the change shows everywhere in the box.
fn change_words(
    state: State,
    id: Uuid,
    f: impl Fn(&mut TextStyle),
    clear: fn(&mut RunStyle),
    paragraphs: fn(&mut Paragraph),
) {
    // The words of a card, not typing in them: the change is for that kind of text on every card.
    if let Some((card, field)) = state.card_text().filter(|c| c.0 == id) {
        let _ = card;
        state.on_slide(|s| {
            if let Some(block) = s.block_mut() {
                block.set_role_style(field, f, clear, paragraphs);
            }
        });
        return;
    }
    state.on_slide(|s| {
        let Some(e) = s.element_mut(id) else { return };
        if let SlideKind::Text {
            style, rich, fixed, ..
        } = &mut e.kind
        {
            f(style);
            for p in rich.iter_mut() {
                paragraphs(p);
                p.runs.iter_mut().for_each(|r| clear(&mut r.style));
            }
            // A box that has its own size keeps its width and grows taller.
            *fixed = *fixed || style.px.is_some();
        }
    });
}

fn nothing(_: &mut RunStyle) {}
fn no_paragraph(_: &mut Paragraph) {}

/// Bold, italic or underline on or off, for the selected words (the keys use this too).
pub(in crate::editor::slides) fn toggle_words(state: State, face: Face) {
    let Some((id, now)) = state.words() else {
        return;
    };
    // With words being typed it is the selected characters (or the words typed next).
    if super::rich::typing_in(state, id) {
        let shown = super::rich::shown_now(state, id);
        match face {
            Face::Bold => {
                let to = !shown.and_then(|s| s.bold).unwrap_or(false);
                super::rich::apply_style(state, move |r| r.bold = Some(to));
            }
            Face::Italic => {
                let to = !shown.and_then(|s| s.italic).unwrap_or(false);
                super::rich::apply_style(state, move |r| r.italic = Some(to));
            }
            Face::Underline => {
                let to = !shown.and_then(|s| s.underline).unwrap_or(false);
                super::rich::apply_style(state, move |r| r.underline = Some(to));
            }
        }
        return;
    }
    match face {
        Face::Bold => {
            let to = !now.bold();
            change_words(
                state,
                id,
                |s| s.bold = Some(to),
                |r| r.bold = None,
                no_paragraph,
            );
        }
        Face::Italic => {
            let to = !now.style.italic;
            change_words(
                state,
                id,
                |s| s.italic = to,
                |r| r.italic = None,
                no_paragraph,
            );
        }
        Face::Underline => {
            let to = !now.style.underline;
            change_words(
                state,
                id,
                |s| s.underline = to,
                |r| r.underline = None,
                no_paragraph,
            );
        }
    }
}

fn set_size(state: State, id: Uuid, px: i64) {
    let px = clamp_px(px);
    if super::rich::typing_in(state, id) {
        super::rich::apply_style(state, move |r| r.size = Some(px));
        super::rich::focus(state);
        return;
    }
    change_words(
        state,
        id,
        |s| s.px = Some(px),
        |r| r.size = None,
        no_paragraph,
    );
}

/// The size shown: the box's, or the selected characters' (nothing when they differ).
fn current_size(state: State, id: Uuid) -> Option<u16> {
    if super::rich::typing_in(state, id) {
        return super::rich::shown_now(state, id)?.size;
    }
    Some(base_of(state, id)?.size)
}

/// A press that goes on stepping while it is held: once at once, then faster.
fn stepper(state: State, id: Uuid, up: bool) -> impl Fn(web_sys::PointerEvent) {
    move |e: web_sys::PointerEvent| {
        if e.button() != 0 {
            return;
        }
        let step = move || {
            if let Some(now) = current_size(state, id) {
                let to = i64::from(now) + if up { 1 } else { -1 };
                set_size(state, id, to);
            }
        };
        step();
        let ticking = StoredValue::new_local(None::<IntervalHandle>);
        let waiting = set_timeout_with_handle(
            move || {
                if let Ok(timer) = set_interval_with_handle(step, Duration::from_millis(60)) {
                    ticking.set_value(Some(timer));
                }
            },
            Duration::from_millis(400),
        )
        .ok();
        // Letting go anywhere stops it: the toolbar is drawn again after each step.
        let release = StoredValue::new_local(None::<WindowListenerHandle>);
        let handle = window_event_listener(leptos::ev::pointerup, move |_| {
            if let Some(timer) = ticking.try_get_value().flatten() {
                timer.clear();
            }
            if let Some(wait) = waiting {
                wait.clear();
            }
            if let Some(handle) = release.try_update_value(Option::take).flatten() {
                handle.remove();
            }
        });
        release.set_value(Some(handle));
    }
}

/// The size: a number box with − and + beside it, and the list of sizes under an arrow.
fn size_box(state: State, id: Uuid) -> impl IntoView {
    let now = current_size(state, id);
    let open = RwSignal::new(false);
    let commit = move |text: String| {
        // Only whole numbers; anything else puts the old size back.
        if let Ok(px) = text.trim().parse::<i64>() {
            set_size(state, id, px);
        }
    };
    let rows = move || {
        SIZE_LIST
            .iter()
            .map(|&px| {
                view! {
                    <button
                        type="button"
                        role="menuitem"
                        class:on=Some(px) == now
                        on:click=move |_| {
                            set_size(state, id, i64::from(px));
                            open.set(false);
                        }
                    >
                        {px.to_string()}
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <span class="sd-size fx-menu-wrap" role="group" aria-label="Font size">
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-step"
                title="Smaller"
                aria-label="Smaller"
                on:pointerdown=stepper(state, id, false)
            >
                "\u{2212}"
            </button>
            <input
                class="fx-input sd-size-box"
                type="text"
                inputmode="numeric"
                maxlength="4"
                title=format!("Size in pixels, {MIN_PX} to {MAX_PX}")
                aria-label="Font size"
                prop:value=now.map(|n| n.to_string()).unwrap_or_default()
                on:change=move |e| commit(event_target_value(&e))
                on:keydown=move |e| {
                    if e.key() == "Enter" {
                        e.prevent_default();
                        commit(event_target_value(&e));
                    }
                }
            />
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-arrow"
                title="Sizes"
                aria-label="Sizes"
                aria-haspopup="menu"
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name="chevron-down" />
            </button>
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-step"
                title="Larger"
                aria-label="Larger"
                on:pointerdown=stepper(state, id, true)
            >
                "+"
            </button>
            {move || {
                open.get()
                    .then(|| {
                        let close = Callback::new(move |()| open.set(false));
                        view! {
                            <ui::Menu on_close=close>
                                <div class="sd-size-list">{rows()}</div>
                            </ui::Menu>
                        }
                    })
            }}
        </span>
    }
}

/// B, I and U, each drawn in its own style, lit when on.
fn faces(state: State, id: Uuid, words: Words) -> impl IntoView {
    // The characters being typed in show their own style; mixed ones light nothing.
    let (bold, italic, underline) = if super::rich::typing_in(state, id) {
        let s = super::rich::shown_now(state, id).unwrap_or_default();
        (
            s.bold.unwrap_or(false),
            s.italic.unwrap_or(false),
            s.underline.unwrap_or(false),
        )
    } else {
        (words.bold(), words.style.italic, words.style.underline)
    };
    let button =
        |face: Face, letter: &'static str, class: &'static str, on: bool, title: &'static str| {
            view! {
                <button
                    type="button"
                    class=format!("fx-btn fx-btn-sm sd-face {class}")
                    class:on=on
                    aria-pressed=on.to_string()
                    title=title
                    aria-label=title
                    on:click=move |_| toggle_words(state, face)
                >
                    {letter}
                </button>
            }
        };
    view! {
        <span class="sd-faces" role="group" aria-label="Bold, italic, underline">
            {button(Face::Bold, "B", "sd-b", bold, "Bold (Ctrl+B)")}
            {button(Face::Italic, "I", "sd-i", italic, "Italic (Ctrl+I)")}
            {button(Face::Underline, "U", "sd-u", underline, "Underline (Ctrl+U)")}
        </span>
    }
}

fn align_icon(align: Align) -> &'static str {
    match align {
        Align::Left => "align-left",
        Align::Center => "align-center",
        Align::Right => "align-right",
        Align::Justify => "align-justify",
    }
}

/// One button showing the alignment, with the four under it.
fn align_tool(state: State, id: Uuid, now: Align) -> impl IntoView {
    let open = RwSignal::new(false);
    let rows = move || {
        [
            (Align::Left, "Left"),
            (Align::Center, "Centre"),
            (Align::Right, "Right"),
            (Align::Justify, "Justify"),
        ]
        .into_iter()
        .map(|(align, words)| {
            view! {
                <button
                    type="button"
                    role="menuitem"
                    class:on=align == now
                    on:click=move |_| {
                        if super::rich::typing_in(state, id) {
                            super::rich::apply_paragraphs(state, move |p| p.align = Some(align));
                        } else {
                            change_words(
                                state,
                                id,
                                |s| s.align = Some(align),
                                nothing,
                                |p| p.align = None,
                            );
                        }
                        open.set(false);
                    }
                >
                    <Icon name=align_icon(align) />
                    {words}
                </button>
            }
        })
        .collect_view()
    };
    view! {
        <span class="fx-menu-wrap">
            <button
                type="button"
                class="fx-btn fx-btn-sm"
                title="Alignment"
                aria-label="Alignment"
                aria-haspopup="menu"
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name=align_icon(now) />
                <Icon name="chevron-down" />
            </button>
            {move || {
                open.get()
                    .then(|| {
                        let close = Callback::new(move |()| open.set(false));
                        view! { <ui::Menu on_close=close>{rows()}</ui::Menu> }
                    })
            }}
        </span>
    }
}

fn set_list(state: State, id: Uuid, list: ListStyle) {
    if super::rich::typing_in(state, id) {
        super::rich::apply_paragraphs(state, move |p| {
            p.list = Some(list);
            if list.is_none() {
                p.level = 0;
            }
        });
        return;
    }
    change_words(state, id, |s| s.list = list, nothing, |p| p.list = None);
}

/// A list button and the choice of its marks. Clicking it while it is on takes the list away.
fn list_tool(
    state: State,
    id: Uuid,
    now: ListStyle,
    icon: &'static str,
    title: &'static str,
    styles: [ListStyle; 4],
    on: bool,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let rows = move || {
        styles
            .into_iter()
            .map(|list| {
                view! {
                    <button
                        type="button"
                        role="menuitem"
                        class:on=list == now
                        on:click=move |_| {
                            set_list(state, id, list);
                            open.set(false);
                        }
                    >
                        <span class="sd-mark">{list.marker(1)}</span>
                        {list.marker(2)}
                        " "
                        {list.marker(3)}
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <span class="fx-menu-wrap sd-list-tool">
            <button
                type="button"
                class="fx-btn fx-btn-sm"
                class:on=on
                aria-pressed=on.to_string()
                title=title
                aria-label=title
                on:click=move |_| {
                    set_list(state, id, if on { ListStyle::None } else { styles[0] })
                }
            >
                <Icon name=icon />
            </button>
            <button
                type="button"
                class="fx-btn fx-btn-sm sd-arrow"
                title=format!("{title} style")
                aria-label=format!("{title} style")
                aria-haspopup="menu"
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <Icon name="chevron-down" />
            </button>
            {move || {
                open.get()
                    .then(|| {
                        let close = Callback::new(move |()| open.set(false));
                        view! { <ui::Menu on_close=close>{rows()}</ui::Menu> }
                    })
            }}
        </span>
    }
}

/// The panel controls of a selected text: font, size, colour, B I U, then (for a text)
/// alignment, lists and spacing. Everything shows what the words have now.
pub(in crate::editor::slides) fn controls(state: State, e: &SlideElement) -> Option<AnyView> {
    let words = Words::of(e)?;
    let id = e.id;
    let (theme, behind) = state.deck.with_untracked(|d| {
        let slide = d.slides.get(state.at.get_untracked())?;
        Some((d.theme.clone(), slide.behind(id, &d.theme)))
    })?;
    Some(controls_for(state, id, words, theme, behind))
}

/// The same controls for the words of a card: size, colour, B I U, alignment, lists, font and
/// spacing. Not typing, they change that kind of text on every card; typing, the selected characters.
pub(in crate::editor::slides) fn card_controls(
    state: State,
    id: Uuid,
    field: CardField,
) -> Option<AnyView> {
    let words = state.card_words(id, field)?;
    let theme = state.deck.with_untracked(|d| d.theme.clone());
    // Cards are drawn on the surface colour.
    let behind = theme.surface.clone();
    Some(controls_for(state, id, words, theme, behind))
}

fn controls_for(
    state: State,
    id: Uuid,
    words: Words,
    theme: frames_core::Theme,
    behind: String,
) -> AnyView {
    let style = words.style;
    let colour = (!words.button).then(|| {
        let (theme, behind) = (theme.clone(), behind.clone());
        (move || {
            // The colour at the caret or over the selection (mixed: none is lit).
            let now = if super::rich::typing_in(state, id) {
                super::rich::shown_now(state, id)
                    .and_then(|s| s.ink)
                    .unwrap_or(frames_core::Ink::Palette(255))
            } else {
                style.ink
            };
            let theme = theme.clone();
            swatches(
                "Colour",
                theme.inks(),
                now,
                Some((behind.clone(), String::new())),
                move |v| {
                    if super::rich::typing_in(state, id) {
                        let ink = (v != frames_core::Ink::Auto).then_some(v);
                        super::rich::apply_style(state, move |r| r.ink = ink);
                    } else {
                        change_words(state, id, |s| s.ink = v, |r| r.ink = None, no_paragraph);
                    }
                },
            )
        })
        .into_any()
    });
    let paragraph_tools = (!words.button).then(|| {
        (move || {
            let (align, list) = super::rich::paragraph_now(state, id).map_or(
                (style.align.unwrap_or(Align::Left), style.list),
                |(a, l)| {
                    (
                        a.or(style.align).unwrap_or(Align::Left),
                        l.unwrap_or(style.list),
                    )
                },
            );
            view! {
                {align_tool(state, id, align)}
                {list_tool(
                    state,
                    id,
                    list,
                    "list",
                    "Bullets",
                    [ListStyle::Dots, ListStyle::Circles, ListStyle::Squares, ListStyle::Dashes],
                    list.is_bullets(),
                )}
                {list_tool(
                    state,
                    id,
                    list,
                    "list-ordered",
                    "Numbered list",
                    [ListStyle::Numbers, ListStyle::LowerAlpha, ListStyle::UpperAlpha, ListStyle::Roman],
                    list.is_numbered(),
                )}
            }
        })
        .into_any()
    });
    let (heading_font, body_font) = (theme.heading_font.clone(), theme.body_font.clone());
    let font = (!words.button).then(|| {
        choice(
            "Font",
            vec![
                (FontRole::Heading, heading_font),
                (FontRole::Body, body_font),
            ],
            style.font,
            move |v| change_style(state, id, |s| s.font = v),
        )
    });
    let spacing = (!words.button).then(|| {
        choice(
            "Spacing",
            vec![
                (Spacing::Tight, "Tight"),
                (Spacing::Normal, "Normal"),
                (Spacing::Wide, "Wide"),
                (Spacing::Wider, "Wider"),
            ],
            style.spacing,
            move |v| change_style(state, id, |s| s.spacing = v),
        )
    });
    view! {
        {font}
        {move || size_box(state, id)}
        {colour}
        <div class="sd-row">{move || faces(state, id, words)}</div>
        <div class="sd-row">{paragraph_tools}</div>
        {spacing}
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_follows_the_role_until_it_is_set() {
        let text = |role, bold| Words {
            style: TextStyle {
                bold,
                ..TextStyle::default()
            },
            role,
            button: false,
        };
        assert!(text(TextRole::Heading, None).bold());
        assert!(!text(TextRole::Plain, None).bold());
        assert!(!text(TextRole::Heading, Some(false)).bold());
        assert!(text(TextRole::Plain, Some(true)).bold());
    }
}
