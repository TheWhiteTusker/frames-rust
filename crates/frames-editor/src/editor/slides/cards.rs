//! The cards of a timeline or showcase on the canvas: selecting them, typing in their words,
//! adding, moving and removing them, and their toolbar.

use super::{
    frame::Dialog,
    tools::{choice, icon_grid, number_control, toggle},
    Pick, State,
};
use crate::{dialogs::Modal, ui};
use frames_core::{
    BlockView, Card, CardField, FeedbackWall, Marker, PictureFocus, ShowKind, ShowcaseStyle,
    SmartBlock, WallSpeed, WelcomeDesign,
};
use frames_render::MarkerIcon;
use leptos::{prelude::*, web_sys};
use uuid::Uuid;

impl State {
    fn words_now(self, id: Uuid, field: CardField) -> Option<String> {
        let brand = self.deck.with_untracked(|d| d.theme.brand_name.clone());
        self.block_now()?.words(id, field, &brand)
    }

    pub(super) fn block_now(self) -> Option<SmartBlock> {
        self.slide_now().and_then(|s| s.block().cloned())
    }

    pub(super) fn change_card(self, id: Uuid, f: impl FnOnce(&mut Card)) {
        self.change(|d, at| {
            d.change_card(at, id, f);
            at
        });
    }

    /// A card at `index`, or at the end; then asks about a slide for it.
    pub(super) fn add_card(self, index: usize) {
        self.finish_typing();
        let mut made = None;
        self.change(|d, at| {
            made = d.add_card(at, index);
            at
        });
        let Some(id) = made else {
            return;
        };
        self.sel.set(Vec::new());
        self.card.set(Some(id));
        if self.block_now().is_some_and(|b| !b.opens_in_place()) {
            self.ask.set(Some(id));
        }
    }

    pub(super) fn add_card_after(self) {
        let card = self.card.get_untracked();
        let index = self.block_now().map_or(0, |b| {
            b.cards
                .iter()
                .position(|c| Some(c.id) == card)
                .map_or(b.cards.len(), |i| i + 1)
        });
        self.add_card(index);
    }

    pub(super) fn duplicate_card(self) {
        let Some(id) = self.card.get_untracked() else {
            return;
        };
        let mut made = None;
        self.change(|d, at| {
            let here = d.slides.get(at).map(|s| s.id);
            made = d.duplicate_card(at, id);
            // A copied slide may have moved the one shown.
            d.slides
                .iter()
                .position(|s| Some(s.id) == here)
                .unwrap_or(at)
        });
        self.card.set(made);
    }

    pub(super) fn remove_card(self) {
        let Some(id) = self.card.get_untracked() else {
            return;
        };
        self.change(|d, at| {
            d.remove_card(at, id);
            at
        });
        self.card.set(None);
    }

    /// Strips and Folders: shows the selected card open, or closes it.
    pub(super) fn toggle_open(self, id: Uuid) {
        self.finish_typing();
        let open = self.opened.get_untracked() == Some(id);
        self.card.set(Some(id));
        self.opened.set((!open).then_some(id));
    }

    /// Types in a card's words, in a box over `at` (percent of the slide).
    fn type_in_card(self, id: Uuid, field: CardField, at: [f32; 4]) {
        self.finish_typing();
        let Some(words) = self.words_now(id, field) else {
            return;
        };
        // The words as paragraphs, so what is styled inside them stays.
        let paras = match self.block_now().and_then(|b| b.card(id).cloned()) {
            Some(card) => card.paragraphs(field),
            None => frames_core::paragraphs_of(&words),
        };
        self.draft.set(words);
        let at_slide = self.at.get_untracked();
        self.origin
            .set_value(Some((self.deck.get_untracked(), at_slide)));
        self.rich
            .set(Some(super::rich::Rich::card(id, field, paras)));
        self.part.set(Some((id, field, at)));
        // The words of a card are a text of their own: the Text panel acts on them.
        if !id.is_nil() {
            self.part_sel.set(Some((id, field)));
        }
    }

    /// The card's words the Text panel is for, while their card is the selected one.
    pub(super) fn card_text(self) -> Option<(Uuid, CardField)> {
        let (id, field) = self.part_sel.get_untracked()?;
        (self.card.get_untracked() == Some(id)).then_some((id, field))
    }

    /// The words being typed in a card go into the deck as they are typed (no step of undo yet),
    /// so the card's other text and the cards beside it are laid out as they will be.
    pub(super) fn live_card(self) {
        let Some((id, field, paras)) = self.rich.with_untracked(|r| {
            r.as_ref()
                .and_then(|r| Some((r.id, r.field?, r.paras.clone())))
        }) else {
            return;
        };
        if id.is_nil() {
            return;
        }
        let at = self.at.get_untracked();
        let mut deck = self.deck.get_untracked();
        deck.set_card_rich(at, id, field, paras);
        self.deck.set(deck);
        self.keep_here();
    }

    /// Where a field is drawn, or else a strip across the bottom of its card.
    fn part_place(self, id: Uuid, field: CardField) -> [f32; 4] {
        let drawn = self
            .parts
            .with_untracked(|p| p.iter().find(|x| x.0 == id && x.1 == field).map(|x| x.2));
        drawn.unwrap_or_else(|| {
            self.cards
                .with_untracked(|c| c.iter().find(|x| x.0 == id).map(|x| x.1))
                .map_or([30.0, 45.0, 40.0, 8.0], |[x, y, w, h]| {
                    [x, y + h * 0.7, w, h * 0.3]
                })
        })
    }

    /// Keeps what was typed in a card. Safe to call when nothing is being typed.
    pub(super) fn finish_card_typing(self) {
        let Some((id, field, _)) = self.part.try_get_untracked().flatten() else {
            return;
        };
        self.part.set(None);
        let typed = self
            .rich
            .try_update(Option::take)
            .flatten()
            .filter(|t| t.id == id && t.field == Some(field));
        let origin = self.origin.try_update_value(Option::take).flatten();
        let Some(typed) = typed else {
            return;
        };
        if !typed.changed() {
            return;
        }
        match origin {
            // A card's words are already in the deck: they become one step of undo, and are saved.
            Some(before) if !id.is_nil() => {
                self.undo.update(|u| {
                    u.push(before);
                    if u.len() > super::UNDO_MAX {
                        u.remove(0);
                    }
                });
                self.redo.update(Vec::clear);
                self.keep();
            }
            _ => self.change(|d, at| {
                d.set_card_rich(at, id, field, typed.paras);
                at
            }),
        }
    }

    /// Moves along a long track with the mouse wheel.
    pub(super) fn pan_by(self, by: f64) {
        let (reach, ..) = self.track.get_untracked();
        self.pan
            .update(|p| *p = (*p + by * 2.0).clamp(0.0, reach.max(0.0)));
    }
}

/// A scroll bar under the slide, for cards that run past its side.
pub(super) fn scroll_bar(state: State) -> Option<impl IntoView> {
    let (reach, seen, downwards) = state.track.get();
    if reach < 1.0 || downwards {
        return None;
    }
    let thumb = (seen / (seen + reach) * 100.0).clamp(8.0, 100.0);
    Some(view! {
        <input
            type="range"
            min="0"
            max=format!("{reach:.0}")
            step="1"
            style=format!("--thumb:{thumb:.1}%")
            title="Scroll along the slide"
            aria-label="Scroll along the slide"
            prop:value=move || format!("{:.0}", state.pan.get())
            on:input=move |e| {
                if let Ok(to) = event_target_value(&e).parse() {
                    state.pan.set(to);
                }
            }
        />
    })
}

pub(super) fn pointer_moved(state: State, e: &web_sys::PointerEvent) {
    let Some((id, x, y, false)) = state.grab.try_get_value().flatten() else {
        return;
    };
    if (e.client_x() - x).abs() > 6 || (e.client_y() - y).abs() > 6 {
        state.grab.set_value(Some((id, x, y, true)));
        state.moving.set(true);
    }
}

pub(super) fn pointer_up(state: State) {
    let Some((id, .., moved)) = state.grab.try_update_value(Option::take).flatten() else {
        return;
    };
    let onto = state.onto.get_untracked();
    state.moving.set(false);
    state.onto.set(None);
    if let (true, Some(onto)) = (moved, onto.filter(|o| *o != id)) {
        state.change(|d, at| {
            d.move_card(at, id, onto);
            at
        });
    }
}

fn boxed([x, y, w, h]: [f32; 4]) -> String {
    format!("left:{x}%;top:{y}%;width:{w}%;height:{h}%")
}

/// The cards' own boxes, under the other elements'.
pub(super) fn boxes(
    state: State,
    goes_to: impl Fn(Uuid) -> String + Send + Sync + 'static,
) -> impl IntoView {
    move || {
        state
            .cards
            .get()
            .into_iter()
            .map(|(id, at)| {
                let goes = goes_to(id);
                let pick = move || {
                    state.finish_typing();
                    state.sel.set(Vec::new());
                    state.part_sel.set(None);
                    state.card.set(Some(id));
                };
                view! {
                    <div
                        class="sd-box sd-card"
                        class:on=move || state.card.get() == Some(id)
                        class:lit=move || state.lit.with(|l| l.contains(&id))
                        class:onto=move || state.moving.get() && state.onto.get() == Some(id)
                        style=boxed(at)
                        title=goes
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            if e.button() == 0 {
                                e.prevent_default();
                                pick();
                                state.grab.set_value(Some((id, e.client_x(), e.client_y(), false)));
                            }
                        }
                        on:pointerenter=move |_| {
                            if state.moving.get_untracked() {
                                state.onto.set(Some(id));
                            }
                        }
                        on:dblclick=move |_| {
                            if state.block_now().is_some_and(|b| b.can_open()) {
                                state.toggle_open(id);
                            }
                        }
                        on:contextmenu=move |e| {
                            e.prevent_default();
                            e.stop_propagation();
                            pick();
                            let (x, y) = (e.client_x().into(), e.client_y().into());
                            state.context.set(Some([x, y, y]));
                        }
                    ></div>
                }
            })
            .collect_view()
    }
}

/// Where the "+" between two cards, and the one after the last, go.
fn gaps(cards: &[[f32; 4]]) -> Vec<(usize, f32, f32)> {
    let middle = |r: &[f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    let mut gaps: Vec<(usize, f32, f32)> = cards
        .windows(2)
        .enumerate()
        .map(|(i, pair)| {
            let (a, b) = (pair[0], pair[1]);
            let (ax, ay) = middle(&a);
            let (bx, by) = middle(&b);
            let (x, y) = if bx > a[0] + a[2] * 0.75 {
                ((a[0] + a[2] + b[0]) / 2.0, (ay + by) / 2.0)
            } else if by > a[1] + a[3] * 0.75 && (bx - ax).abs() < a[2] {
                ((ax + bx) / 2.0, (a[1] + a[3] + b[1]) / 2.0)
            } else {
                // A new row: beside the card it follows.
                (a[0] + a[2] + 1.0, ay)
            };
            (i + 1, x, y)
        })
        .collect();
    if let Some(last) = cards.last() {
        let down = cards.len() > 1 && cards[cards.len() - 2][0] == last[0];
        let (x, y) = middle(last);
        gaps.push(if down {
            (cards.len(), x, last[1] + last[3] + 2.0)
        } else {
            (cards.len(), last[0] + last[2] + 1.5, y)
        });
    }
    gaps
}

/// The words of the selected card, the "+" buttons, and the box being typed in.
pub(super) fn over(state: State) -> impl IntoView {
    let words = move || {
        let card = state.card.get();
        // A product showcase's heading is an element of the slide, not the block's.
        let own = state
            .slide()
            .is_some_and(|s| s.block().is_some_and(|b| b.kind != ShowKind::Products))
            && state.opened.get().is_none();
        state
            .parts
            .get()
            .into_iter()
            .filter(|p| Some(p.0) == card || (own && p.0.is_nil()))
            .map(|(id, field, at)| {
                view! {
                    <div
                        class="sd-box sd-part"
                        title="Type here"
                        style=boxed(at)
                        on:pointerdown=move |e| {
                            e.stop_propagation();
                            if e.button() == 0 {
                                e.prevent_default();
                                state.type_in_card(id, field, at);
                            }
                        }
                    ></div>
                }
            })
            .collect_view()
    };
    let pluses = move || {
        if state.moving.get() || state.opened.get().is_some() || state.part.get().is_some() {
            return Vec::new();
        }
        let Some(block) = state
            .slide()
            .and_then(|s| s.block().cloned())
            // On a wheel or a rolling wall there is no "between".
            .filter(|b| b.kind == ShowKind::Products)
        else {
            return Vec::new();
        };
        // In the block's order, as far as they are on the slide.
        let drawn = state.cards.get();
        let rects: Vec<[f32; 4]> = block
            .cards
            .iter()
            .map_while(|c| drawn.iter().find(|d| d.0 == c.id).map(|d| d.1))
            .collect();
        gaps(&rects)
            .into_iter()
            .filter(|(_, x, y)| (0.0..=99.0).contains(x) && (0.0..=99.0).contains(y))
            .map(|(index, x, y)| {
                view! {
                    <button
                        type="button"
                        class="sd-plus"
                        title="Add a card here"
                        aria-label="Add a card here"
                        style=format!("left:{x}%;top:{y}%")
                        on:pointerdown=|e| e.stop_propagation()
                        on:click=move |_| state.add_card(index)
                    >
                        "+"
                    </button>
                }
            })
            .collect::<Vec<_>>()
    };
    // The selected card's marker, clicked, offers the icons.
    let marker = move || {
        let card = state.card.get()?;
        let timeline = state
            .block_now()
            .is_some_and(|b| matches!(b.view, BlockView::Timeline { .. }));
        let (id, at) = state.markers.get().into_iter().find(|m| m.0 == card)?;
        timeline.then(|| {
            view! {
                <div
                    class="sd-box sd-marker"
                    title="Change icon"
                    style=boxed(at)
                    on:pointerdown=|e| e.stop_propagation()
                    on:click=move |_| state.showing.set(Some(Dialog::Marker(id)))
                ></div>
            }
        })
    };
    let typing = move || {
        state
            .part
            .get()
            .map(|(id, field, [x, y, w, h])| typing_box(state, id, field, [x, y, w, h]))
    };
    view! {
        {words}
        {marker}
        {pluses}
        {typing}
    }
}

fn typing_box(state: State, id: Uuid, field: CardField, at: [f32; 4]) -> impl IntoView {
    let limit = field.limit();
    let behind = state.deck.with_untracked(|d| d.theme.background.clone());
    // As typing makes the words grow, their box follows where they are drawn.
    let place = move || {
        let at = state
            .parts
            .with(|p| p.iter().find(|x| x.0 == id && x.1 == field).map(|x| x.2))
            .unwrap_or(at);
        boxed(at)
    };
    view! {
        <div class="sd-box on" style=place on:pointerdown=|e| e.stop_propagation()>
            {super::rich::surface(
                state,
                id,
                limit,
                String::new(),
                behind,
                Some(field),
                field.multiline(),
            )}
        </div>
    }
}

fn button(words: &'static str, run: impl Fn() + 'static) -> impl IntoView {
    view! {
        <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| run()>
            {words}
        </button>
    }
}

/// The toolbar of the selected card.
pub(super) fn card_tools(state: State) -> impl IntoView {
    let block = state.block_now();
    let id = state.card.get_untracked();
    let Some((block, card)) = block.and_then(|b| {
        let card = b.card(id?)?.clone();
        Some((b, card))
    }) else {
        return ().into_any();
    };
    let id = card.id;
    let kind = block.kind;
    let products = kind == ShowKind::Products;
    let timeline = matches!(block.view, BlockView::Timeline { .. });
    let style = match block.view {
        BlockView::Showcase { style } if products => Some(style),
        _ => None,
    };
    let open = state.opened.get() == Some(id);

    let opening = block.can_open().then(|| {
        button(if open { "Close card" } else { "Open card" }, move || {
            state.toggle_open(id)
        })
    });
    // The words are also typed by clicking them; these reach the empty ones.
    let fields: Vec<(&'static str, CardField)> = match kind {
        ShowKind::Products => {
            let mut fields = Vec::new();
            if timeline {
                fields.push(("Label", CardField::Label));
            }
            fields.push(("Title", CardField::Title));
            if open && style == Some(ShowcaseStyle::Folders) {
                fields.push(("Points", CardField::Points));
                fields.push(("Description", CardField::More));
            } else if open {
                fields.push(("Subtitle", CardField::Subtitle));
                fields.push(("Text", CardField::Body));
            }
            if !open || style == Some(ShowcaseStyle::Folders) {
                fields.push(("Short text", CardField::Text));
            }
            fields
        }
        ShowKind::CaseStudies => {
            let mut fields = vec![("Title", CardField::Title), ("Client", CardField::Client)];
            if open {
                fields.extend([
                    ("Location", CardField::Location),
                    ("Challenge", CardField::Challenge),
                    ("Approach", CardField::Approach),
                    ("Solution", CardField::Solution),
                    ("Number 1", CardField::ResultValue(0)),
                    ("Number 1 means", CardField::ResultLabel(0)),
                    ("Number 2", CardField::ResultValue(1)),
                    ("Number 2 means", CardField::ResultLabel(1)),
                    ("Number 3", CardField::ResultValue(2)),
                    ("Number 3 means", CardField::ResultLabel(2)),
                    ("Quote", CardField::Quote),
                    ("Who said it", CardField::QuoteBy),
                ]);
            }
            fields
        }
        ShowKind::Feedback | ShowKind::Welcome => {
            let mut fields = vec![
                ("Name", CardField::Title),
                ("Designation", CardField::Designation),
                ("Company", CardField::Company),
            ];
            if kind == ShowKind::Feedback {
                fields.push(("Feedback", CardField::Words));
            }
            fields
        }
    };
    let type_in = move |field: CardField| {
        let at = state.part_place(id, field);
        // After this click is done with, so the box keeps the focus.
        set_timeout(
            move || state.type_in_card(id, field, at),
            std::time::Duration::ZERO,
        );
    };
    // A case study's words and pictures are in its panel. Elsewhere a long list is one drop-down.
    let cases = kind == ShowKind::CaseStudies;
    let typed = if cases {
        ().into_any()
    } else if fields.len() > 5 {
        let mut options = vec![(0, "Choose…")];
        options.extend(fields.iter().enumerate().map(|(i, f)| (i + 1, f.0)));
        choice("Type in", options, 0, move |n: usize| {
            if let Some((_, field)) = n.checked_sub(1).and_then(|i| fields.get(i)) {
                type_in(*field);
            }
        })
        .into_any()
    } else {
        fields
            .into_iter()
            .map(|(words, field)| button(words, move || type_in(field)))
            .collect_view()
            .into_any()
    };
    // What an open card shows beside its words.
    let media = card.open.as_ref().filter(|_| open && !cases).map(|d| {
        let some = !d.media.is_empty();
        view! {
            {button("+ Picture or video", move || state.picking.set(Some(Pick::CasePicture(id))))}
            {some
                .then(|| {
                    button("Remove last picture", move || {
                        state.change_card(id, |c| {
                            if let Some(d) = &mut c.open {
                                d.media.pop();
                            }
                        })
                    })
                })}
        }
    });

    let picture = button("Card picture", move || {
        state.picking.set(Some(Pick::CardPicture(id)))
    });
    let with_picture = card.cover.map(|_| {
        view! {
            {card_number(state, id, "Rotation", 359, "°", i64::from(card.rotate), |c, to| c.rotate = to as u16)}
            {card_number(state, id, "Corner radius", 200, "px", i64::from(card.radius), |c, to| c.radius = to as u16)}
            {card_number(state, id, "Transparency", 100, "%", i64::from(card.transparency), |c, to| c.transparency = to as u8)}
            {button("Remove picture", move || state.change_card(id, |c| c.cover = None))}
        }
    });
    let focus = (style == Some(ShowcaseStyle::Strips)).then(|| {
        choice(
            "Focus",
            vec![
                (PictureFocus::Left, "Left"),
                (PictureFocus::Centre, "Centre"),
                (PictureFocus::Right, "Right"),
            ],
            card.focus,
            move |focus| state.change_card(id, |c| c.focus = focus),
        )
    });
    let marker = timeline.then(|| {
        let now = match &card.marker {
            Marker::Icon(name) => Some(view! { <MarkerIcon id=name.clone() /> }),
            _ => None,
        };
        view! {
            <button type="button" class="fx-btn fx-btn-sm sd-icon-now"
                title="Choose what the marker shows"
                on:click=move |_| state.showing.set(Some(Dialog::Marker(id)))>
                {now}
                "Change icon"
            </button>
        }
    });
    let filters = block
        .filters
        .iter()
        .filter(|_| frames_core::SHOW_FILTERS)
        .map(|f| {
            let (filter, on) = (f.id, card.filters.contains(&f.id));
            let label = f.label.clone();
            view! {
                <button
                    type="button"
                    class="fx-btn fx-btn-sm"
                    class:on=on
                    aria-pressed=on.to_string()
                    title="Filter"
                    on:click=move |_| {
                        state.change_card(id, |c| {
                            if on {
                                c.filters.retain(|x| *x != filter);
                            } else {
                                c.filters.push(filter);
                            }
                        })
                    }
                >
                    {label}
                </button>
            }
        })
        .collect_view();
    let link = if state.link_target().is_none() && block.can_open() {
        "Opens in place".into_any()
    } else {
        ().into_any()
    };
    view! {
        {opening}
        {typed}
        {media}
        {matches!(kind, ShowKind::Products | ShowKind::CaseStudies)
            .then(|| {
                view! {
                    {picture}
                    {with_picture}
                }
            })}
        {focus}
        {marker}
        {filters}
        {link}
    }
    .into_any()
}

/// Every icon, drawn, with the marker's other two choices: the label, or a picture.
pub(super) fn marker_picker(state: State, id: Uuid, close: Callback<()>) -> impl IntoView {
    let current = state
        .block_now()
        .and_then(|b| b.card(id).map(|c| c.marker.clone()));
    let on = match &current {
        Some(Marker::Icon(name)) => Some(name.clone()),
        _ => None,
    };
    let pick = Callback::new(move |name: &'static str| {
        state.change_card(id, |c| c.marker = Marker::Icon(name.to_string()));
        close.run(());
    });
    view! {
        <Modal title="Choose an icon" on_close=close>
            <div class="fx-actions">
                {button("Show the label instead", move || {
                    state.change_card(id, |c| c.marker = Marker::Year);
                    close.run(());
                })}
                {button("Use a picture…", move || {
                    close.run(());
                    state.picking.set(Some(Pick::Marker(id)));
                })}
            </div>
            {icon_grid(on, pick)}
        </Modal>
    }
}

/// What case studies, feedback walls and guest lists have of their own.
fn own_tools(state: State, block: &SmartBlock) -> impl IntoView {
    if block.kind == ShowKind::Products {
        return ().into_any();
    }
    // The heading and the rest, also typed by clicking them where they show.
    let type_in = move |field: CardField| {
        let at = state.part_place(Uuid::nil(), field);
        set_timeout(
            move || state.type_in_card(Uuid::nil(), field, at),
            std::time::Duration::ZERO,
        );
    };
    let words: &[(&'static str, CardField)] = match block.kind {
        ShowKind::Welcome => &[("Headline", CardField::Headline), ("Line", CardField::Line)],
        ShowKind::Feedback => &[
            ("Heading", CardField::Heading),
            ("Subtitle", CardField::Subtitle),
            ("QR title", CardField::QrTitle),
            ("QR line", CardField::QrLine),
        ],
        _ => &[
            ("Heading", CardField::Heading),
            ("Subtitle", CardField::Subtitle),
        ],
    };
    let words = words
        .iter()
        .map(|&(name, field)| button(name, move || type_in(field)))
        .collect_view();
    let wall = block.wall.as_ref().map(|wall| {
        let change = move |f: Box<dyn FnOnce(&mut FeedbackWall)>| {
            state.on_slide(|s| {
                if let Some(wall) = s.block_mut().and_then(|b| b.wall.as_mut()) {
                    f(wall);
                }
            })
        };
        view! {
            {choice(
                "Speed",
                vec![(WallSpeed::Slow, "Slow"), (WallSpeed::Medium, "Medium")],
                wall.speed,
                move |speed| change(Box::new(move |w| w.speed = speed)),
            )}
            <label class="sd-tool">
                "Form link"
                <input
                    class="fx-input"
                    placeholder="https://…"
                    prop:value=wall.link.clone()
                    on:change=move |e| {
                        let link = event_target_value(&e);
                        change(Box::new(move |w| w.link = link));
                    }
                />
            </label>
        }
    });
    let guests = block.welcome.as_ref().map(|w| {
        let background = (w.design != WelcomeDesign::Together).then(|| {
            button("Guest screen picture", move || {
                state.picking.set(Some(Pick::GuestBackground))
            })
        });
        view! {
            {button("Client logo", move || state.picking.set(Some(Pick::ClientLogo)))}
            {background}
        }
    });
    view! {
        {words}
        {wall}
        {guests}
    }
    .into_any()
}

/// With nothing selected on a slide with a timeline or showcase: adding cards, and the filters.
pub(super) fn block_tools(state: State, block: &SmartBlock) -> impl IntoView {
    let add_words = match block.kind {
        ShowKind::Products => "+ Add card",
        ShowKind::CaseStudies => "+ Add case study",
        ShowKind::Feedback => "+ Add feedback",
        ShowKind::Welcome => "+ Add guest",
    };
    let add = button(add_words, move || state.add_card(usize::MAX));
    let filtered = match (block.kind, &block.view) {
        (ShowKind::Feedback | ShowKind::Welcome, _) => false,
        (ShowKind::CaseStudies, _) | (_, BlockView::Timeline { .. }) => true,
        (_, BlockView::Showcase { style }) => {
            *style == ShowcaseStyle::Grid || !block.filters.is_empty()
        }
    };
    let own = own_tools(state, block);
    if !filtered || !frames_core::SHOW_FILTERS {
        return view! {
            {add}
            {own}
        }
        .into_any();
    }
    let colours: Vec<String> = state
        .deck
        .with_untracked(|d| d.theme.inks().into_iter().map(|(_, hex)| hex).collect());
    let rows = block
        .filters
        .iter()
        .map(|f| {
            let (id, now) = (f.id, f.color.clone());
            let swatches = colours
                .iter()
                .map(|hex| {
                    let (hex, set) = (hex.clone(), hex.clone());
                    view! {
                        <button
                            type="button"
                            class="sd-swatch"
                            class:on=hex == now
                            title="Filter colour"
                            aria-label="Filter colour"
                            style=format!("background:{hex}")
                            on:click=move |_| {
                                let set = set.clone();
                                state.change(|d, at| {
                                    d.change_filter(at, id, |f| f.color = set);
                                    at
                                });
                            }
                        ></button>
                    }
                })
                .collect_view();
            view! {
                <span class="sd-tool sd-filter">
                    <input
                        class="fx-input"
                        aria-label="Filter name"
                        maxlength="24"
                        prop:value=f.label.clone()
                        on:change=move |e| {
                            let label = event_target_value(&e);
                            state.change(|d, at| {
                                d.change_filter(at, id, |f| f.label = label);
                                at
                            });
                        }
                    />
                    {swatches}
                    {button("×", move || {
                        state.change(|d, at| {
                            d.remove_filter(at, id);
                            at
                        })
                    })}
                </span>
            }
        })
        .collect_view();
    view! {
        {add}
        {own}
        {rows}
        {toggle("+ Filter", false, move || {
            state.change(|d, at| {
                d.add_filter(at);
                at
            })
        })}
    }
    .into_any()
}

/// "Create a linked slide?", after a card is added.
pub(super) fn question(state: State) -> impl IntoView {
    move || {
        state.ask.get().map(|id| {
            let close = Callback::new(move |()| state.ask.set(None));
            view! {
                <Modal title="Create a linked slide?" on_close=close>
                    <p>"Tapping the new card will open it."</p>
                    <div class="sd-ask">
                        <ui::Button on:click=move |_| state.ask.set(None)>"Not now"</ui::Button>
                        <ui::Button
                            kind=ui::Kind::Primary
                            on:click=move |_| {
                                state.ask.set(None);
                                state.change(|d, at| {
                                    d.add_card_slide(at, id);
                                    at
                                });
                            }
                        >
                            "Create slide"
                        </ui::Button>
                    </div>
                </Modal>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::gaps;

    #[test]
    fn plus_buttons_sit_between_the_cards() {
        let row = [[10.0, 40.0, 20.0, 20.0], [40.0, 40.0, 20.0, 20.0]];
        let found = gaps(&row);
        assert_eq!(found[0], (1, 35.0, 50.0));
        assert_eq!(found[1].0, 2);
        let column = [[10.0, 10.0, 20.0, 20.0], [10.0, 40.0, 20.0, 20.0]];
        assert_eq!(gaps(&column)[0], (1, 20.0, 35.0));
    }
}

/// A slider (with a typed number) for one number of a card's picture.
fn card_number(
    state: State,
    id: Uuid,
    label: &'static str,
    max: i64,
    unit: &'static str,
    now: i64,
    set: fn(&mut Card, i64),
) -> impl IntoView {
    number_control(label, now, max, unit, move |to, again| {
        let apply = |s: &mut frames_core::Slide| {
            if let Some(card) = s
                .block_mut()
                .and_then(|b| b.cards.iter_mut().find(|c| c.id == id))
            {
                set(card, to);
            }
        };
        if again {
            state.on_slide_again(apply);
        } else {
            state.on_slide(apply);
        }
    })
}
