//! The new editor, being built: a frame as a deck of slides. It works on a trial copy kept in
//! this browser; the saved frame is never written. So far: the layout, the slide list, and editing
//! text, shapes, lines and pictures.

mod canvas;
mod cards;
mod case_panel;
mod frame;
mod insert;
mod measure;
mod rich;
mod sections;
mod slider;
mod tools;
mod words;

use super::overlays::PreviewFrame;
use crate::{
    api::{self, FrameDoc},
    icons::Icon,
    ui,
};
use frames_core::{
    AlignTo, BlockView, Card, CardField, Deck, InteractiveFrame, LayerShape, Link, Marker, Order,
    ShowKind, ShowcaseStyle, Slide, SlideElement, SlideKind, SliderItem, TextRole, Transition,
};
use frames_render::{MediaKinds, SlideStill};
use leptos::{ev, prelude::*, task::spawn_local, wasm_bindgen::JsCast, web_sys};
use leptos_router::hooks::use_params_map;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// How many changes can be undone.
const UNDO_MAX: usize = 50;

#[derive(Serialize, Deserialize)]
struct Trial {
    name: String,
    deck: Deck,
}

fn key(slug: &str) -> String {
    format!("frames-deck:{slug}")
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[derive(Clone)]
struct Opened {
    slug: String,
    name: String,
    deck: Deck,
    kinds: MediaKinds,
    meta: frame::Meta,
    brand: Option<Uuid>,
}

/// Drops the copy kept in this browser.
fn forget(slug: &str) {
    if let Some(s) = storage() {
        let _ = s.remove_item(&key(slug));
    }
}

/// The saved slides; else the trial copy made before slides were saved; else the frame converted.
async fn open(slug: String) -> Result<Opened, String> {
    let kinds = api::media_kinds().await;
    let mut doc: FrameDoc = api::frame_by_slug(&slug).await?;
    // Anything not yet on the server wins over what it sent.
    let url = super::state::doc_url(false, doc.id);
    super::state::restore(&url, &mut doc.content, &mut doc.name);
    let mut original = doc.content;
    let mut frame: InteractiveFrame = serde_json::from_value(original.clone())
        .map_err(|e| format!("This frame cannot be opened here: {e}"))?;
    let meta = frame::Meta {
        id: doc.id,
        main_type: frame.main_type(),
    };
    let saved = frame.deck.take();
    if let Some(map) = original.as_object_mut() {
        map.remove("deck");
    }
    let trial = || {
        storage()
            .and_then(|s| s.get_item(&key(&slug)).ok().flatten())
            .and_then(|text| serde_json::from_str::<Trial>(&text).ok())
            .map(|t| Box::new(t.deck))
    };
    let mut deck = match saved.or_else(trial) {
        Some(mut deck) => {
            deck.theme = frame.theme.clone();
            (deck.width, deck.height) = (frame.width, frame.height);
            *deck
        }
        None => Deck::from_frame(&frame, original.clone(), &|id| kinds.is_video(id))?.0,
    };
    deck.original = original;
    deck.settle_corners();
    Ok(Opened {
        slug,
        name: doc.name,
        deck,
        kinds,
        meta,
        brand: doc.brand_id,
    })
}

#[component]
pub fn SlidesPage() -> impl IntoView {
    let params = use_params_map();
    let loaded = RwSignal::new(None::<Result<Opened, String>>);
    // Raised to open the frame again from what is saved.
    let again = RwSignal::new(0u32);
    Effect::new(move |_| {
        again.track();
        let slug = params.with(|p| p.get("slug")).unwrap_or_default();
        loaded.set(None);
        spawn_local(async move { loaded.set(Some(open(slug).await)) });
    });
    move || match loaded.get() {
        None => view! { <p class="sd-note">"Loading…"</p> }.into_any(),
        Some(Err(e)) => view! {
            <p class="sd-note">{e} " " <a href="/frames">"Back to frames"</a></p>
        }
        .into_any(),
        Some(Ok(opened)) => view! { <SlidesEditor opened again /> }.into_any(),
    }
}

/// What the media library was opened for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pick {
    Picture,
    Video,
    Replace(Uuid),
    Background,
    CardPicture(Uuid),
    /// The picture in a timeline card's marker.
    Marker(Uuid),
    /// A new item at the end of a slider.
    SliderPicture(Uuid),
    SliderVideo(Uuid),
    SliderReplace(Uuid, usize),
    /// A slider video's voice-over.
    Voice(Uuid, usize),
    /// A picture or video inside an open card.
    CasePicture(Uuid),
    ClientLogo,
    /// The picture behind a guest list.
    GuestBackground,
}

#[derive(Clone, Copy)]
struct State {
    /// The deck without its original content, which is only carried along.
    deck: RwSignal<Deck>,
    original: StoredValue<serde_json::Value>,
    at: RwSignal<usize>,
    undo: RwSignal<Vec<(Deck, usize)>>,
    redo: RwSignal<Vec<(Deck, usize)>>,
    failed: RwSignal<bool>,
    slug: StoredValue<String>,
    name: StoredValue<String>,
    /// The selected elements of the slide being shown.
    sel: RwSignal<Vec<Uuid>>,
    /// The element being typed in, and the words so far.
    typing: RwSignal<Option<Uuid>>,
    /// The text being typed in a text box, as paragraphs; `rich_rev` says it must be drawn again.
    rich: RwSignal<Option<rich::Rich>>,
    rich_rev: RwSignal<u32>,
    draft: RwSignal<String>,
    clipboard: RwSignal<Vec<SlideElement>>,
    /// How many times the copied items have been pasted since the copy, each a step further.
    pasted: RwSignal<u32>,
    picking: RwSignal<Option<Pick>>,
    /// The list of places the selected element can lead to is open.
    linking: RwSignal<bool>,
    /// Where the right-click menu of the selection is open.
    context: RwSignal<Option<[f64; 3]>>,
    drag: StoredValue<Option<canvas::Drag>>,
    /// The box being drawn over empty space to select what it touches.
    lasso: RwSignal<Option<canvas::Lasso>>,
    /// Items outlined by the Sections panel (not a selection).
    lit: RwSignal<Vec<Uuid>>,
    /// "Make this a section" asking for a title: where the box goes, and what is being made one.
    naming: RwSignal<Option<([f64; 3], Vec<Uuid>)>>,
    name_draft: RwSignal<String>,
    /// Where the dragged elements are now; the deck changes when they are let go.
    live: RwSignal<Vec<(Uuid, [f32; 4])>>,
    /// The selected card of the smart block.
    card: RwSignal<Option<Uuid>>,
    /// Where each element and each card is drawn, in percent of the slide.
    fits: RwSignal<Vec<(Uuid, [f32; 4])>>,
    cards: RwSignal<Vec<(Uuid, [f32; 4])>>,
    guides: RwSignal<(Option<f32>, Option<f32>)>,
    /// Where each card's words are drawn.
    parts: RwSignal<Vec<(Uuid, CardField, [f32; 4])>>,
    /// Where each timeline card's marker is drawn.
    markers: RwSignal<Vec<(Uuid, [f32; 4])>>,
    /// The words of a card being typed in, and where.
    part: RwSignal<Option<(Uuid, CardField, [f32; 4])>>,
    /// The card's words that are selected (typing or not): the Text panel acts on them. Counts
    /// only while their card is the selected one.
    part_sel: RwSignal<Option<(Uuid, CardField)>>,
    /// The deck as it was when typing in a card began: the one step of undo for what is typed.
    origin: StoredValue<Option<(Deck, usize)>>,
    /// The strip or folder shown open.
    opened: RwSignal<Option<Uuid>>,
    /// How far along a long track the canvas is.
    pan: RwSignal<f64>,
    /// The long track on the shown slide: how far it moves, its visible length, downwards or not.
    track: RwSignal<(f64, f64, bool)>,
    /// A card pressed: it, where, and whether it has been dragged.
    grab: StoredValue<Option<(Uuid, i32, i32, bool)>>,
    moving: RwSignal<bool>,
    /// The card a dragged card is over.
    onto: RwSignal<Option<Uuid>>,
    /// The new card asked about: should it have a slide?
    ask: RwSignal<Option<Uuid>>,
    /// The item of the selected slider that is shown.
    item: RwSignal<usize>,
    touch: RwSignal<Option<Uuid>>,
    /// The next click on the picture places a touchpoint.
    placing: RwSignal<bool>,
    /// Where each slider's picture is drawn.
    pics: RwSignal<Vec<(Uuid, [f32; 4])>>,
    touch_drag: StoredValue<Option<slider::TouchDrag>>,
    /// Where a dragged touchpoint is now, on its picture (0 to 1), and the size on the slider.
    touch_at: RwSignal<Option<(Uuid, f32, f32)>>,
    sizing: RwSignal<Option<(Uuid, u16)>>,
    /// The map dialog: the slider, and which item (none adds one).
    mapping: RwSignal<Option<(Uuid, Option<usize>)>>,
    meta: StoredValue<frame::Meta>,
    brand: RwSignal<Option<Uuid>>,
    save: RwSignal<super::state::Save>,
    error: RwSignal<Option<String>>,
    /// The panel and dialog opened from the Frame menu or the header.
    side: RwSignal<Option<frame::Side>>,
    /// The Insert panel, open until its × is clicked; what is selected shows its own panel over it.
    insert: RwSignal<Option<insert::View>>,
    showing: RwSignal<Option<frame::Dialog>>,
    /// The next selection leaves the panel open: it was placed from the panel.
    keep_side: StoredValue<bool>,
    /// Something was just inserted while the Insert panel was open: the panel stays until an item
    /// on the slide is clicked.
    held: RwSignal<bool>,
}

impl State {
    /// A change: kept in this browser for Preview, and saved.
    fn keep(self) {
        self.keep_here();
        frame::save(self);
    }

    fn keep_here(self) {
        let mut deck = self.deck.get_untracked();
        deck.original = self.original.get_value();
        let trial = Trial {
            name: self.name.get_value(),
            deck,
        };
        let ok = serde_json::to_string(&trial).ok().is_some_and(|text| {
            storage().is_some_and(|s| s.set_item(&key(&self.slug.get_value()), &text).is_ok())
        });
        self.failed.set(!ok);
    }

    /// One change to the slides; the change says which slide to show after it.
    fn change(self, f: impl FnOnce(&mut Deck, usize) -> usize) {
        let before = (self.deck.get_untracked(), self.at.get_untracked());
        let mut deck = before.0.clone();
        let to = f(&mut deck, before.1);
        self.undo.update(|u| {
            u.push(before);
            if u.len() > UNDO_MAX {
                u.remove(0);
            }
        });
        self.redo.update(Vec::clear);
        self.at.set(to);
        self.deck.set(deck);
        self.keep();
    }

    fn step(self, from: RwSignal<Vec<(Deck, usize)>>, to: RwSignal<Vec<(Deck, usize)>>) {
        let Some((deck, at)) = from.try_update(Vec::pop).flatten() else {
            return;
        };
        to.update(|t| t.push((self.deck.get_untracked(), self.at.get_untracked())));
        self.at.set(at);
        self.deck.set(deck);
        self.keep();
    }

    /// The slide being shown.
    fn slide(self) -> Option<Slide> {
        let at = self.at.get();
        self.deck.with(|d| d.slides.get(at).cloned())
    }

    fn slide_now(self) -> Option<Slide> {
        let at = self.at.get_untracked();
        self.deck.with_untracked(|d| d.slides.get(at).cloned())
    }

    /// One change to the slide being shown.
    fn on_slide(self, f: impl FnOnce(&mut Slide)) {
        self.change(|d, at| {
            if let Some(slide) = d.slides.get_mut(at) {
                f(slide);
            }
            at
        });
    }

    /// Like `on_slide`, but joins the step already on the undo list (a slider being dragged).
    fn on_slide_again(self, f: impl FnOnce(&mut Slide)) {
        let at = self.at.get_untracked();
        let mut deck = self.deck.get_untracked();
        if let Some(slide) = deck.slides.get_mut(at) {
            f(slide);
        }
        self.deck.set(deck);
        self.keep();
    }

    fn start_typing(self, id: Uuid) {
        let words = self.slide_now().and_then(|s| match &s.element(id)?.kind {
            SlideKind::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
        if let Some(words) = words {
            self.sel.set(vec![id]);
            self.draft.set(words);
            // A text is typed as paragraphs, so styled words keep their styles.
            let paras = self.slide_now().and_then(|s| match &s.element(id)?.kind {
                SlideKind::Text { text, rich, .. } => {
                    Some(frames_core::shown_paragraphs(text, rich))
                }
                _ => None,
            });
            self.rich.set(paras.map(|p| rich::Rich::new(id, p)));
            self.typing.set(Some(id));
        }
    }

    /// Keeps what was typed. Safe to call when nothing is being typed.
    fn finish_typing(self) {
        self.finish_card_typing();
        let Some(id) = self.typing.try_get_untracked().flatten() else {
            return;
        };
        self.typing.set(None);
        let typed = self.rich.try_update(Option::take).flatten();
        let words = self.draft.get_untracked();
        if let Some(typed) = typed.filter(|t| t.id == id) {
            let words = frames_core::words_of(&typed.paras);
            let paras = typed.paras;
            let now = self.slide_now().and_then(|s| match &s.element(id)?.kind {
                SlideKind::Text { text, rich, .. } => Some((text.clone(), rich.clone())),
                _ => None,
            });
            let rich_now = if frames_core::is_plain(&paras) {
                Vec::new()
            } else {
                paras
            };
            if now.is_some_and(|(text, rich)| text != words || rich != rich_now) {
                self.on_slide(|s| {
                    if let Some(SlideKind::Text { text, rich, .. }) =
                        s.element_mut(id).map(|e| &mut e.kind)
                    {
                        *text = words;
                        *rich = rich_now;
                    }
                });
            }
            return;
        }
        let table = self.slide_now().and_then(|s| match &s.element(id)?.kind {
            SlideKind::Table(t) => Some(t.clone()),
            _ => None,
        });
        if let Some(mut table) = table {
            if let Ok(typed) = serde_json::from_str::<Vec<String>>(&words) {
                let before = table.clone();
                for (cell, text) in table.cells.iter_mut().zip(typed) {
                    cell.text = text;
                }
                if table != before {
                    self.on_slide(|s| {
                        if let Some(e) = s.element_mut(id) {
                            e.kind = SlideKind::Table(table);
                        }
                    });
                }
            }
            return;
        }
        let changed = self
            .slide_now()
            .and_then(|s| match &s.element(id)?.kind {
                SlideKind::Text { text, .. } => Some(*text != words),
                _ => None,
            })
            .unwrap_or(false);
        if changed {
            self.on_slide(|s| {
                if let Some(e) = s.element_mut(id) {
                    if let SlideKind::Text { text, rich, .. } = &mut e.kind {
                        // Styled words keep their paragraphs' looks through the retyping.
                        if !rich.is_empty() {
                            *rich = frames_core::retext(rich, &words);
                        }
                        *text = words;
                    }
                }
            });
        }
    }

    /// A new element in the middle of the slide, selected.
    fn insert(self, kind: SlideKind, w: f32, h: f32) {
        self.insert_at(kind, [(100.0 - w) / 2.0, (100.0 - h) / 2.0, w, h]);
    }

    /// A logo dragged from the panel, centred where it is let go.
    fn drop_logo(self, e: &web_sys::DragEvent) {
        let Some(media) = e
            .data_transfer()
            .and_then(|d| d.get_data(frame::LOGO_DRAG).ok())
            .and_then(|id| id.parse::<Uuid>().ok())
        else {
            return;
        };
        e.prevent_default();
        let Some(slide) = document()
            .query_selector(".sd-canvas .sd-over")
            .ok()
            .flatten()
        else {
            return;
        };
        let r = slide.get_bounding_client_rect();
        let (w, h) = (14.0, 9.0);
        let along = |at: i32, from: f64, length: f64, size: f32| {
            let middle = (f64::from(at) - from) / length.max(1.0) * 100.0;
            (middle as f32 - size / 2.0).clamp(0.0, 100.0 - size)
        };
        let x = along(e.client_x(), r.left(), r.width(), w);
        let y = along(e.client_y(), r.top(), r.height(), h);
        self.keep_side.set_value(true);
        self.insert_at(SlideKind::Image { media: Some(media) }, [x, y, w, h]);
    }

    fn insert_at(self, kind: SlideKind, bounds: [f32; 4]) {
        self.finish_typing();
        let mut element = SlideElement::new(Uuid::new_v4(), bounds, kind);
        frames_core::settle_inks(&mut element);
        let id = element.id;
        let mut put = id;
        self.on_slide(|s| put = s.paste(&[element]).first().copied().unwrap_or(id));
        // What was inserted opens its own panel (Insert returns when it is closed).
        self.held.set(false);
        self.keep_side.set_value(true);
        self.sel.set(vec![put]);
    }

    fn transition(self, to: Transition) {
        self.on_slide(|s| s.transition = to);
    }

    fn insert_text(self) {
        self.insert(
            SlideKind::Text {
                text: String::new(),
                style: Default::default(),
                role: TextRole::Plain,
                rich: Vec::new(),
                // Its width stays as set; the words wrap and the box grows if they need room.
                fixed: true,
            },
            30.0,
            10.0,
        );
        if let Some(id) = self.sel.get_untracked().first() {
            self.start_typing(*id);
        }
    }

    fn insert_shape(self, shape: LayerShape) {
        let (w, h) = match shape {
            LayerShape::Line => (30.0, 3.0),
            _ => (20.0, 30.0),
        };
        self.insert(
            SlideKind::Shape {
                shape,
                ink: Default::default(),
            },
            w,
            h,
        );
    }

    fn picked(self, pick: Pick, media: Uuid) {
        self.picking.set(None);
        match pick {
            Pick::Picture | Pick::Video => {
                self.insert(SlideKind::Image { media: Some(media) }, 30.0, 40.0);
            }
            Pick::Replace(id) => self.on_slide(|s| {
                if let Some(e) = s.element_mut(id) {
                    // A logo given another picture is that picture.
                    e.kind = SlideKind::Image { media: Some(media) };
                    e.map = None;
                }
            }),
            Pick::Background => self.on_slide(|s| s.background = Some(media)),
            Pick::CardPicture(card) => self.change(|d, at| {
                d.change_card(at, card, |c| (c.cover, c.rotate) = (Some(media), 0));
                at
            }),
            Pick::Marker(card) => self.change(|d, at| {
                d.change_card(at, card, |c| c.marker = Marker::Image(media));
                at
            }),
            Pick::SliderPicture(_)
            | Pick::SliderVideo(_)
            | Pick::SliderReplace(..)
            | Pick::Voice(..) => self.picked_for_slider(pick, media),
            Pick::CasePicture(card) => self.change(|d, at| {
                d.change_card(at, card, |c| {
                    if let Some(open) = &mut c.open {
                        open.media.push(SliderItem::new(media).media);
                    }
                });
                at
            }),
            Pick::ClientLogo | Pick::GuestBackground => self.on_slide(|s| {
                if let Some(welcome) = s.block_mut().and_then(|b| b.welcome.as_mut()) {
                    if pick == Pick::ClientLogo {
                        welcome.client_logo = Some(media);
                    } else {
                        welcome.background = Some(media);
                    }
                }
            }),
        }
    }

    /// The selected card, with whether it can lead anywhere (Strips and Folders open in place).
    fn card_now(self) -> Option<(Card, bool)> {
        let id = self.card.get_untracked()?;
        self.slide_now()?
            .elements
            .iter()
            .find_map(|e| match &e.kind {
                SlideKind::Block(b) => b
                    .cards
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| (c.clone(), c.open.is_none())),
                _ => None,
            })
    }

    /// Where the selection leads now, if it can lead anywhere: a card, one element, or a group.
    fn link_target(self) -> Option<Option<Link>> {
        if self.card.get_untracked().is_some() {
            return self.card_now().filter(|c| c.1).map(|c| c.0.link);
        }
        let sel = self.sel.get_untracked();
        let slide = self.slide_now()?;
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| sel.contains(&e.id))
            .collect();
        let first = picked.first()?;
        let together = picked.len() == 1
            || (first.group.is_some() && picked.iter().all(|e| e.group == first.group));
        (together && picked.iter().all(|e| e.can_link())).then_some(first.link)
    }

    /// For the right-click rows: whether the selection (one or more elements, no smart block or
    /// card) can lead somewhere, and where all of it leads now.
    fn selection_link(self) -> Option<Option<Link>> {
        if self.card.get_untracked().is_some() {
            return None;
        }
        let sel = self.sel.get_untracked();
        let slide = self.slide_now()?;
        let picked: Vec<&SlideElement> = slide
            .elements
            .iter()
            .filter(|e| sel.contains(&e.id))
            .collect();
        let first = picked.first()?;
        picked.iter().all(|e| e.can_link()).then(|| {
            picked
                .iter()
                .all(|e| e.link == first.link)
                .then_some(first.link)
                .flatten()
        })
    }

    /// Several elements are grouped first, so the group is what leads somewhere.
    fn link_selection(self) {
        let sel = self.sel.get_untracked();
        let apart = self.slide_now().is_some_and(|s| {
            let mut groups = s
                .elements
                .iter()
                .filter(|e| sel.contains(&e.id))
                .map(|e| e.group);
            let first = groups.next().flatten();
            sel.len() > 1 && (first.is_none() || groups.any(|g| g != first))
        });
        if apart {
            self.group(true);
        }
        self.open_links();
    }

    /// Asks for the new section's title, in a box at `at`.
    fn ask_section_title(self, at: [f64; 3]) {
        self.finish_typing();
        let sel = self.sel.get_untracked();
        if sel.is_empty() {
            return;
        }
        let guess = self
            .deck
            .with_untracked(|d| d.section_title_guess(self.at.get_untracked(), &sel));
        self.name_draft.set(guess);
        self.naming.set(Some((at, sel)));
    }

    /// Makes the section, naming it `title` (never empty). It leads nowhere until it is linked.
    fn make_section_named(self, title: &str) {
        let title = title.trim().to_string();
        let Some((_, sel)) = self.naming.get_untracked() else {
            return;
        };
        if title.is_empty() {
            return;
        }
        self.naming.set(None);
        self.change(|d, at| {
            d.make_section_titled(at, &sel, &title);
            at
        });
        // The section stays selected: its panel opens.
        self.sel.set(sel);
    }

    /// The name of the section the selection is, if it is one.
    fn section_name(self) -> Option<String> {
        if self.card.get_untracked().is_some() {
            return None;
        }
        let sel = self.sel.get_untracked();
        let at = self.at.get_untracked();
        self.deck.with_untracked(|d| d.section_name(at, &sel))
    }

    /// Renames the section holding `items` (not the slide it leads to).
    fn rename_section(self, items: &[Uuid], name: &str) {
        if name.trim().is_empty() {
            return;
        }
        let name = name.to_string();
        self.change(|d, at| {
            d.rename_section(at, items, &name);
            at
        });
    }

    /// Takes the section holding `items` apart: no name, no group, no link. One undo step.
    fn ungroup_section(self, items: &[Uuid]) {
        self.finish_typing();
        self.linking.set(false);
        self.change(|d, at| {
            d.ungroup_section(at, items);
            at
        });
        self.lit.set(Vec::new());
    }

    /// Link, "New slide": a slide named for the section, after the last section slide, linked.
    fn link_new_slide(self) {
        self.linking.set(false);
        let sel = self.sel.get_untracked();
        self.change(|d, at| {
            d.link_new_slide(at, &sel);
            at
        });
    }

    fn rename_slide(self, id: Uuid, name: &str) {
        if name.trim().is_empty() {
            return;
        }
        let name = name.to_string();
        self.change(|d, at| {
            d.rename_slide(id, &name);
            at
        });
    }

    fn open_slide(self, id: Uuid) {
        let at = self
            .deck
            .with_untracked(|d| d.slides.iter().position(|s| s.id == id));
        if let Some(at) = at {
            self.sel.set(Vec::new());
            self.at.set(at);
        }
    }

    fn open_linked(self) {
        if let Some(Some(Link::Slide(to))) = self.selection_link() {
            let at = self
                .deck
                .with_untracked(|d| d.slides.iter().position(|s| s.id == to));
            if let Some(at) = at {
                self.sel.set(Vec::new());
                self.at.set(at);
            }
        }
    }

    /// Opens the list of places, after the click or key that asked for it is done with.
    fn open_links(self) {
        if self.link_target().is_some() {
            self.finish_typing();
            self.held.set(false);
            self.side.set(None);
            set_timeout(move || self.linking.set(true), std::time::Duration::ZERO);
        }
    }

    fn set_link(self, link: Option<Link>) {
        self.linking.set(false);
        let card = self.card.get_untracked();
        let sel = self.sel.get_untracked();
        self.on_slide(|s| {
            // What is grouped leads one way: the same link on every member.
            if card.is_none() {
                s.set_link(&sel, link);
            }
            for e in &mut s.elements {
                if let SlideKind::Block(block) = &mut e.kind {
                    for c in &mut block.cards {
                        if Some(c.id) == card {
                            c.link = link;
                        }
                    }
                }
            }
        });
    }

    /// Shows the Slide panel (nothing selected) and brings one of its sections into view.
    fn show_slide_panel(self, section: &'static str) {
        self.finish_typing();
        self.sel.set(Vec::new());
        self.card.set(None);
        self.touch.set(None);
        self.picking.set(None);
        self.side.set(None);
        self.insert.set(None);
        set_timeout(
            move || {
                if let Some(el) = document().get_element_by_id(section) {
                    el.scroll_into_view();
                }
            },
            std::time::Duration::from_millis(30),
        );
    }

    fn selected(self) -> bool {
        !self.sel.with_untracked(Vec::is_empty)
    }

    fn copy(self) {
        let sel = self.sel.get_untracked();
        if let Some(copies) = self.slide_now().map(|s| s.copies(&sel)) {
            if !copies.is_empty() {
                self.clipboard.set(copies);
                self.pasted.set(0);
            }
        }
    }

    fn remove(self) {
        if self.card.get_untracked().is_some() {
            return self.remove_card();
        }
        let sel = self.sel.get_untracked();
        self.on_slide(|s| s.remove(&sel));
        self.sel.set(Vec::new());
    }

    fn cut(self) {
        self.copy();
        self.remove();
    }

    fn put(self, items: &[SlideElement]) {
        if items.is_empty() {
            return;
        }
        let mut ids = Vec::new();
        self.on_slide(|s| ids = s.paste(items));
        self.sel.set(ids);
    }

    /// Pastes the copied items a step (about 20 px) right and down from where they were copied;
    /// each paste goes one step further.
    fn paste(self) {
        let (w, h) = self
            .deck
            .with_untracked(|d| (d.width.max(1) as f32, d.height.max(1) as f32));
        let n = self.pasted.get_untracked() + 1;
        self.pasted.set(n);
        let step = n as f32 * 20.0;
        self.put_by(step / w * 100.0, step / h * 100.0);
    }

    /// Pastes the copied items with their top left corner at (`x`, `y`), percent of the slide.
    fn paste_at(self, x: f32, y: f32) {
        let items = self.clipboard.get_untracked();
        let left = items.iter().map(|e| e.x).fold(f32::MAX, f32::min);
        let top = items.iter().map(|e| e.y).fold(f32::MAX, f32::min);
        if !items.is_empty() {
            self.put_by(x - left, y - top);
        }
    }

    fn put_by(self, dx: f32, dy: f32) {
        let items = self.clipboard.get_untracked();
        if items.is_empty() {
            return;
        }
        let mut ids = Vec::new();
        self.on_slide(|s| ids = s.paste_by(&items, dx, dy));
        if !ids.is_empty() {
            self.sel.set(ids);
        }
    }

    fn copy_here(self) {
        if self.card.get_untracked().is_some() {
            return self.duplicate_card();
        }
        let sel = self.sel.get_untracked();
        if let Some(copies) = self.slide_now().map(|s| s.copies(&sel)) {
            self.put(&copies);
        }
    }

    fn select_all(self) {
        let all = self.slide_now().map_or_else(Vec::new, |s| {
            s.elements
                .iter()
                .filter(|e| !matches!(e.kind, SlideKind::Block(_)))
                .map(|e| e.id)
                .collect()
        });
        self.sel.set(all);
    }

    fn arrange(self, order: Order) {
        let sel = self.sel.get_untracked();
        self.on_slide(|s| s.arrange(&sel, order));
    }

    fn align(self, to: AlignTo) {
        let sel = self.sel.get_untracked();
        let fits = self.fits.get_untracked();
        self.on_slide(|s| {
            // Lined up by what is drawn, and each element moved as far as its drawing moves.
            let mut seen = s.clone();
            for e in &mut seen.elements {
                if let Some((_, at)) = fits.iter().find(|f| f.0 == e.id) {
                    [e.x, e.y, e.w, e.h] = *at;
                }
            }
            let before = seen.clone();
            seen.align(&sel, to);
            for (now, was) in seen.elements.iter().zip(&before.elements) {
                if let Some(e) = s.element_mut(now.id) {
                    e.x += now.x - was.x;
                    e.y += now.y - was.y;
                }
            }
        });
    }

    fn group(self, on: bool) {
        let sel = self.sel.get_untracked();
        self.on_slide(|s| s.group(&sel, on));
    }

    fn locked(self) -> bool {
        let sel = self.sel.get_untracked();
        self.slide_now()
            .is_some_and(|s| s.elements.iter().any(|e| sel.contains(&e.id) && e.locked))
    }

    fn toggle_lock(self) {
        let (sel, on) = (self.sel.get_untracked(), !self.locked());
        self.on_slide(|s| {
            for e in &mut s.elements {
                if sel.contains(&e.id) {
                    e.locked = on;
                }
            }
        });
    }

    fn nudge(self, dx: f32, dy: f32) {
        let sel = self.sel.get_untracked();
        self.on_slide(|s| {
            for e in &mut s.elements {
                if sel.contains(&e.id) && !e.locked {
                    e.set_bounds([e.x + dx, e.y + dy, e.w, e.h]);
                }
            }
        });
    }

    fn undo(self) {
        self.step(self.undo, self.redo);
    }

    fn redo(self) {
        self.step(self.redo, self.undo);
    }

    fn add(self) {
        self.change(|d, at| d.add_slide(at));
    }

    fn duplicate(self) {
        self.change(|d, at| d.duplicate_slide(at));
    }

    fn delete(self) {
        if self
            .deck
            .with_untracked(|d| d.can_delete(self.at.get_untracked()))
        {
            self.change(|d, at| d.delete_slide(at));
        }
    }

    fn in_welcome(self) -> bool {
        self.deck
            .with(|d| d.slides.get(self.at.get()).is_some_and(|s| s.welcome_loop))
    }

    fn toggle_welcome(self) {
        let on = !self.in_welcome();
        self.change(|d, at| d.set_welcome(at, on));
    }
}

/// A row of a menu. Without something to run it is greyed out: it comes in a later stage.
fn row(
    open: RwSignal<Option<&'static str>>,
    words: &'static str,
    run: Option<Callback<()>>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="menuitem"
            disabled=run.is_none()
            on:click=move |_| {
                open.set(None);
                run.into_iter().for_each(|r| r.run(()));
            }
        >
            {words}
        </button>
    }
}

/// A row that does `run` when `can`, and is greyed out otherwise.
fn act(
    open: RwSignal<Option<&'static str>>,
    words: &'static str,
    can: bool,
    run: impl Fn() + Send + Sync + 'static,
) -> impl IntoView {
    row(open, words, can.then(|| Callback::new(move |()| run())))
}

/// "Paste": greyed only while nothing has been copied (checked live, not when the menu was built).
fn paste_row(state: State, open: RwSignal<Option<&'static str>>) -> impl IntoView {
    view! {
        <button
            type="button"
            role="menuitem"
            disabled=move || state.clipboard.with(Vec::is_empty)
            on:click=move |_| {
                open.set(None);
                state.paste();
            }
        >
            "Paste (Ctrl+V)"
        </button>
    }
}

/// What can be done with the selection; the Edit and Arrange menus and right-click share these.
fn clipboard_rows(state: State, open: RwSignal<Option<&'static str>>) -> impl IntoView {
    let has = state.selected();
    let card = state.card.get_untracked().is_some();
    view! {
        {act(open, "Cut (Ctrl+X)", has, move || state.cut())}
        {act(open, "Copy (Ctrl+C)", has, move || state.copy())}
        {paste_row(state, open)}
        {act(open, "Duplicate (Ctrl+D)", has || card, move || state.copy_here())}
        {act(open, "Delete (Del)", has || card, move || state.remove())}
    }
}

/// "Make this a section" (not for a section) or "Ungroup section" (sections only): shared by
/// right-click and the panels.
fn section_rows(state: State, open: RwSignal<Option<&'static str>>, at: [f64; 3]) -> impl IntoView {
    match state.section_name() {
        Some(_) => {
            let items = state.sel.get_untracked();
            act(open, "Ungroup section", true, move || {
                state.ungroup_section(&items)
            })
            .into_any()
        }
        None => act(open, "Make this a section", state.selected(), move || {
            state.ask_section_title(at)
        })
        .into_any(),
    }
}

/// Where a box opened from the right panel goes: beside the panel, near its top.
fn panel_at() -> [f64; 3] {
    let width = leptos::web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|w| w.as_f64())
        .unwrap_or(1200.0);
    [(width - 400.0).max(0.0), 160.0, 160.0]
}

/// The actions for a selection of several items or a section, as in right-click (the link rows
/// are the panel's own Link section): the same rows, in the same order, between the same dividers.
fn selection_actions(state: State, at: [f64; 3]) -> impl IntoView {
    let shut = RwSignal::new(None::<&'static str>);
    view! {
        <div class="sd-actions fx-menu">
            {section_rows(state, shut, at)}
            <div class="fx-menu-sep" role="separator"></div>
            {order_rows(state, shut)}
            <div class="fx-menu-sep" role="separator"></div>
            {clipboard_rows(state, shut)}
        </div>
    }
}

fn order_rows(state: State, open: RwSignal<Option<&'static str>>) -> impl IntoView {
    let has = state.selected();
    let lock = if state.locked() { "Unlock" } else { "Lock" };
    view! {
        {act(open, "Bring to front", has, move || state.arrange(Order::Front))}
        {act(open, "Send to back", has, move || state.arrange(Order::Back))}
        {act(open, lock, has, move || state.toggle_lock())}
    }
}

fn menu_rows(state: State, open: RwSignal<Option<&'static str>>) -> impl IntoView {
    {
        {
            let has = state.selected();
            let several = state.sel.with_untracked(|s| s.len() > 1);
            let aligns = [
                ("Align left", AlignTo::Left),
                ("Align centre", AlignTo::Centre),
                ("Align right", AlignTo::Right),
                ("Align top", AlignTo::Top),
                ("Align middle", AlignTo::Middle),
                ("Align bottom", AlignTo::Bottom),
            ]
            .into_iter()
            .map(|(words, to)| act(open, words, has, move || state.align(to)))
            .collect_view();
            view! {
                {order_rows(state, open)}
                {aligns}
                {act(open, "Group (Ctrl+G)", several, move || state.group(true))}
                {act(open, "Ungroup (Ctrl+Shift+G)", has, move || state.group(false))}
            }
            .into_any()
        }
    }
}

#[component]
fn SlidesEditor(opened: Opened, again: RwSignal<u32>) -> impl IntoView {
    let Opened {
        slug,
        name,
        mut deck,
        kinds,
        meta,
        brand,
    } = opened;
    let original = std::mem::take(&mut deck.original);
    let start = deck.start();
    let state = State {
        deck: RwSignal::new(deck),
        original: StoredValue::new(original),
        at: RwSignal::new(start),
        undo: RwSignal::new(Vec::new()),
        redo: RwSignal::new(Vec::new()),
        failed: RwSignal::new(false),
        slug: StoredValue::new(slug.clone()),
        name: StoredValue::new(name.clone()),
        sel: RwSignal::new(Vec::new()),
        typing: RwSignal::new(None),
        rich: RwSignal::new(None),
        rich_rev: RwSignal::new(0),
        draft: RwSignal::new(String::new()),
        clipboard: RwSignal::new(Vec::new()),
        pasted: RwSignal::new(0),
        picking: RwSignal::new(None),
        linking: RwSignal::new(false),
        context: RwSignal::new(None),
        drag: StoredValue::new(None),
        lasso: RwSignal::new(None),
        lit: RwSignal::new(Vec::new()),
        naming: RwSignal::new(None),
        name_draft: RwSignal::new(String::new()),
        live: RwSignal::new(Vec::new()),
        card: RwSignal::new(None),
        fits: RwSignal::new(Vec::new()),
        cards: RwSignal::new(Vec::new()),
        guides: RwSignal::new((None, None)),
        parts: RwSignal::new(Vec::new()),
        markers: RwSignal::new(Vec::new()),
        part: RwSignal::new(None),
        part_sel: RwSignal::new(None),
        origin: StoredValue::new(None),
        opened: RwSignal::new(None),
        pan: RwSignal::new(0.0),
        track: RwSignal::new((0.0, 0.0, false)),
        grab: StoredValue::new(None),
        moving: RwSignal::new(false),
        onto: RwSignal::new(None),
        ask: RwSignal::new(None),
        item: RwSignal::new(0),
        touch: RwSignal::new(None),
        placing: RwSignal::new(false),
        pics: RwSignal::new(Vec::new()),
        touch_drag: StoredValue::new(None),
        touch_at: RwSignal::new(None),
        sizing: RwSignal::new(None),
        mapping: RwSignal::new(None),
        meta: StoredValue::new(meta),
        brand: RwSignal::new(brand),
        save: RwSignal::new(super::state::Save::Saved),
        error: RwSignal::new(None),
        side: RwSignal::new(None),
        insert: RwSignal::new(None),
        showing: RwSignal::new(None),
        keep_side: StoredValue::new(false),
        held: RwSignal::new(false),
    };
    let frame_url = super::state::doc_url(false, meta.id);
    super::state::follow_name(&frame_url, state.error);
    // A name still waiting to be saved goes when the editor closes.
    on_cleanup(move || super::state::leave_doc(&frame_url));
    // Opening a frame saves nothing.
    state.keep_here();
    super::state::follow(
        &super::state::doc_url(false, meta.id),
        state.save,
        state.error,
    );
    let kinds = RwSignal::new(kinds);
    // Another slide: nothing of it is selected yet.
    let shown = Memo::new(move |_| {
        let at = state.at.get();
        state.deck.with(|d| d.slides.get(at).map(|s| s.id))
    });
    Effect::new(move |_| {
        shown.track();
        state.sel.set(Vec::new());
        state.typing.set(None);
        state.linking.set(false);
        state.card.set(None);
        state.part.set(None);
        state.part_sel.set(None);
        state.rich.set(None);
        state.origin.set_value(None);
        state.opened.set(None);
        state.pan.set(0.0);
        state.ask.set(None);
    });
    Effect::new(move |_| {
        let card = state.card.get();
        if state
            .opened
            .get_untracked()
            .is_some_and(|o| Some(o) != card)
        {
            state.opened.set(None);
        }
    });
    let selection = Memo::new(move |_| state.sel.get());
    Effect::new(move |_| {
        selection.track();
        state.item.set(0);
        state.touch.set(None);
        state.placing.set(false);
        state.picking.set(None);
        let keep = state.keep_side.try_update_value(std::mem::take) == Some(true);
        if !keep {
            state.held.set(false);
            if selection.with_untracked(|s| !s.is_empty()) {
                state.side.set(None);
            }
        }
    });
    // A card and elements are never selected together.
    Effect::new(move |_| {
        if state.sel.with(|s| !s.is_empty()) {
            state.card.set(None);
        }
    });
    // What is drawn can move at any time (a picture that loads, a track), so it is followed.
    if let Ok(timer) = set_interval_with_handle(
        move || measure::take(state),
        std::time::Duration::from_millis(120),
    ) {
        on_cleanup(move || timer.clear());
    }
    let moves = window_event_listener(ev::pointermove, move |e| {
        slider::pointer_moved(state, &e);
        canvas::pointer_moved(state, &e);
        cards::pointer_moved(state, &e);
    });
    let ups = window_event_listener(ev::pointerup, move |e| {
        slider::pointer_up(state, &e);
        canvas::pointer_up(state);
        cards::pointer_up(state);
    });
    on_cleanup(move || {
        moves.remove();
        ups.remove();
    });
    let presses = window_event_listener(ev::pointerdown, move |e| {
        let inside = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|t| {
                t.closest(".sd-place, .sd-add-touch")
                    .ok()
                    .flatten()
                    .is_some()
            });
        if !inside && state.placing.get_untracked() {
            state.placing.set(false);
        }
    });
    on_cleanup(move || presses.remove());
    let menu = RwSignal::new(None::<&'static str>);
    let narrow = RwSignal::new(false);
    let zoom = RwSignal::new(0.0f64);
    let previewing = RwSignal::new(false);
    let dragging = RwSignal::new(None::<usize>);
    let context = RwSignal::new(None::<[f64; 3]>);
    // Right-click on empty slide: where the menu goes, and the point on the slide in percent.
    let blank_menu = RwSignal::new(None::<([f64; 3], (f32, f32))>);
    let close_menu = Callback::new(move |()| menu.set(None));

    let keys = window_event_listener(ev::keydown, move |e| {
        let typing = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            .is_some_and(|el| {
                let tag = el.tag_name();
                // A slider, tick box or button has no words to edit, so Delete still removes.
                let plain = el
                    .dyn_ref::<web_sys::HtmlInputElement>()
                    .is_some_and(|i| matches!(i.type_().as_str(), "range" | "checkbox" | "radio"));
                matches!(tag.as_str(), "INPUT" | "TEXTAREA" | "SELECT") && !plain
            });
        if e.key() == "Escape" && previewing.get_untracked() {
            previewing.set(false);
            return;
        }
        if e.key() == "Escape" && state.picking.get_untracked().is_some() {
            state.picking.set(None);
            return;
        }
        if typing
            || state.mapping.get_untracked().is_some()
            || previewing.get_untracked()
            || menu.get_untracked().is_some()
            || state.picking.get_untracked().is_some()
            || state.linking.get_untracked()
            || state.showing.get_untracked().is_some()
            || state.ask.get_untracked().is_some()
        {
            return;
        }
        let ctrl = e.ctrl_key() || e.meta_key();
        let has = state.selected();
        // With nothing selected on the slide, the keys that remove or copy act on the slide only
        // when the slide list has the focus.
        let on_list = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|t| t.closest(".sd-list").ok().flatten().is_some());
        let step = if e.shift_key() { 2.0 } else { 0.25 };
        let card = state.card.get_untracked().is_some();
        let touch = state.touch.get_untracked().is_some();
        match (ctrl, e.key().to_lowercase().as_str()) {
            (false, "delete" | "backspace") if touch => state.remove_touch(),
            (false, "escape") if state.placing.get_untracked() => state.placing.set(false),
            (false, "escape") if touch => state.touch.set(None),
            (true, "z") if e.shift_key() => state.redo(),
            (true, "z") => state.undo(),
            (true, "y") => state.redo(),
            (true, "c") if has => state.copy(),
            (true, "x") if has => state.cut(),
            (true, "v") => state.paste(),
            (true, "a") => state.select_all(),
            (true, "d") if has || card => state.copy_here(),
            (true, "d") if on_list => state.duplicate(),
            (true, "g") => state.group(!e.shift_key()),
            (true, "k") => state.link_selection(),
            (true, "b") if state.words_selected() => words::toggle_words(state, words::Face::Bold),
            (true, "i") if state.words_selected() => {
                words::toggle_words(state, words::Face::Italic)
            }
            (true, "u") if state.words_selected() => {
                words::toggle_words(state, words::Face::Underline)
            }
            (false, "delete" | "backspace") if has || card => state.remove(),
            (false, "delete") if on_list => state.delete(),
            (false, "escape") if state.card_text().is_some() => state.part_sel.set(None),
            (false, "escape") if has => state.sel.set(Vec::new()),
            (false, "escape") if state.opened.get_untracked().is_some() => state.opened.set(None),
            (false, "escape") => state.card.set(None),
            (false, "arrowleft") if has => state.nudge(-step, 0.0),
            (false, "arrowright") if has => state.nudge(step, 0.0),
            (false, "arrowup") if has => state.nudge(0.0, -step),
            (false, "arrowdown") if has => state.nudge(0.0, step),
            (false, "arrowup") => state.at.update(|a| *a = a.saturating_sub(1)),
            (false, "arrowdown") => {
                let last = state.deck.with_untracked(|d| d.slides.len()) - 1;
                state.at.update(|a| *a = (*a + 1).min(last));
            }
            _ => return,
        }
        e.prevent_default();
    });
    on_cleanup(move || keys.remove());

    let history = move |label: &'static str,
                        icon: &'static str,
                        stack: RwSignal<Vec<(Deck, usize)>>,
                        run: fn(State)| {
        view! {
            <button
                type="button"
                class="fx-icon-btn"
                title=label
                aria-label=label
                disabled=move || stack.with(Vec::is_empty)
                on:click=move |_| run(state)
            >
                <Icon name=icon />
            </button>
        }
    };
    let dropdown = move |id: &'static str, rows: Callback<(), AnyView>| {
        view! {
            {move || {
                (menu.get() == Some(id))
                    .then(|| view! { <ui::Menu on_close=close_menu>{rows.run(())}</ui::Menu> })
            }}
        }
    };
    // A menu opened by moving onto its name stays open when that name is then clicked.
    let by_hover = RwSignal::new(false);
    let hover_menu = move |to: Option<&'static str>| {
        let now = menu.get_untracked();
        if now.is_some() && now != to {
            menu.set(to);
            by_hover.set(to.is_some());
        }
    };
    let click_menu = move |id: &'static str| {
        if by_hover.get_untracked() && menu.get_untracked() == Some(id) {
            by_hover.set(false);
        } else {
            by_hover.set(false);
            menu.update(|m| *m = if *m == Some(id) { None } else { Some(id) });
        }
    };
    let make_menus = |ids: [&'static str; 1]| {
        ids.into_iter()
            .map(|id| {
                let rows = Callback::new(move |()| menu_rows(state, menu).into_any());
                view! {
                    <div class="fx-menu-wrap">
                        <button
                            type="button"
                            class="fx-btn fx-btn-sm sd-menu"
                            aria-haspopup="menu"
                            on:pointerenter=move |_| hover_menu(Some(id))
                            on:click=move |_| click_menu(id)
                        >
                            {id}
                        </button>
                        {dropdown(id, rows)}
                    </div>
                }
            })
            .collect_view()
    };
    // "Insert" has no menu either: it opens its tiles at the side, and closes them again.
    let insert_button = view! {
        <button
            type="button"
            class="fx-btn fx-btn-sm sd-menu"
            on:pointerenter=move |_| hover_menu(None)
            on:click=move |_| {
                menu.set(None);
                state.finish_typing();
                state.picking.set(None);
                state.side.set(None);
                let opening = state.insert.get_untracked().is_none();
                state
                    .insert
                    .update(|v| *v = if v.is_some() { None } else { Some(insert::View::Tiles) });
                // The panel shows over what is selected, so a click on Insert lets go of it.
                if opening {
                    state.sel.set(Vec::new());
                    state.card.set(None);
                    state.touch.set(None);
                }
            }
        >
            "Insert"
        </button>
    };
    // "Frame" has no menu: it opens the frame's panel at the side.
    let frame_button = view! {
        <button
            type="button"
            class="fx-btn fx-btn-sm sd-menu"
            on:pointerenter=move |_| hover_menu(None)
            on:click=move |_| {
                menu.set(None);
                state.finish_typing();
                state.sel.set(Vec::new());
                state.card.set(None);
                state.picking.set(None);
                state.insert.set(None);
                state.side.set(Some(frame::Side::Frame));
            }
        >
            "Frame"
        </button>
    };
    // "Section" has no menu: it opens the slide's sections at the side, and closes them again.
    let section_button = view! {
        <button
            type="button"
            class="fx-btn fx-btn-sm sd-menu"
            on:pointerenter=move |_| hover_menu(None)
            on:click=move |_| {
                menu.set(None);
                state.finish_typing();
                if state.side.get_untracked() == Some(frame::Side::Sections) {
                    state.side.set(None);
                } else {
                    state.sel.set(Vec::new());
                    state.card.set(None);
                    state.picking.set(None);
                    state.insert.set(None);
                    state.side.set(Some(frame::Side::Sections));
                }
            }
        >
            "Section"
        </button>
    };
    // "Slide" has no menu either: it opens the slide's panel at the side.
    let slide_button = view! {
        <button
            type="button"
            class="fx-btn fx-btn-sm sd-menu"
            on:pointerenter=move |_| hover_menu(None)
            on:click=move |_| {
                menu.set(None);
                state.show_slide_panel("");
            }
        >
            "Slide"
        </button>
    };
    let arrange_menu = { make_menus(["Arrange"]) };
    let more_rows = Callback::new(move |()| {
        let reset = Callback::new(move |()| frame::start_again(state, again));
        row(menu, "Start again from the original", Some(reset)).into_any()
    });

    // The slide list, drawn again when the slides change.
    let title = StoredValue::new(name.clone());
    let list = move || {
        let deck = state.deck.get();
        let linked = deck.card_targets();
        let welcomes = deck.start();
        deck.slides
            .iter()
            .enumerate()
            .filter(|(_, s)| frames_core::SHOW_WELCOME_LOOP || !s.welcome_loop)
            .map(|(i, s)| {
                let heading = if !frames_core::SHOW_WELCOME_LOOP {
                    None
                } else if welcomes > 0 && i == 0 {
                    Some("Welcome loop")
                } else if welcomes > 0 && i == welcomes {
                    Some("Slides")
                } else {
                    None
                };
                let inset = linked.contains(&s.id);
                let label = format!("{} · {}", deck.number(i), s.name);
                let picture = (!narrow.get_untracked()).then(|| {
                    view! {
                        <div
                            class="sd-thumb"
                            style=format!("aspect-ratio:{}/{}", deck.width, deck.height)
                        >
                            <SlideStill
                                deck=deck.clone()
                                index=i
                                title=title.get_value()
                                kinds=kinds.get()
                            />
                        </div>
                    }
                });
                view! {
                    {heading.map(|h| view! { <p class="sd-group">{h}</p> })}
                    <button
                        type="button"
                        class="sd-slide"
                        class:on=move || state.at.get() == i
                        class:inset=inset
                        title=label.clone()
                        draggable="true"
                        on:click=move |_| state.at.set(i)
                        on:contextmenu=move |e| {
                            e.prevent_default();
                            state.at.set(i);
                            let (x, y) = (e.client_x().into(), e.client_y().into());
                            context.set(Some([x, y, y]));
                        }
                        on:dragstart=move |e| {
                            dragging.set(Some(i));
                            // Firefox starts a drag only with something in it.
                            if let Some(data) = e.data_transfer() {
                                let _ = data.set_data("text/plain", &i.to_string());
                            }
                        }
                        on:dragover=move |e| {
                            if dragging.get_untracked().is_some() {
                                e.prevent_default();
                            }
                        }
                        on:drop=move |e| {
                            e.prevent_default();
                            if let Some(from) = dragging.get_untracked().filter(|f| *f != i) {
                                state.change(|d, _| d.move_slide(from, i));
                            }
                            dragging.set(None);
                        }
                    >
                        {picture}
                        <span>{label.clone()}</span>
                    </button>
                }
            })
            .collect_view()
    };
    // Where the open card and a carousel's selected card are in the block.
    let place = move |id: Option<Uuid>| {
        let at = state.at.get();
        state.deck.with(|d| {
            let block = d.slides.get(at)?.block()?;
            block.cards.iter().position(|c| Some(c.id) == id)
        })
    };
    let open_at = Memo::new(move |_| place(state.opened.get()));
    let middle_at = Memo::new(move |last: Option<&Option<usize>>| {
        let at = state.at.get();
        // Styles that show one card at a time bring the selected one up.
        let one = state.deck.with(|d| {
            d.slides.get(at).and_then(Slide::block).is_some_and(|b| {
                matches!(b.kind, ShowKind::CaseStudies | ShowKind::Welcome)
                    || matches!(
                        b.view,
                        BlockView::Showcase {
                            style: ShowcaseStyle::Carousel
                        }
                    )
            })
        });
        let selected = place(state.card.get());
        one.then(|| selected.or_else(|| last.copied().flatten()))
            .flatten()
    });
    let shown_item = Memo::new(move |_| {
        let sel = state.sel.get();
        let [id] = sel.as_slice() else { return None };
        Some((*id, state.item.get()))
    });
    let canvas = move || {
        let deck = state.deck.get();
        view! {
            <SlideStill
                deck
                index=state.at.get()
                title=title.get_value()
                kinds=kinds.get()
                zoom=zoom.get()
                over=move || canvas::handles(state)
                open=open_at.get()
                middle=middle_at.get()
                pan=state.pan
                track=state.track
                shown=shown_item.get()
            />
        }
    };
    let selection_menu = move || {
        state.context.get().map(|at| {
            let close = Callback::new(move |()| state.context.set(None));
            // A chosen row clears this, which closes the menu.
            let shut = RwSignal::new(Some("selection"));
            Effect::new(move |_| {
                if shut.get().is_none() {
                    state.context.set(None);
                }
            });
            view! {
                <ui::Menu on_close=close at>
                    {move || {
                        let card = state.card.get_untracked();
                        let link = state.selection_link();
                        let linkable = state.link_target().is_some();
                        let first = if card.is_some() {
                            view! {
                                {act(shut, "Link (Ctrl+K)", linkable, move || state.open_links())}
                            }
                                .into_any()
                        } else {
                            link.map(|link| {
                                view! {
                                    {act(shut, "Link… (Ctrl+K)", true, move || state.link_selection())}
                                    {section_rows(state, shut, at)}
                                    {matches!(link, Some(Link::Slide(_)))
                                        .then(|| {
                                            act(shut, "Open linked slide", true, move || state.open_linked())
                                        })}
                                    {link
                                        .is_some()
                                        .then(|| act(shut, "Remove link", true, move || state.set_link(None)))}
                                }
                                    .into_any()
                            })
                                .unwrap_or_else(|| ().into_any())
                        };
                        let middle = match card {
                            None => view! { {order_rows(state, shut)} }.into_any(),
                            Some(id) => {
                                let opens = state.block_now().is_some_and(|b| b.can_open());
                                view! {
                                    {opens
                                        .then(|| {
                                            act(shut, "Open or close", true, move || state.toggle_open(id))
                                        })}
                                    {act(shut, "Add card after", true, move || state.add_card_after())}
                                }
                                    .into_any()
                            }
                        };
                        let last = match card {
                            None => view! { {clipboard_rows(state, shut)} }.into_any(),
                            Some(_) => {
                                view! {
                                    {act(shut, "Duplicate (Ctrl+D)", true, move || state.duplicate_card())}
                                    {act(shut, "Delete (Del)", true, move || state.remove_card())}
                                }
                                    .into_any()
                            }
                        };
                        view! {
                            {first}
                            <div class="fx-menu-sep" role="separator"></div>
                            {middle}
                            <div class="fx-menu-sep" role="separator"></div>
                            {last}
                        }
                    }}
                </ui::Menu>
            }
        })
    };
    let context_menu = move || {
        context.get().map(|at| {
            let close = Callback::new(move |()| context.set(None));
            let shut = RwSignal::new(None::<&'static str>);
            let run = move |f: fn(State)| {
                Some(Callback::new(move |()| {
                    context.set(None);
                    f(state);
                }))
            };
            view! {
                <ui::Menu on_close=close at>
                    {row(shut, "New slide", run(State::add))}
                    {row(shut, "Duplicate", run(State::duplicate))}
                    {row(shut, "Delete", run(State::delete))}
                </ui::Menu>
            }
        })
    };
    let empty_menu = move || {
        blank_menu.get().map(|(at, (x, y))| {
            let close = Callback::new(move |()| blank_menu.set(None));
            view! {
                <ui::Menu on_close=close at>
                    <button
                        type="button"
                        role="menuitem"
                        disabled=move || state.clipboard.with(Vec::is_empty)
                        on:click=move |_| {
                            blank_menu.set(None);
                            state.paste_at(x, y);
                        }
                    >
                        "Paste (Ctrl+V)"
                    </button>
                </ui::Menu>
            }
        })
    };
    let naming_box = move || {
        state.naming.get().map(|(at, _)| {
            let close = Callback::new(move |()| state.naming.set(None));
            view! {
                <ui::Menu on_close=close at>
                    <div class="sd-name-box">
                        <label class="sd-tool">
                            "Section title"
                            <input
                                class="fx-input"
                                maxlength="60"
                                prop:value=state.name_draft.get_untracked()
                                on:input=move |e| state.name_draft.set(event_target_value(&e))
                                on:keydown=move |e| {
                                    if e.key() == "Enter" {
                                        e.prevent_default();
                                        state.make_section_named(&state.name_draft.get_untracked());
                                    }
                                }
                            />
                        </label>
                        <div class="fx-button-row">
                            <button
                                type="button"
                                class="fx-btn fx-btn-sm"
                                disabled=move || state.name_draft.with(|d| d.trim().is_empty())
                                on:click=move |_| state.make_section_named(&state.name_draft.get_untracked())
                            >
                                "Create"
                            </button>
                            <button type="button" class="fx-btn fx-btn-sm" on:click=move |_| state.naming.set(None)>
                                "Cancel"
                            </button>
                        </div>
                    </div>
                </ui::Menu>
            }
        })
    };
    let zooms = [("Fit", 0.0), ("50%", 0.5), ("100%", 1.0)]
        .into_iter()
        .map(|(words, to)| {
            view! {
                <button type="button" class="fx-btn fx-btn-sm" class:on=move || zoom.get() == to on:click=move |_| zoom.set(to)>
                    {words}
                </button>
            }
        })
        .collect_view();
    let preview = StoredValue::new(format!("slides/trial/{slug}"));

    view! {
        <div class="sd">
            <header class="sd-header">
                <div>
                    <a class="fx-icon-btn" href="/frames#fx-home-frames" title="Back to your frames" aria-label="Back to your frames">
                        <Icon name="back" />
                    </a>
                    {frame::name_box(state)}
                    {history("Undo (Ctrl+Z)", "undo", state.undo, State::undo)}
                    {history("Redo (Ctrl+Y)", "redo", state.redo, State::redo)}
                </div>
                {frame::status(state)}
                <div class="sd-end">
                    <div class="fx-menu-wrap">
                        <button
                            type="button"
                            class="fx-icon-btn"
                            aria-label="More actions"
                            aria-haspopup="menu"
                            on:click=move |_| {
                                menu.update(|m| *m = if *m == Some("more") { None } else { Some("more") })
                            }
                        >
                            <Icon name="more" />
                        </button>
                        {dropdown("more", more_rows)}
                    </div>
                    <ui::Button on:click=move |_| previewing.set(true)>"Preview"</ui::Button>
                    {frame::open_button(state)}
                </div>
            </header>
            <nav class="sd-menubar" aria-label="Menus">
                {frame_button}{slide_button}{section_button}{insert_button}{arrange_menu}
            </nav>
            <div class="sd-body">
                <aside class="sd-list" class:narrow=move || narrow.get() aria-label="Slides">
                    <button
                        type="button"
                        class="fx-btn fx-btn-sm sd-fold"
                        title=move || if narrow.get() { "Show slides" } else { "Hide slides" }
                        on:click=move |_| {
                            narrow.update(|n| *n = !*n);
                            // Redraws the list with or without its pictures.
                            state.deck.update(|_| {});
                        }
                    >
                        {move || if narrow.get() { "»" } else { "«" }}
                    </button>
                    <div class="sd-slides">{list}</div>
                    <button type="button" class="fx-btn fx-btn-sm sd-add" title="New slide" on:click=move |_| state.add()>
                        "+"
                    </button>
                </aside>
                <main class="sd-canvas">
                    <div
                        class="sd-stage"
                        on:dragover=move |e| e.prevent_default()
                        on:drop=move |e| state.drop_logo(&e)
                        on:pointerdown=move |e| {
                            state.finish_typing();
                            if !e.shift_key() {
                                state.sel.set(Vec::new());
                            }
                            canvas::lasso_start(state, &e);
                            state.card.set(None);
                            state.picking.set(None);
                            state.side.set(None);
                        }
                        on:contextmenu=move |e| {
                            // Elements and cards have their own menu; this is the empty slide.
                            e.prevent_default();
                            state.finish_typing();
                            state.sel.set(Vec::new());
                            state.card.set(None);
                            let (cx, cy): (f64, f64) = (e.client_x().into(), e.client_y().into());
                            let over = document().query_selector(".sd-over").ok().flatten();
                            let point = over.map_or((0.0, 0.0), |o| {
                                let r = o.get_bounding_client_rect();
                                (
                                    (((cx - r.left()) / r.width().max(1.0)) * 100.0).clamp(0.0, 100.0) as f32,
                                    (((cy - r.top()) / r.height().max(1.0)) * 100.0).clamp(0.0, 100.0) as f32,
                                )
                            });
                            blank_menu.set(Some(([cx, cy, cy], point)));
                        }
                        on:wheel=move |e| {
                            let (x, y) = (e.delta_x(), e.delta_y());
                            state.pan_by(if x.abs() > y.abs() { x } else { y });
                        }
                    >
                        {canvas}
                        {move || {
                            state
                                .lasso
                                .get()
                                .filter(canvas::Lasso::moved)
                                .map(|l| view! { <div class="sd-lasso" style=l.style()></div> })
                        }}
                    </div>
                    <div class="sd-trackbar">{move || cards::scroll_bar(state)}</div>
                    <div class="sd-zoom" role="group" aria-label="Zoom">{zooms}</div>
                </main>
                {slider::panel(state, kinds)}
            </div>
            {context_menu}
            {selection_menu}
            {empty_menu}
            {naming_box}
            {slider::map_dialog(state, kinds)}
            {cards::question(state)}
            {frame::dialogs(state)}
            {move || {
                previewing
                    .get()
                    .then(|| {
                        view! {
                            <div class="fx-preview-over sd-preview">
                                <div class="fx-preview-top fx-preview-close">
                                    <button
                                        type="button"
                                        class="fx-icon-btn"
                                        title="Close preview (Esc)"
                                        aria-label="Close preview"
                                        on:click=move |_| previewing.set(false)
                                    >
                                        "×"
                                    </button>
                                </div>
                                <PreviewFrame
                                    slug=preview.get_value()
                                    on_close=Callback::new(move |()| previewing.set(false))
                                />
                            </div>
                        }
                    })
            }}
        </div>
    }
}
