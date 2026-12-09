//! Plays a deck of slides: links, "Back", the welcome loop, and a return to the start after a quiet
//! while. Touch and remote work together; there is no auto-play here yet. Smart blocks and media
//! sliders are drawn by the same views as the old player. Nothing in it edits or saves.

use crate::{
    items::Item,
    layer::{FrameLook, Layer},
    mapview::{MapPicture, MapTurned},
    media::{media_url, MediaKinds, MediaView, Turned},
    pan::{Playing, TrackReach},
    remote::{close_full_screen, focus_first, is_back, map_is_open, move_focus, Dir},
    showcase::ShowState,
    stage::{theme_vars, Stage},
    still::measured_area,
    views::{Browse, ItemDetail, ShownPicture},
};
use frames_core::{
    Align, BlockView, ButtonLook, ButtonShape, Card, Deck, Detail, FeedbackWall, FilterId,
    FontRole, ItemColors, LayerItem, LayerKind, LayerShape, Link, MediaRef, ShowKind, ShowcaseLook,
    Slide, SlideElement, SlideKind, SliderItem, SmartBlock, TextRole, TextStyle, Theme,
    TimelineLayout, Transition, Welcome,
};
use leptos::{context::Provider, prelude::*};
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
                    // A kind of text styled for the whole block, then what this card has itself.
                    for (field, style) in &block.role_styles {
                        styles.insert(format!("{}.{field}", card.id), *style);
                    }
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

/// The words cards have styled inside, under the names the shared views look them up by.
fn runs_of(deck: &Deck) -> BTreeMap<String, Vec<frames_core::Paragraph>> {
    let mut runs = BTreeMap::new();
    for card in deck
        .slides
        .iter()
        .flat_map(|s| &s.elements)
        .filter_map(|e| match &e.kind {
            SlideKind::Block(block) => Some(block),
            _ => None,
        })
        .flat_map(|b| &b.cards)
    {
        for (field, paras) in &card.runs {
            runs.insert(format!("{}.{field}", card.id), paras.clone());
        }
    }
    runs
}

fn item_of(card: &Card, ix: usize) -> Item {
    let detail = card.open.as_deref().cloned().unwrap_or_else(|| Detail {
        title: card.title.clone(),
        // One timeline style shows this on its cards.
        subtitle: card.text.clone(),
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
        radius: card.radius,
        transparency: card.transparency,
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
    // Case studies, feedback and guests draw their own heading and logo.
    let own = block.kind != ShowKind::Products;
    let title = if own {
        Some(block.heading.clone())
    } else {
        words(TextRole::Heading)
    }
    .filter(|t| !t.is_empty())
    .unwrap_or_else(|| look.name.clone());
    let subtitle = if own {
        block.subtitle.clone()
    } else {
        words(TextRole::Subtitle).unwrap_or_default()
    };
    provide_context(block.kind);
    provide_context(block.wall.as_deref().cloned().unwrap_or_default());
    provide_context(block.welcome.as_deref().cloned().unwrap_or_default());
    let (is_timeline, style, show) = match block.view {
        BlockView::Timeline { layout } => (true, layout, ShowcaseLook::default()),
        BlockView::Showcase { style } => (
            false,
            TimelineLayout::default(),
            ShowcaseLook {
                style,
                kind: block.kind,
                wheel_right: block.wheel_right,
                flat_wheel: block.flat_wheel,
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
    // The editor's selected card, for the views that show one at a time.
    let marked = use_context::<Marked>().and_then(|m| m.0);
    let marked = Signal::derive(move || marked);
    // The block's own heading and logo only hold their room: the slide's elements show them.
    view! {
        <div class="dk-block" class:dk-own=own>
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
            marked
        />
        </div>
    }
}

fn words_style(theme: &Theme, style: TextStyle, role: TextRole, behind: &str, fit: f64) -> String {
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
        _ => theme.picked_ink(style.ink, behind),
    };
    let align = match style.align {
        Some(Align::Center) => "center",
        Some(Align::Right) => "right",
        Some(Align::Justify) => "justify",
        _ => "left",
    };
    let bold = style.bold.unwrap_or(big || role == TextRole::Label);
    // A size set in pixels is the frame's own pixels; the old three sizes follow the role.
    let font_size = match style.px {
        Some(px) => format!("{px}px"),
        None => format!("calc({size} * {})", style.size.factor() * fit),
    };
    let mut css = format!(
        "font-size:{font_size};color:{colour};text-align:{align};font-weight:{};font-family:var(--font-{});",
        if bold { 700 } else { 400 },
        if heading { "heading" } else { "body" },
    );
    if style.italic {
        css.push_str("font-style:italic;");
    }
    if style.underline {
        css.push_str("text-decoration:underline;");
    }
    if let Some(em) = style.spacing.em() {
        css.push_str(&format!("letter-spacing:{em}em;"));
    }
    css
}

#[cfg(test)]
pub(crate) fn words_style_for_test(
    theme: &Theme,
    style: TextStyle,
    role: TextRole,
    behind: &str,
    fit: f64,
) -> String {
    words_style(theme, style, role, behind, fit)
}

#[cfg(test)]
pub(crate) fn button_style_for_test(theme: &Theme, look: ButtonLook, behind: &str) -> String {
    button_style(theme, look, behind)
}

fn button_style(theme: &Theme, look: ButtonLook, behind: &str) -> String {
    let paint = look.paint(theme, behind);
    let radius = match look.shape {
        ButtonShape::Pill | ButtonShape::Outline => "999px",
        ButtonShape::Rounded => "calc(var(--fu,1px)*16)",
        ButtonShape::Text => "0",
    };
    let size = match look.text.px {
        Some(px) => format!("{px}px"),
        None => format!("calc(var(--fu,1px)*{:.1})", 28.0 * look.size.factor()),
    };
    let mut css = format!(
        "font-size:{size};background:{};color:{};border-color:{};border-radius:{radius}",
        paint.fill.as_deref().unwrap_or("transparent"),
        paint.words,
        paint.border.as_deref().unwrap_or("transparent"),
    );
    if let Some(bold) = look.text.bold {
        css.push_str(if bold {
            ";font-weight:700"
        } else {
            ";font-weight:400"
        });
    }
    if look.text.italic {
        css.push_str(";font-style:italic");
    }
    if look.text.underline {
        css.push_str(";text-decoration:underline");
    }
    css
}

/// The rounding of a picture's edges as a CSS length.
fn picture_corner(e: &SlideElement) -> String {
    match e.corners {
        frames_core::PictureCorners::Brand => "var(--radius)".to_string(),
        _ => format!("calc(var(--fu, 1px) * {})", e.radius.unwrap_or(24)),
    }
}

/// The pictures, videos and maps, with their touchpoints.
fn slider(id: uuid::Uuid, media: Vec<SliderItem>, look: &Look) -> impl IntoView {
    let touches: Vec<LayerItem> = media.iter().flat_map(|m| m.touches.clone()).collect();
    let looks = crate::views::ItemLooks(media.iter().map(|m| (m.radius, m.transparency)).collect());
    let pictures: Vec<MediaRef> = media.into_iter().map(|m| m.media).collect();
    let item = Item {
        id,
        tag: String::new(),
        cover: None,
        filter: None,
        more_filters: Vec::new(),
        focus: Default::default(),
        turn: 0,
        radius: 0,
        transparency: 0,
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
    // The editor says which of this slider's items it shows.
    let shown = use_context::<ShownItem>()
        .and_then(|s| s.0)
        .filter(|s| s.0 == id)
        .map(|s| s.1);
    let shown = ShownPicture(Signal::derive(move || shown));
    view! {
        <div class="dk-media">
            <Provider value=shown>
                <Provider value=looks>
                    <ItemDetail item attach=RwSignal::new(None) on_close=Callback::new(|()| {}) />
                </Provider>
            </Provider>
        </div>
        {(!touches.is_empty())
            .then(|| view! { <div class="dk-over"><Layer items=touches screen width height /></div> })}
    }
}

/// `behind` is the colour its words are over.
fn element(e: SlideElement, look: &Look, nav: Nav, behind: &str) -> AnyView {
    // A text box that keeps its width: the words wrap, and it grows taller if they need room.
    let grows = matches!(e.kind, SlideKind::Text { fixed: true, .. });
    let place = format!(
        "left:{}%;top:{}%;width:{}%;{}:{}%;opacity:{};",
        e.x,
        e.y,
        e.w,
        if grows { "min-height" } else { "height" },
        e.h,
        1.0 - f64::from(e.transparency) / 100.0
    );
    let theme = &look.theme;
    let link = e.link;
    let fit = e.id.to_string();
    let takes = e.takes_touches();
    let pin = takes.then(|| e.pin_name());
    let media_mark = takes.then(|| e.id.to_string());
    let over = (takes && !e.touches.is_empty()).then(|| {
        let items = e.pinned_touches();
        let screen = theme.background.clone();
        let (width, height) = (look.width, look.height);
        view! { <div class="dk-over"><Layer items screen width height /></div> }
    });
    // Text is drawn only as big as its words, so only that much can be pressed.
    let hug = match &e.kind {
        SlideKind::Text {
            fixed: false,
            style,
            ..
        } => Some(match style.align {
            Some(Align::Center) => "center",
            Some(Align::Right) => "right",
            _ => "left",
        }),
        _ => None,
    };
    // A slider's touchpoints are placed against the whole screen, so it has no box of its own.
    if let SlideKind::Slider { media } = e.kind {
        let at = format!("--x:{}%;--y:{}%;--w:{}%;--h:{}%", e.x, e.y, e.w, e.h);
        if media.is_empty() {
            return ().into_any();
        }
        let id = e.id.to_string();
        return view! { <div style=at data-slider=id>{slider(e.id, media, look)}</div> }.into_any();
    }
    let inside = match e.kind {
        SlideKind::Text {
            text,
            style,
            role,
            rich,
            fixed,
        } => {
            let shown = if text.is_empty() && role == TextRole::Heading && rich.is_empty() {
                look.name.clone()
            } else {
                text
            };
            // A long title in a box made for a shorter one is set smaller, not cut off.
            let scale = frames_core::ContentScale::of(look.width, look.height);
            let size = match role {
                TextRole::Heading | TextRole::Title => scale.heading,
                TextRole::Body => scale.subheading * 1.15,
                _ => scale.subheading,
            };
            // Only text of the old kind is made smaller to fit; a size that was set is kept, and
            // a box that keeps its width grows instead.
            let fit = if fixed || style.px.is_some() {
                1.0
            } else {
                frames_core::fit_text(
                    &shown,
                    f64::from(e.w) / 100.0 * f64::from(look.width),
                    f64::from(e.h) / 100.0 * f64::from(look.height),
                    size * style.size.factor(),
                )
            };
            let css = words_style(theme, style, role, behind, fit);
            if rich.is_empty() && style.list.is_none() {
                view! { <div class="dk-words" style=css>{shown}</div> }.into_any()
            } else {
                let paragraphs = frames_core::shown_paragraphs(&shown, &rich);
                let inner = crate::rich::paragraphs_view(&paragraphs, &style, theme);
                view! { <div class="dk-words dk-rich" style=css>{inner}</div> }.into_any()
            }
        }
        SlideKind::Image { media } => match (media, e.map.clone()) {
            (Some(id), Some(map)) if e.rotate.is_multiple_of(360) && e.corners.is_square() => {
                view! { <MapPicture id map=*map class="dk-fit" /> }.into_any()
            }
            (Some(id), Some(map)) => {
                let aspect = f64::from(e.w) * f64::from(look.width)
                    / (f64::from(e.h) * f64::from(look.height)).max(1.0);
                let corner = if e.corners.is_square() {
                    String::new()
                } else {
                    picture_corner(&e)
                };
                view! { <MapTurned id map=*map rotate=e.rotate corner aspect /> }.into_any()
            }
            (media, _) if !e.corners.is_square() && e.rotate.is_multiple_of(360) => {
                // The picture's own edges are rounded; it is still shown whole.
                let corner = picture_corner(&e);
                media
                    .map(|id| {
                        view! {
                            <div class="dk-round" style=format!("--corner:{corner}")>
                                <MediaView id />
                            </div>
                        }
                    })
                    .into_any()
            }
            (media, _) => {
                let aspect = f64::from(e.w) * f64::from(look.width)
                    / (f64::from(e.h) * f64::from(look.height)).max(1.0);
                // Rotated: rounded edges follow the picture, not its box.
                let corner = if e.corners.is_square() {
                    String::new()
                } else {
                    picture_corner(&e)
                };
                media
                    .map(|id| view! { <Turned id rotate=e.rotate class="dk-fit" aspect corner /> })
                    .into_any()
            }
        },
        // On the left half it sits against its left edge, in line with the words.
        SlideKind::Logo => {
            let class = if e.x + e.w / 2.0 < 50.0 {
                "dk-fit dk-left"
            } else {
                "dk-fit"
            };
            theme
                .logo
                .map(|id| view! { <Turned id rotate=e.rotate class=class /> })
                .into_any()
        }
        // Drawn as the old free-hand shapes are, filling the element's box.
        SlideKind::Shape { shape, ink } => {
            let mut item = LayerItem::new(LayerKind::Shape { shape, ink });
            (item.x, item.y, item.w, item.h) = (0.0, 0.0, 100.0, 100.0);
            item.border = e.border;
            item.border_ink = e.border_ink;
            item.radius = e.radius;
            item.no_fill = e.no_fill;
            item.weight = e.weight;
            item.dashed = e.dashed;
            item.arrows = e.arrows;
            let screen = theme.background.clone();
            let turn = format!(
                "position:absolute;inset:0;transform:rotate({}deg)",
                e.rotate % 360
            );
            if e.sides >= 3 && shape == LayerShape::Rect {
                // A regular polygon, as wide and tall as its box.
                let fill = crate::stage::css_safe(theme.ink(ink).unwrap_or(&theme.accent));
                let style = format!(
                    "{turn};background:{fill};clip-path:polygon({})",
                    frames_core::polygon_points(e.sides)
                );
                view! { <div style=style></div> }.into_any()
            } else {
                view! {
                    <div style=turn>
                        <Layer items=vec![item] screen width=look.width height=look.height />
                    </div>
                }
                .into_any()
            }
        }
        SlideKind::Button { label, look } => {
            let css = button_style(theme, look, behind);
            view! { <span class="dk-button" style=css>{label}</span> }.into_any()
        }
        SlideKind::Table(mut table) => {
            table.validate();
            crate::design::table_view(&table, theme, Some(behind))
        }
        SlideKind::Icon { icon, ink } => {
            let colour = theme.ink(ink).unwrap_or(&theme.accent).to_string();
            view! {
                <div class="dk-icon" style=format!("color:{}", crate::stage::css_safe(&colour))>
                    <crate::icons::MarkerIcon id=icon />
                </div>
            }
            .into_any()
        }
        SlideKind::Qr { address, caption } => view! {
            <div class="dk-qr">
                {crate::cases::qr_code(&address, f64::from(look.width.min(look.height)) * 0.12)}
                <span>{caption}</span>
            </div>
        }
        .into_any(),
        SlideKind::Block(_) | SlideKind::Slider { .. } => ().into_any(),
    };
    if let Some(align) = hug {
        let inner = match link {
            Some(link) => view! {
                <button type="button" class="dk-hugged dk-link" data-fit=fit on:click=move |_| nav.follow(link)>
                    {inside}
                </button>
            }
            .into_any(),
            None => view! { <div class="dk-hugged" data-fit=fit>{inside}</div> }.into_any(),
        };
        let place = format!("{place}text-align:{align};");
        return view! { <div class="dk-element dk-hug" style=place>{inner}</div> }.into_any();
    }
    let drawn = match link {
        Some(link) => view! {
            <button type="button" class="dk-element dk-link" data-fit=fit data-pin=pin data-media=media_mark
                style=place on:click=move |_| nav.follow(link)>
                {inside}
            </button>
        }
        .into_any(),
        None => view! {
            <div class="dk-element" data-fit=fit data-pin=pin data-media=media_mark style=place>{inside}</div>
        }
        .into_any(),
    };
    view! {
        {drawn}
        {over}
    }
    .into_any()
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
    provide_context(
        FrameLook::new(&deck.theme, deck.width, deck.height, styles_of(deck))
            .with_runs(runs_of(deck)),
    );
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

/// The card the editor has selected, by its place.
#[derive(Clone, Copy)]
struct Marked(Option<usize>);

/// The slider and the item of it that the editor has selected.
#[derive(Clone, Copy)]
struct ShownItem(Option<(uuid::Uuid, usize)>);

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
    /// The strip or folder shown open.
    #[prop(optional_no_strip)]
    open: Option<usize>,
    /// The card a carousel shows in the middle.
    #[prop(optional_no_strip)]
    middle: Option<usize>,
    /// How far along a long track the view is.
    #[prop(optional)]
    pan: Option<RwSignal<f64>>,
    /// Filled in with the long track's reach, if the slide has one.
    #[prop(optional)]
    track: Option<RwSignal<(f64, f64, bool)>>,
    /// A slider and the item of it to show.
    #[prop(optional_no_strip)]
    shown: Option<(uuid::Uuid, usize)>,
) -> impl IntoView {
    provide_context(ShownItem(shown));
    provide_context(Marked(middle));
    provide_context(crate::edit::Hints);
    provide_views(&deck, kinds);
    let shows = ShowState::new();
    shows.open.set(open);
    shows.at.set(middle.unwrap_or(0) as f64);
    provide_context(shows);
    if let Some(track) = track {
        track.set((0.0, 0.0, false));
        provide_context(TrackReach(track));
    }
    if let Some(pos) = pan {
        provide_context(Playing {
            pos,
            dragged: RwSignal::new(true),
            auto: Signal::derive(|| false),
            remote: false,
            target: Signal::derive(|| None),
            done: Callback::new(|()| {}),
        });
    }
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
    #[prop(into)] title: String,
    #[prop(optional)] kinds: MediaKinds,
) -> impl IntoView {
    let mut deck = deck;
    deck.settle_corners();
    if !frames_core::SHOW_WELCOME_LOOP && deck.slides.iter().any(|s| !s.welcome_loop) {
        deck.slides.retain(|s| !s.welcome_loop);
    }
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

    // A remote or keyboard is in use: only then is the first button of a new view highlighted.
    let by_keys = StoredValue::new(false);
    window_event_listener(leptos::ev::pointerdown, move |_| by_keys.set_value(false));
    window_event_listener(leptos::ev::keydown, move |e| {
        by_keys.set_value(true);
        quiet.set(0);
        if crate::remote::popup_key(&e) {
            e.prevent_default();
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
        if by_keys.get_value() {
            set_timeout(focus_first, Duration::from_millis(60));
        }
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
        let coming = match slide.transition {
            Transition::None => "dk-slide",
            Transition::Fade => "dk-slide dk-in-fade",
            Transition::Slide => "dk-slide dk-in-slide",
        };
        Some(view! {
            <div class=coming>{slide_view(slide, &look, filter, nav)}</div>
            {start}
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
    }
}

pub(crate) const CSS: &str = r#"
.dk-element{position:absolute;min-width:0;min-height:0}
.dk-block:not(.dk-own) .head-words,.dk-block:not(.dk-own) .frame-logo{visibility:hidden}
.dk-handles{position:absolute}
.dk-blur{position:absolute;inset:-60px;background-size:cover;background-position:center;filter:blur(40px) brightness(.6)}
.dk-start{position:absolute;inset:0;width:100%;height:100%;background:none;border:0;cursor:pointer;z-index:20}
button.dk-link{background:none;border:0;padding:0;color:inherit;text-align:left;cursor:pointer;display:block}
.dk-button{display:flex;align-items:center;justify-content:center;width:100%;height:100%;box-sizing:border-box;
  border:calc(var(--fu,1px)*3) solid transparent;padding:0 .4em;overflow:hidden;white-space:nowrap;font-weight:700;
  line-height:1.2;font-family:var(--font-body)}
.dk-hug{pointer-events:none}
.dk-hugged{display:inline-block;vertical-align:top;max-width:100%;max-height:100%;overflow:hidden;pointer-events:auto}
.dk-words{white-space:pre-wrap;line-height:1.35;overflow-wrap:anywhere}
.dk-rich{white-space:normal}
.dk-fit{width:100%;height:100%;object-fit:contain;display:block}
.dk-round{width:100%;height:100%;display:flex;align-items:center;justify-content:center}
.dk-round>img,.dk-round>video{width:auto;height:auto;max-width:100%;max-height:100%;display:block;border-radius:var(--corner)}
.dk-left{object-position:left bottom}
.dk-block.dk-own .cs-logo{left:72px;right:auto;top:auto;bottom:24px}
.dk-block.dk-own .fb-head .frame-logo{position:absolute;left:72px;bottom:24px;margin:0}
.dk-back{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.dk-qr{display:flex;align-items:center;gap:24px;font-size:var(--fs-sub);height:100%}
.dk-qr svg{height:100%;width:auto;aspect-ratio:1}
.dk-icon,.dk-icon svg{display:block;width:100%;height:100%}
.dk-icon svg{fill:none;stroke:currentColor;stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round}
.dk-element .dz-table{width:100%;height:100%;box-sizing:border-box;display:grid;font-family:var(--font-body)}
.dk-element .dz-cell{min-width:0;min-height:0;box-sizing:border-box;overflow:hidden;display:flex;flex-direction:column;justify-content:center;padding:0 .5em;white-space:pre-wrap;overflow-wrap:anywhere;line-height:1.2}
.dk-slide{position:absolute;inset:0}
.dk-in-fade{animation:dk-fade .5s ease both}
.dk-in-slide{animation:dk-slide .45s ease both}
@keyframes dk-fade{from{opacity:0}}
@keyframes dk-slide{from{transform:translateX(6%);opacity:0}}
.dk-media{position:absolute;left:var(--x);top:var(--y);width:var(--w);height:var(--h)}
.dk-media:has(.map-full){left:0;top:0;width:100%;height:100%;z-index:30}
.dk-media .detail{position:static;display:flex;flex-direction:column;padding:0;height:100%}
.dk-media .detail-head,.dk-media .detail-text{display:none}
.dk-media .detail-media{flex:1;height:100%}
.dk-over{position:absolute;inset:0;pointer-events:none}
.dk-over button,.dk-over .tp-veil{pointer-events:auto}
"#;

#[cfg(test)]
mod role_style_tests {
    use super::styles_of;
    use frames_core::{builtin_templates, Deck, InteractiveFrame, SlideKind, TextStyle, Theme};
    use uuid::Uuid;

    fn deck() -> Deck {
        let media = |_: &str| Some(Uuid::from_u128(7));
        builtin_templates(&Theme::default(), &media)
            .into_iter()
            .find_map(|t| {
                let content = serde_json::to_value(&t.content).ok()?;
                let f: InteractiveFrame = serde_json::from_value(content.clone()).ok()?;
                let (deck, _) = Deck::from_frame(&f, content, &|_| false).ok()?;
                deck.slides
                    .iter()
                    .any(|s| s.block().is_some_and(|b| b.cards.len() > 2))
                    .then_some(deck)
            })
            .expect("a template with cards")
    }

    #[test]
    fn a_role_style_reaches_every_card_and_a_cards_own_wins() {
        let mut deck = deck();
        let big = TextStyle {
            px: Some(40),
            ..TextStyle::default()
        };
        let mine = TextStyle {
            px: Some(18),
            ..TextStyle::default()
        };
        let mut first = None;
        for e in deck.slides.iter_mut().flat_map(|s| &mut s.elements) {
            if let SlideKind::Block(b) = &mut e.kind {
                if b.cards.len() > 2 {
                    b.role_styles.insert("title".into(), big);
                    b.cards[0].styles.insert("title".into(), mine);
                    first = Some(b.cards.iter().map(|c| c.id).collect::<Vec<_>>());
                }
            }
        }
        let ids = first.unwrap();
        let styles = styles_of(&deck);
        assert_eq!(styles[&format!("{}.title", ids[0])].px, Some(18));
        for id in &ids[1..] {
            assert_eq!(styles[&format!("{id}.title")].px, Some(40));
        }
        // Without a role style nothing is added: cards keep the template's look.
        let plain = styles_of(&self::deck());
        assert!(plain.keys().all(|k| !k.ends_with(".title")));
    }
}
