//! Plays a deck of slides: links, "Back", the welcome loop, and a return to the start after a quiet
//! while. Touch and remote work together; there is no auto-play here yet. Smart blocks and media
//! sliders are drawn by the same views as the old player. Nothing in it edits or saves.

use crate::{
    items::Item,
    layer::{FrameLook, Layer},
    media::{media_url, MediaKinds, MediaView, Turned},
    pan::Playing,
    remote::{close_full_screen, focus_first, is_back, map_is_open, move_focus, Dir},
    showcase::ShowState,
    stage::{theme_vars, Stage},
    still::measured_area,
    views::{Browse, ItemDetail},
};
use frames_core::{
    Align, BlockView, Card, Deck, Detail, FeedbackWall, FilterId, FontRole, ItemColors, LayerItem,
    LayerKind, Link, MediaRef, ShowKind, ShowcaseLook, Slide, SlideElement, SlideKind, SliderItem,
    SmartBlock, TextRole, TextStyle, Theme, TimelineLayout, Welcome,
};
use leptos::prelude::*;
use std::{collections::BTreeMap, sync::Arc, time::Duration};

#[derive(Clone, Copy)]
struct Nav {
    deck: StoredValue<Deck>,
    at: RwSignal<usize>,
    came: RwSignal<Vec<usize>>,
    /// The welcome loop is showing.
    resting: RwSignal<bool>,
}

impl Nav {
    fn go(self, to: usize) {
        let from = self.at.get_untracked();
        let welcome = self
            .deck
            .with_value(|d| d.slides.get(to).is_some_and(|s| s.welcome_loop));
        if welcome {
            self.rest();
        } else {
            self.resting.set(false);
            if to != from {
                self.came.update(|c| c.push(from));
                self.at.set(to);
            }
        }
    }

    /// The welcome loop where there is one, else the first slide.
    fn rest(self) {
        let (start, loops) = self
            .deck
            .with_value(|d| (d.start(), !d.welcome_off && d.start() > 0));
        self.came.set(Vec::new());
        self.at.set(start);
        self.resting.set(loops);
    }

    fn back(self) {
        let to = self.came.try_update(Vec::pop).flatten();
        match to {
            Some(to) => self.at.set(to),
            None => {
                if self.at.get_untracked() == self.deck.with_value(Deck::start) {
                    self.rest();
                } else {
                    self.go(self.deck.with_value(Deck::start));
                }
            }
        }
    }

    fn follow(self, link: Link) {
        if link == Link::Back {
            return self.back();
        }
        let from = self.at.get_untracked();
        if let Some(to) = self.deck.with_value(|d| d.follow(link, from, None)) {
            self.go(to);
        }
    }
}

/// Typed text styles under the names the shared views look them up by.
fn styles_of(deck: &Deck) -> BTreeMap<String, TextStyle> {
    let mut styles = BTreeMap::new();
    for e in deck.slides.iter().flat_map(|s| &s.elements) {
        match &e.kind {
            SlideKind::Text { style, role, .. } => {
                let key = match role {
                    TextRole::Heading => "heading",
                    TextRole::Subtitle => "subtitle",
                    _ => continue,
                };
                styles.entry(key.to_string()).or_insert(*style);
            }
            SlideKind::Block(block) => {
                for card in &block.cards {
                    for (field, style) in &card.styles {
                        styles.insert(format!("{}.{field}", card.id), *style);
                    }
                }
            }
            _ => {}
        }
    }
    styles
}

fn item_of(card: &Card, ix: usize) -> Item {
    let detail = card.open.as_deref().cloned().unwrap_or_else(|| Detail {
        title: card.title.clone(),
        ..Detail::default()
    });
    Item {
        id: card.id,
        tag: card.label.clone(),
        cover: card.cover,
        filter: card.filters.first().copied(),
        more_filters: card.filters.iter().skip(1).copied().collect(),
        focus: card.focus,
        turn: card.rotate,
        detail,
        marker: card.marker.clone(),
        text: card.text.clone(),
        colour: card.colour.unwrap_or(ix as u32),
    }
}

#[derive(Clone)]
struct Look {
    theme: Theme,
    item_theme: Theme,
    name: String,
    width: u32,
    height: u32,
    /// Entrance animations (the player only).
    animate: bool,
}

fn smart_block(
    block: SmartBlock,
    slide: &Slide,
    look: &Look,
    filter: RwSignal<Option<FilterId>>,
    nav: Nav,
) -> impl IntoView {
    let words = |wanted: TextRole| {
        slide.elements.iter().find_map(|e| match &e.kind {
            SlideKind::Text { text, role, .. } if *role == wanted => Some(text.clone()),
            _ => None,
        })
    };
    let title = words(TextRole::Heading)
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| look.name.clone());
    let subtitle = words(TextRole::Subtitle).unwrap_or_default();
    let (is_timeline, style, show) = match block.view {
        BlockView::Timeline { layout } => (true, layout, ShowcaseLook::default()),
        BlockView::Showcase { style } => (
            false,
            TimelineLayout::default(),
            ShowcaseLook {
                style,
                ..ShowcaseLook::default()
            },
        ),
    };
    let links: Vec<Option<Link>> = block.cards.iter().map(|c| c.link).collect();
    let items: Vec<Item> = block
        .cards
        .iter()
        .enumerate()
        .map(|(ix, c)| item_of(c, ix))
        .collect();
    let on_open = Callback::new(move |ix: usize| {
        if let Some(Some(link)) = links.get(ix) {
            nav.follow(*link);
        }
    });
    let theme = look.item_theme.clone();
    // The block's own heading and logo only hold their room: the slide's elements show them.
    view! {
        <div class="dk-block">
        <Browse
            is_timeline
            title
            subtitle
            filters=Arc::new(block.filters)
            items=Arc::new(items)
            filter
            on_open
            width=look.width
            height=look.height
            style
            theme
            look=show
            animate=look.animate
        />
        </div>
    }
}

fn words_style(theme: &Theme, style: TextStyle, role: TextRole, behind: &str) -> String {
    let big = matches!(role, TextRole::Heading | TextRole::Title);
    let size = match role {
        TextRole::Heading | TextRole::Title => "var(--fs-heading)",
        TextRole::Body => "calc(var(--fs-sub) * 1.15)",
        _ => "var(--fs-sub)",
    };
    let heading = match style.font {
        FontRole::Heading => true,
        FontRole::Body => false,
        FontRole::Auto => big,
    };
    let colour = match (theme.ink(style.ink), role) {
        (None, TextRole::Label) if behind == theme.background => "var(--label)".to_string(),
        _ => theme.text_ink(style.ink, behind),
    };
    let align = match style.align {
        Some(Align::Center) => "center",
        Some(Align::Right) => "right",
        _ => "left",
    };
    let bold = style.bold.unwrap_or(big || role == TextRole::Label);
    let mut css = format!(
        "font-size:calc({size} * {});color:{colour};text-align:{align};font-weight:{};font-family:var(--font-{});",
        style.size.factor(),
        if bold { 700 } else { 400 },
        if heading { "heading" } else { "body" },
    );
    if style.italic {
        css.push_str("font-style:italic;");
    }
    if let Some(em) = style.spacing.em() {
        css.push_str(&format!("letter-spacing:{em}em;"));
    }
    css
}

/// The pictures, videos and maps, with their touchpoints.
fn slider(id: uuid::Uuid, media: Vec<SliderItem>, look: &Look) -> impl IntoView {
    let touches: Vec<LayerItem> = media.iter().flat_map(|m| m.touches.clone()).collect();
    let pictures: Vec<MediaRef> = media.into_iter().map(|m| m.media).collect();
    let item = Item {
        id,
        tag: String::new(),
        cover: None,
        filter: None,
        more_filters: Vec::new(),
        focus: Default::default(),
        turn: 0,
        detail: Detail {
            media: pictures,
            ..Detail::default()
        },
        marker: Default::default(),
        text: String::new(),
        colour: 0,
    };
    let screen = look.theme.background.clone();
    let (width, height) = (look.width, look.height);
    view! {
        <div class="dk-media">
            <ItemDetail item attach=RwSignal::new(None) on_close=Callback::new(|()| {}) />
        </div>
        {(!touches.is_empty())
            .then(|| view! { <div class="dk-over"><Layer items=touches screen width height /></div> })}
    }
}

/// `behind` is the colour its words are over.
fn element(e: SlideElement, look: &Look, nav: Nav, behind: &str) -> AnyView {
    let place = format!(
        "left:{}%;top:{}%;width:{}%;height:{}%;opacity:{};",
        e.x,
        e.y,
        e.w,
        e.h,
        1.0 - f64::from(e.transparency) / 100.0
    );
    let theme = &look.theme;
    let link = e.link;
    // A slider's touchpoints are placed against the whole screen, so it has no box of its own.
    if let SlideKind::Slider { media } = e.kind {
        let at = format!("--x:{}%;--y:{}%;--w:{}%;--h:{}%", e.x, e.y, e.w, e.h);
        return view! { <div style=at>{slider(e.id, media, look)}</div> }.into_any();
    }
    let inside = match e.kind {
        SlideKind::Text { text, style, role } => {
            let shown = if text.is_empty() && role == TextRole::Heading {
                look.name.clone()
            } else {
                text
            };
            let css = words_style(theme, style, role, behind);
            view! { <div class="dk-words" style=css>{shown}</div> }.into_any()
        }
        SlideKind::Image { media } => media
            .map(|id| view! { <Turned id rotate=e.rotate class="dk-fit" /> })
            .into_any(),
        SlideKind::Logo => theme
            .logo
            .map(|id| view! { <Turned id rotate=e.rotate class="dk-fit" /> })
            .into_any(),
        // Drawn as the old free-hand shapes are, filling the element's box.
        SlideKind::Shape { shape, ink } => {
            let mut item = LayerItem::new(LayerKind::Shape { shape, ink });
            (item.x, item.y, item.w, item.h) = (0.0, 0.0, 100.0, 100.0);
            item.border = e.border;
            item.border_ink = e.border_ink;
            item.radius = e.radius;
            item.weight = e.weight;
            item.dashed = e.dashed;
            item.arrows = e.arrows;
            let screen = theme.background.clone();
            view! { <Layer items=vec![item] screen width=look.width height=look.height /> }
                .into_any()
        }
        SlideKind::Button { label } => view! { <span class="back">{label}</span> }.into_any(),
        SlideKind::Qr { address, caption } => view! {
            <div class="dk-qr">
                {crate::cases::qr_code(&address, f64::from(look.width.min(look.height)) * 0.12)}
                <span>{caption}</span>
            </div>
        }
        .into_any(),
        SlideKind::Block(_) | SlideKind::Slider { .. } => ().into_any(),
    };
    match link {
        Some(link) => view! {
            <button type="button" class="dk-element dk-link" style=place on:click=move |_| nav.follow(link)>
                {inside}
            </button>
        }
        .into_any(),
        None => view! { <div class="dk-element" style=place>{inside}</div> }.into_any(),
    }
}

fn slide_view(
    slide: Slide,
    look: &Look,
    filter: RwSignal<Option<FilterId>>,
    nav: Nav,
) -> impl IntoView {
    // The whole picture, over a blurred copy so there are no bars.
    let behind = slide.background.map(|id| {
        let blur = format!("background-image:url({})", media_url(id));
        view! {
            <div class="dk-blur" style=blur></div>
            <MediaView id class="dk-back" />
        }
    });
    let elements = slide
        .elements
        .iter()
        .map(|e| match &e.kind {
            SlideKind::Block(block) => {
                smart_block(block.as_ref().clone(), &slide, look, filter, nav).into_any()
            }
            _ => element(e.clone(), look, nav, &slide.behind(e.id, &look.theme)),
        })
        .collect_view();
    view! { {behind} {elements} }
}

/// What the shared views look for.
fn provide_views(deck: &Deck, kinds: MediaKinds) {
    provide_context(kinds);
    provide_context(FrameLook::new(
        &deck.theme,
        deck.width,
        deck.height,
        styles_of(deck),
    ));
    provide_context(ShowKind::Products);
    provide_context(FeedbackWall::default());
    provide_context(Welcome::default());
}

fn look_of(deck: &Deck, name: String, animate: bool) -> Look {
    let theme = deck.theme.clone();
    // The old player's own rule for item colours.
    let mut item_theme = theme.clone();
    match deck.item_colors {
        ItemColors::Palette => {}
        ItemColors::Accent => item_theme.sequence = vec![theme.accent.clone()],
        ItemColors::Tints => item_theme.sequence = theme.accent_tints(),
        ItemColors::Single => {
            item_theme.sequence = vec![theme.accent.clone()];
            item_theme.plain_items = true;
        }
    }
    Look {
        theme,
        item_theme,
        name,
        width: deck.width,
        height: deck.height,
        animate,
    }
}

/// One slide as a picture, for the editor's canvas and slide list: nothing in it can be pressed.
#[component]
pub fn SlideStill(
    deck: Deck,
    index: usize,
    #[prop(into)] title: String,
    #[prop(optional)] kinds: MediaKinds,
    /// A fixed zoom (1.0 = actual size); 0 fits the slide inside its box.
    #[prop(optional)]
    zoom: f64,
    /// Drawn exactly over the slide, at its size on the page: the editor's handles.
    #[prop(optional, into)]
    over: Option<ViewFn>,
) -> impl IntoView {
    provide_views(&deck, kinds);
    provide_context(ShowState::new());
    let look = look_of(&deck, title, false);
    let (width, height) = (deck.width, deck.height);
    let slide = deck.slides.get(index).cloned();
    let vars = format!(
        "{}{}",
        theme_vars(&deck.theme),
        frames_core::ContentScale::of(width, height).css()
    );
    let nav = Nav {
        deck: StoredValue::new(deck),
        at: RwSignal::new(index),
        came: RwSignal::new(Vec::new()),
        resting: RwSignal::new(false),
    };
    let body = slide.map(|slide| slide_view(slide, &look, RwSignal::new(None), nav));

    let (area, size) = measured_area();
    let layout = move || {
        let (box_w, box_h) = size.get();
        if box_w <= 0.0 || box_h <= 0.0 {
            return "visibility:hidden".to_string();
        }
        let (scale, left, top) = if zoom > 0.0 {
            (zoom, 0.0, 0.0)
        } else {
            let scale = (box_w / f64::from(width)).min(box_h / f64::from(height));
            (
                scale,
                (box_w - f64::from(width) * scale) / 2.0,
                (box_h - f64::from(height) * scale) / 2.0,
            )
        };
        format!(
            "width:{width}px;height:{height}px;left:{left}px;top:{top}px;transform:scale({scale});{vars}"
        )
    };
    let frame = move || {
        let (box_w, box_h) = size.get();
        let (scale, left, top) = if zoom > 0.0 {
            (zoom, 0.0, 0.0)
        } else {
            let scale = (box_w / f64::from(width)).min(box_h / f64::from(height));
            (
                scale,
                (box_w - f64::from(width) * scale) / 2.0,
                (box_h - f64::from(height) * scale) / 2.0,
            )
        };
        format!(
            "left:{left}px;top:{top}px;width:{}px;height:{}px",
            f64::from(width) * scale,
            f64::from(height) * scale
        )
    };
    let scrolls = (zoom > 0.0).then_some("overflow:auto");
    let sizer = (zoom > 0.0).then(|| {
        format!(
            "position:relative;width:{}px;height:{}px",
            f64::from(width) * zoom,
            f64::from(height) * zoom
        )
    });
    view! {
        <div class="still-area" node_ref=area style=scrolls>
            <div style=sizer>
                <div class="stage still" style=layout inert="" aria-hidden="true">
                    {body}
                </div>
                {over
                    .map(|over| {
                        view! { <div class="dk-handles" style=frame>{over.run()}</div> }
                    })}
            </div>
        </div>
    }
}

#[component]
pub fn DeckPlayer(
    deck: Deck,
    /// What the conversion left out or moved.
    notes: Vec<String>,
    #[prop(into)] title: String,
    #[prop(optional)] kinds: MediaKinds,
) -> impl IntoView {
    provide_views(&deck, kinds);
    let (width, height) = (deck.width, deck.height);
    let shows = ShowState::new();
    provide_context(shows);
    let pos = RwSignal::new(0.0f64);
    let dragged = RwSignal::new(false);
    provide_context(Playing {
        pos,
        dragged,
        auto: Signal::derive(|| false),
        remote: true,
        target: Signal::derive(|| None),
        done: Callback::new(|()| {}),
    });

    let theme = deck.theme.clone();
    let look = look_of(&deck, title, true);
    let timeout = deck.idle_secs.max(5);
    // The welcome slides come first.
    let welcomes = deck.start();
    let names: Vec<(String, bool)> = deck
        .slides
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let inset = !s.welcome_loop && i > deck.start();
            (format!("{} · {}", i + 1, s.name), inset)
        })
        .collect();

    let nav = Nav {
        deck: StoredValue::new(deck),
        at: RwSignal::new(0),
        came: RwSignal::new(Vec::new()),
        resting: RwSignal::new(false),
    };
    nav.rest();
    let filter = RwSignal::new(None::<FilterId>);
    let tick = RwSignal::new(0u64);
    let quiet = RwSignal::new(0u32);
    let listed = RwSignal::new(false);

    set_interval(
        move || {
            tick.update(|t| *t += 1);
            if nav.resting.get_untracked() {
                return;
            }
            quiet.update(|q| *q += 1);
            if quiet.get_untracked() >= timeout {
                quiet.set(0);
                filter.set(None);
                shows.open.set(None);
                shows.attach.set(None);
                shows.at.set(0.0);
                pos.set(0.0);
                dragged.set(false);
                nav.rest();
            }
        },
        Duration::from_secs(1),
    );

    window_event_listener(leptos::ev::keydown, move |e| {
        quiet.set(0);
        if crate::remote::popup_key(&e) {
            e.prevent_default();
            return;
        }
        // "L" shows the slide list, for checking a conversion.
        if e.key().eq_ignore_ascii_case("l") {
            listed.update(|l| *l = !*l);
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
        } else if is_back(&e) {
            e.prevent_default();
            if close_full_screen() || map_is_open() {
                return;
            }
            if shows.attach.get_untracked().is_some() {
                shows.attach.set(None);
            } else if shows.open.get_untracked().is_some() {
                shows.open.set(None);
            } else if !nav.resting.get_untracked() {
                nav.back();
            }
        }
    });
    Effect::new(move |_| {
        nav.at.track();
        nav.resting.track();
        shows.open.track();
        set_timeout(focus_first, Duration::from_millis(60));
    });

    // Which welcome slide the loop is on.
    let turn =
        Memo::new(move |_| (tick.get() / crate::views::SLIDE_SECS) as usize % welcomes.max(1));
    let body = move || {
        let resting = nav.resting.get();
        let at = if resting { turn.get() } else { nav.at.get() };
        let slide = nav.deck.with_value(|d| d.slides.get(at).cloned())?;
        let start = resting.then(|| {
            view! {
                <button
                    type="button"
                    class="dk-start"
                    aria-label="Start"
                    on:click=move |_| nav.resting.set(false)
                ></button>
            }
        });
        Some(view! {
            {slide_view(slide, &look, filter, nav)}
            {start}
        })
    };

    let list = move || {
        listed.get().then(|| {
            let rows = names
                .iter()
                .enumerate()
                .map(|(i, (name, inset))| {
                    view! {
                        <button
                            type="button"
                            data-nostop=""
                            class:on=move || nav.at.get() == i
                            class:inset=*inset
                            on:click=move |_| nav.go(i)
                        >
                            {name.clone()}
                        </button>
                    }
                })
                .collect_view();
            let notes = notes
                .iter()
                .map(|n| view! { <li>{n.clone()}</li> })
                .collect_view();
            view! { <nav class="dk-list">{rows}<p>"Left out or moved:"</p><ul>{notes}</ul></nav> }
        })
    };

    view! {
        <style>{CSS}</style>
        <Stage width height theme>
            <div
                class="player"
                on:pointerdown=move |_| quiet.set(0)
                on:pointermove=move |_| quiet.set(0)
                on:wheel=move |_| quiet.set(0)
            >
                {body}
            </div>
        </Stage>
        {list}
    }
}

pub(crate) const CSS: &str = r#"
.dk-element{position:absolute;min-width:0;min-height:0}
.dk-block .head-words,.dk-block .frame-logo{visibility:hidden}
.dk-handles{position:absolute}
.dk-blur{position:absolute;inset:-60px;background-size:cover;background-position:center;filter:blur(40px) brightness(.6)}
.dk-start{position:absolute;inset:0;width:100%;height:100%;background:none;border:0;cursor:pointer;z-index:20}
button.dk-link{background:none;border:0;padding:0;color:inherit;text-align:left;cursor:pointer;display:block}
.dk-link .back{display:inline-block;margin:0}
.dk-words{white-space:pre-wrap;overflow:hidden;line-height:1.35;height:100%}
.dk-fit{width:100%;height:100%;object-fit:contain;display:block}
.dk-back{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.dk-qr{display:flex;align-items:center;gap:24px;font-size:var(--fs-sub);height:100%}
.dk-media{position:absolute;left:var(--x);top:var(--y);width:var(--w);height:var(--h)}
.dk-media:has(.map-full){left:0;top:0;width:100%;height:100%;z-index:30}
.dk-media .detail{position:static;display:flex;flex-direction:column;padding:0;height:100%}
.dk-media .detail-head,.dk-media .detail-text{display:none}
.dk-media .detail-media{flex:1;height:100%}
.dk-over{position:absolute;inset:0;pointer-events:none}
.dk-over button,.dk-over .tp-veil{pointer-events:auto}
.dk-list{position:fixed;left:0;top:0;bottom:0;width:240px;overflow-y:auto;z-index:50;background:#111;color:#eee;
  padding:8px;display:flex;flex-direction:column;gap:4px;font:14px system-ui,sans-serif}
.dk-list button{text-align:left;padding:8px;border:1px solid #666;border-radius:6px;background:#222;color:#eee;cursor:pointer}
.dk-list button.on{border-color:#c6f432}
.dk-list .inset{margin-left:16px}
.dk-list ul{margin:0;padding-left:18px}
"#;
