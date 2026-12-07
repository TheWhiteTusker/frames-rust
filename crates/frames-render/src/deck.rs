//! A view of a converted deck, for checking the conversion: the slide list, one slide at a time,
//! and links that work. Smart blocks are drawn plainly here; their real styles come with the
//! player for slides. Nothing in it edits or saves.

use crate::media::{media_url, MediaKinds, MediaView, Turned};
use crate::theme_vars;
use frames_core::{
    Align, Card, Deck, FontRole, LayerKind, LayerShape, Link, Slide, SlideElement, SlideKind,
    SliderItem, SmartBlock, TextRole, TextStyle, Theme,
};
use leptos::prelude::*;

/// Where the visitor is, and the way there.
#[derive(Clone, Copy)]
struct Nav {
    deck: StoredValue<Deck>,
    at: RwSignal<usize>,
    came: RwSignal<Vec<usize>>,
    /// The card of a style that opens in place.
    open: RwSignal<Option<Card>>,
}

impl Nav {
    fn go(self, to: usize) {
        let from = self.at.get_untracked();
        if to != from {
            self.came.update(|c| c.push(from));
            self.at.set(to);
        }
        self.open.set(None);
    }

    fn follow(self, link: Link) {
        let from = self.at.get_untracked();
        let came = self.came.with_untracked(|c| c.last().copied());
        let to = self.deck.with_value(|d| d.follow(link, from, came));
        match (link, to) {
            (Link::Back, Some(to)) => {
                self.came.update(|c| {
                    c.pop();
                });
                self.at.set(to);
            }
            (_, Some(to)) => self.go(to),
            // Nowhere to go back to: the first slide.
            (Link::Back, None) => self.go(self.deck.with_value(Deck::start)),
            _ => {}
        }
    }
}

/// A text's usual size, in hundredths of the screen's short side.
fn size_of(role: TextRole) -> f64 {
    match role {
        TextRole::Heading => 5.6,
        TextRole::Title => 5.0,
        TextRole::Subtitle => 2.8,
        TextRole::Label => 2.6,
        TextRole::Body => 2.4,
        TextRole::Plain => 2.8,
    }
}

fn words_style(theme: &Theme, style: TextStyle, role: TextRole, over_picture: bool) -> String {
    let heading = match style.font {
        FontRole::Heading => true,
        FontRole::Body => false,
        FontRole::Auto => matches!(role, TextRole::Heading | TextRole::Title),
    };
    let colour = if over_picture {
        "#ffffff".to_string()
    } else {
        theme.text_ink(style.ink, &theme.background)
    };
    let align = match style.align {
        Some(Align::Center) => "center",
        Some(Align::Right) => "right",
        _ => "left",
    };
    let bold = style
        .bold
        .unwrap_or(matches!(role, TextRole::Heading | TextRole::Title));
    let mut css = format!(
        "font-size:{:.2}cqmin;color:{colour};text-align:{align};font-weight:{};font-family:var(--font-{});",
        size_of(role) * style.size.factor(),
        if bold { 700 } else { 400 },
        if heading { "heading" } else { "body" },
    );
    if style.italic {
        css.push_str("font-style:italic;");
    }
    if let Some(em) = style.spacing.em() {
        css.push_str(&format!("letter-spacing:{em}em;"));
    }
    if over_picture {
        css.push_str("text-shadow:0 0 12px #000;");
    }
    css
}

#[component]
fn Slider(media: Vec<SliderItem>) -> impl IntoView {
    let at = RwSignal::new(0usize);
    let media = StoredValue::new(media);
    let shown = move || {
        media.with_value(|m| {
            let item = m.get(at.get())?.clone();
            let marks = item
                .touches
                .iter()
                .map(|t| {
                    let label = match &t.kind {
                        LayerKind::Touch(t) => t.label.clone(),
                        _ => String::new(),
                    };
                    view! {
                        <span class="dk-touch" style=format!("left:{}%;top:{}%", t.x, t.y) title=label></span>
                    }
                })
                .collect_view();
            let kind = if item.media.map.is_some() { "Map" } else { "" };
            Some(view! {
                <div class="dk-hero">
                    <Turned id=item.media.id rotate=item.media.rotate class="dk-fit" />
                    {marks}
                </div>
                <p class="dk-caption">{kind} " " {item.media.title} " " {item.media.caption}</p>
            })
        })
    };
    let count = media.with_value(Vec::len);
    let dots = (count > 1).then(|| {
        (0..count)
            .map(|i| {
                view! {
                    <button type="button" class:on=move || at.get() == i on:click=move |_| at.set(i)>
                        {i + 1}
                    </button>
                }
            })
            .collect_view()
    });
    view! { <div class="dk-slider">{shown}<div class="dk-dots">{dots}</div></div> }
}

#[component]
fn Cards(block: SmartBlock, nav: Nav) -> impl IntoView {
    let across = block.cards.len().clamp(1, 4);
    let cards = block
        .cards
        .into_iter()
        .map(|card| {
            let cover = card
                .cover
                .map(|id| view! { <Turned id rotate=card.rotate class="dk-cover" /> });
            let label = card.label.clone();
            let title = card.title.clone();
            let text = card.text.clone();
            view! {
                <button
                    type="button"
                    class="dk-card"
                    on:click=move |_| match card.link {
                        Some(link) => nav.follow(link),
                        None => nav.open.set(Some(card.clone())),
                    }
                >
                    {cover}
                    <span class="dk-label">{label}</span>
                    <strong>{title}</strong>
                    <span>{text}</span>
                </button>
            }
        })
        .collect_view();
    view! {
        <div class="dk-cards" style=format!("grid-template-columns:repeat({across},minmax(0,1fr))")>
            {cards}
        </div>
    }
}

fn element(e: SlideElement, theme: &Theme, nav: Nav, over_picture: bool) -> impl IntoView {
    let place = format!(
        "left:{}%;top:{}%;width:{}%;height:{}%;opacity:{};",
        e.x,
        e.y,
        e.w,
        e.h,
        1.0 - f64::from(e.transparency) / 100.0
    );
    let link = e.link;
    let inside = match e.kind {
        SlideKind::Text { text, style, role } => {
            let shown = if text.is_empty() && role == TextRole::Heading {
                nav.title()
            } else {
                text
            };
            let css = words_style(theme, style, role, over_picture);
            view! { <div class="dk-words" style=css>{shown}</div> }.into_any()
        }
        SlideKind::Image { media } => media
            .map(|id| view! { <Turned id rotate=e.rotate class="dk-fit" /> })
            .into_any(),
        SlideKind::Logo => theme
            .logo
            .map(|id| view! { <MediaView id class="dk-fit" /> })
            .into_any(),
        SlideKind::Shape { shape, ink } => {
            let fill = theme.ink(ink).unwrap_or(&theme.accent).to_string();
            let css = match shape {
                LayerShape::Line => format!("height:0;margin-top:1cqmin;border-top:4px solid {fill}"),
                LayerShape::Circle => format!("height:100%;border-radius:50%;background:{fill}"),
                LayerShape::Rect => format!(
                    "height:100%;border-radius:{}px;background:{fill}",
                    e.radius.map_or(theme.radius, u32::from)
                ),
            };
            view! { <div style=css></div> }.into_any()
        }
        SlideKind::Button { label } => view! { <div class="dk-button">{label}</div> }.into_any(),
        SlideKind::Qr { address, caption } => {
            view! { <div class="dk-qr"><b>"QR code"</b><span>{caption}</span><small>{address}</small></div> }
                .into_any()
        }
        SlideKind::Slider { media } => view! { <Slider media /> }.into_any(),
        SlideKind::Block(block) => view! { <Cards block=*block nav /> }.into_any(),
    };
    view! {
        <div
            class="dk-element"
            class:dk-linked=link.is_some()
            style=place
            on:click=move |_| link.into_iter().for_each(|l| nav.follow(l))
        >
            {inside}
        </div>
    }
}

impl Nav {
    fn title(self) -> String {
        use_context::<FrameName>().map(|n| n.0).unwrap_or_default()
    }
}

#[derive(Clone)]
struct FrameName(String);

fn slide_view(slide: Slide, theme: Theme, nav: Nav) -> impl IntoView {
    let behind = slide.background.map(|id| {
        let blur = format!("background-image:url({})", media_url(id));
        view! { <div class="dk-blur" style=blur></div><MediaView id class="dk-back" /> }
    });
    let over = slide.background.is_some();
    let elements = slide
        .elements
        .into_iter()
        .map(|e| element(e, &theme, nav, over))
        .collect_view();
    view! { {behind} {elements} }
}

#[component]
pub fn DeckView(
    deck: Deck,
    notes: Vec<String>,
    #[prop(into)] title: String,
    #[prop(optional)] kinds: MediaKinds,
) -> impl IntoView {
    provide_context(kinds);
    provide_context(FrameName(title));
    let theme = deck.theme.clone();
    let vars = theme_vars(&theme);
    let (width, height) = (deck.width, deck.height);
    let start = deck.start();
    let nav = Nav {
        deck: StoredValue::new(deck),
        at: RwSignal::new(start),
        came: RwSignal::new(Vec::new()),
        open: RwSignal::new(None),
    };
    // Welcome slides first, then the rest, with linked ones indented.
    let list = nav.deck.with_value(|d| {
        let main = d.start();
        d.slides
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let name = format!("{} · {}", i + 1, s.name);
                let inset = !s.welcome_loop && i > main;
                view! {
                    <button
                        type="button"
                        class:on=move || nav.at.get() == i
                        class:dk-inset=inset
                        on:click=move |_| nav.go(i)
                    >
                        {name}
                    </button>
                }
            })
            .collect_view()
    });
    let slide = move || {
        let i = nav.at.get();
        let slide = nav.deck.with_value(|d| d.slides.get(i).cloned())?;
        Some(slide_view(slide, theme.clone(), nav))
    };
    let open = move || {
        nav.open.get().map(|card| {
            let detail = card.open.unwrap_or_default();
            let media: Vec<SliderItem> = detail
                .media
                .iter()
                .map(|m| SliderItem {
                    media: m.clone(),
                    touches: Vec::new(),
                })
                .collect();
            view! {
                <div class="dk-open">
                    <button type="button" class="dk-button" on:click=move |_| nav.open.set(None)>
                        "Close"
                    </button>
                    <h2>{detail.title}</h2>
                    <p>{detail.subtitle}</p>
                    <p class="dk-words">{detail.body}</p>
                    <div class="dk-open-media"><Slider media /></div>
                </div>
            }
        })
    };
    let notes = (!notes.is_empty()).then(|| {
        let rows = notes
            .into_iter()
            .map(|n| view! { <li>{n}</li> })
            .collect_view();
        view! { <details class="dk-notes"><summary>"Left out or moved"</summary><ul>{rows}</ul></details> }
    });
    let frame = format!(
        "{vars}aspect-ratio:{width}/{height};width:min(100%, calc((100vh - 32px) * {width} / {height}))"
    );
    view! {
        <style>{crate::fonts::CSS}{CSS}</style>
        <div class="dk">
            <nav class="dk-list">{list}{notes}</nav>
            <main>
                <div class="dk-slide" style=frame>
                    {slide}
                    {open}
                </div>
            </main>
        </div>
    }
}

const CSS: &str = r#"
.dk{position:fixed;inset:0;display:flex;background:#111;color:#eee;font:14px system-ui,sans-serif}
.dk-list{width:220px;overflow-y:auto;padding:8px;display:flex;flex-direction:column;gap:4px}
.dk-list button{text-align:left;padding:8px;background:#222;color:#eee;border:1px solid #444;border-radius:6px;cursor:pointer}
.dk-list button.on{border-color:#c6f432}
.dk-list .dk-inset{margin-left:16px}
.dk-notes{margin-top:12px}.dk-notes ul{padding-left:16px}
.dk main{flex:1;min-width:0;display:flex;align-items:center;justify-content:center;padding:16px}
.dk-slide{position:relative;container-type:size;overflow:hidden;background:var(--bg);color:var(--on-bg);font-family:var(--font-body)}
.dk-blur{position:absolute;inset:-40px;background-size:cover;background-position:center;filter:blur(28px)}
.dk-back{position:absolute;inset:0;width:100%;height:100%;object-fit:contain}
.dk-element{position:absolute;min-width:0;min-height:0}
.dk-linked{cursor:pointer}
.dk-words{white-space:pre-wrap;overflow:hidden;line-height:1.25;height:100%}
.dk-fit{width:100%;height:100%;object-fit:contain;display:block}
.dk-button{display:inline-block;background:var(--accent);color:var(--on-accent);border:0;border-radius:999px;
  padding:1.2cqmin 3cqmin;font-size:2.6cqmin;font-weight:700;cursor:pointer}
.dk-qr{display:flex;flex-direction:column;height:100%;border:2px dashed currentColor;padding:1cqmin;font-size:1.8cqmin;overflow:hidden}
.dk-slider{display:flex;flex-direction:column;height:100%;min-height:0}
.dk-hero{position:relative;flex:1;min-height:0}
.dk-touch{position:absolute;width:2.6cqmin;height:2.6cqmin;transform:translate(-50%,-50%);border-radius:50%;
  background:var(--accent);border:3px solid #fff}
.dk-caption{margin:1cqmin 0;font-size:2cqmin}
.dk-dots{display:flex;gap:1cqmin;justify-content:center}
.dk-dots button{font-size:1.8cqmin;border:2px solid var(--accent);background:none;color:inherit;border-radius:6px;cursor:pointer}
.dk-dots button.on{background:var(--accent);color:var(--on-accent)}
.dk-cards{display:grid;gap:2cqmin;padding:2cqmin 4cqmin;height:100%;overflow-y:auto;align-content:start;box-sizing:border-box}
.dk-card{display:flex;flex-direction:column;gap:.6cqmin;text-align:left;padding:1.6cqmin;border:0;border-radius:var(--radius);
  background:var(--card);color:var(--on-card);font:2cqmin var(--font-body);cursor:pointer;min-width:0}
.dk-card .dk-cover{width:100%;height:20cqmin;object-fit:contain}
.dk-card strong{font-size:2.6cqmin}
.dk-label{font-weight:700}
.dk-open{position:absolute;inset:0;background:var(--bg);color:var(--on-bg);padding:4cqmin;display:flex;flex-direction:column;
  gap:1cqmin;font-size:2.4cqmin;z-index:2}
.dk-open .dk-button{align-self:flex-start}
.dk-open h2{margin:0;font-size:5cqmin;font-family:var(--font-heading)}
.dk-open .dk-words{height:auto;margin:0}
.dk-open-media{flex:1;min-height:0}
"#;
