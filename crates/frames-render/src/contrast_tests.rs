//! Readability: draws every screen to HTML, applies the renderer's own stylesheets the way a
//! browser would (selectors, specificity, variables, mixed and see-through colours, opacity) and
//! checks every piece of text against what is behind it.
//!
//! What it does not see: text over photos and videos (the welcome slides, picture arrows), parts
//! that only open on a tap (map, attachments), the editor's own controls, and one box lying over
//! another that does not contain it. `every_text_colour_comes_from_its_background` covers the
//! style sheets of the parts not drawn here.

use crate::showcase::ShowState;
use crate::{
    items::{items_of, layout_of},
    stage::theme_vars,
    views::{Browse, Idle, ItemDetail},
};
use frames_core::{
    contrast_ratio, InteractiveFrame, ItemColors, MainType, MainView, ShowKind, ShowcaseStyle,
    Theme, TimelineLayout, WelcomeDesign,
};
use leptos::{prelude::*, tachys::view::RenderHtml};
use serde_json::json;
use std::{collections::HashMap, sync::Arc};

const SHEETS: [&str; 11] = [
    crate::views::CSS,
    crate::timeline::CSS,
    crate::styled::CSS,
    crate::pan::CSS,
    crate::mapview::CSS,
    crate::video::CSS,
    crate::layer::CSS,
    crate::showcase::CSS,
    crate::touch::CSS,
    crate::cases::CSS,
    crate::welcome::CSS,
];

// ---- The brands, as they are set up today -------------------------------------------------------

fn brand(colours: [&str; 5], others: &[&str]) -> Theme {
    let [background, surface, text, muted, accent] = colours.map(str::to_string);
    let mut palette = vec![
        background.clone(),
        surface.clone(),
        text.clone(),
        muted.clone(),
        accent.clone(),
    ];
    palette.extend(others.iter().map(|c| c.to_string()));
    Theme {
        accent_text: frames_core::contrast_text(&accent),
        background,
        surface,
        text,
        muted,
        accent,
        palette,
        ..Theme::default()
    }
}

fn brands() -> [(&'static str, Theme); 3] {
    [
        (
            "White Tusker",
            brand(
                ["#FFFFFF", "#4A5565", "#000000", "#6A7282", "#E31D3E"],
                &["#A4A2A5"],
            ),
        ),
        (
            "Drava",
            brand(
                ["#393B3D", "#4A4D51", "#E1E1E6", "#C3C3CB", "#92FF5F"],
                &["#16181A"],
            ),
        ),
        (
            "Lattice Lane",
            brand(
                ["#101418", "#1b2128", "#f4f6f8", "#9aa5b1", "#4da3ff"],
                &["#08121c"],
            ),
        ),
    ]
}

// ---- Frames to draw ------------------------------------------------------------------------------

fn id(n: u32) -> String {
    format!("00000000-0000-0000-0000-{n:012}")
}

fn frame(theme: &Theme, layout: Option<TimelineLayout>, colours: ItemColors) -> InteractiveFrame {
    let filters: Vec<_> = [&theme.accent, &theme.muted, &theme.surface]
        .iter()
        .enumerate()
        .map(|(i, c)| json!({"id": id(100 + i as u32), "label": format!("Filter {i}"), "color": c}))
        .collect();
    let detail = |i: u32| {
        json!({"title": format!("Title {i}"), "subtitle": format!("Subtitle {i}"),
               "body": "A longer text.\n\nAnd a second paragraph.",
               "said": {"words": "What they said", "designation": "Role", "company": "Firm"},
               "case": {"client": "Client", "challenge": "Hard", "approach": "Careful",
                        "solution": "Done", "results": [{"value": "4", "label": "things"}],
                        "quote": "Good", "quote_by": "Someone"}})
    };
    let main_type = match layout {
        Some(_) => MainType::Timeline,
        None => MainType::Showcase,
    };
    let mut frame = InteractiveFrame::new(main_type, 1920, 1080, theme.clone());
    let main = match layout {
        Some(layout) => {
            let events: Vec<_> = (0..6u32)
                .map(|i| {
                    // A year and an icon, so both kinds of marker with words or lines are drawn.
                    let marker = match i % 2 {
                        0 => json!("year"),
                        _ => json!({"icon": "film"}),
                    };
                    json!({"id": id(i), "year": 2000 + i, "detail": detail(i), "marker": marker,
                        "text": "A short text", "filter": id(100 + i % 3), "colour": i})
                })
                .collect();
            json!({"kind": "timeline", "layout": layout, "filters": filters, "events": events})
        }
        None => {
            let items: Vec<_> = (0..6u32)
                .map(|i| json!({"id": id(i), "filter": id(100 + i % 3), "detail": detail(i)}))
                .collect();
            json!({"kind": "showcase", "filters": filters, "items": items})
        }
    };
    let mut value = serde_json::to_value(&frame).unwrap();
    value["main"] = main;
    frame = serde_json::from_value(value).expect("the test frame loads");
    frame.item_colors = colours;
    frame
}

/// The main, welcome and detail screens of a frame, as one piece of HTML each.
fn screens(frame: &InteractiveFrame) -> [(&'static str, String); 3] {
    let (is_timeline, filters, items) = items_of(&frame.main);
    assert!(matches!(
        (&frame.main, is_timeline),
        (MainView::Timeline { .. }, true) | (MainView::Showcase { .. }, false)
    ));
    provide_context(frame.showcase.kind);
    provide_context(frame.welcome.clone());
    let vars = theme_vars(&frame.theme);
    let wrap = |inner: String| format!("<div class=\"stage\" style=\"{vars}\">{inner}</div>");
    let (filters, items) = (Arc::new(filters), Arc::new(items));
    let first = items[0].clone();
    let count = items.len();
    provide_context(ShowState::new());
    let browse = || {
        view! {
            <Browse
                is_timeline
                title="The heading".to_string()
                subtitle="The line under it".to_string()
                filters=filters.clone()
                items=items.clone()
                filter=RwSignal::new(None)
                on_open=Callback::new(|_: usize| {})
                width=frame.width
                height=frame.height
                style=layout_of(&frame.main)
                theme=frame.item_theme()
                look=frame.showcase
            />
        }
        .to_html()
    };
    let main = browse();
    let welcome = view! {
        <Idle slides=Vec::new() prompt="Touch here".to_string() logo=None tick=RwSignal::new(0) on_start=Callback::new(|()| {}) />
    }
    .to_html();
    let case = (frame.showcase.kind == ShowKind::CaseStudies).then(|| {
        let shows = ShowState::new();
        shows.open.set(Some(0));
        provide_context(shows);
        browse()
    });
    let detail = view! {
        <ItemDetail
            item=first
            attach=RwSignal::new(None)
            on_close=Callback::new(|()| {})
            place=(0, count)
            logo=None
        />
    }
    .to_html();
    [
        ("main", wrap(main)),
        ("welcome", wrap(welcome)),
        ("detail", wrap(case.unwrap_or(detail))),
    ]
}

// ---- HTML ----------------------------------------------------------------------------------------

struct Node {
    tag: String,
    attrs: HashMap<String, String>,
    parent: Option<usize>,
    words: String,
}

fn parse_html(html: &str) -> Vec<Node> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix("<!") {
            rest = &r[r.find('>').map_or(r.len(), |i| i + 1)..];
        } else if let Some(r) = rest.strip_prefix("</") {
            open.pop();
            rest = &r[r.find('>').unwrap() + 1..];
        } else if let Some(r) = rest.strip_prefix('<') {
            // The end of the tag: the first '>' that is not inside quotes.
            let mut quoted = false;
            let end = r
                .char_indices()
                .find(|(_, c)| {
                    quoted ^= *c == '"';
                    !quoted && *c == '>'
                })
                .unwrap()
                .0;
            let body = &r[..end];
            rest = &r[end + 1..];
            let closed = body.ends_with('/');
            let body = body.trim_end_matches('/');
            let (tag, mut attrs_text) = body.split_once(' ').unwrap_or((body, ""));
            let mut attrs = HashMap::new();
            while !attrs_text.trim().is_empty() {
                attrs_text = attrs_text.trim_start();
                let name_end = attrs_text.find(['=', ' ']).unwrap_or(attrs_text.len());
                let name = attrs_text[..name_end].to_string();
                attrs_text = &attrs_text[name_end..];
                let value = match attrs_text.strip_prefix("=\"") {
                    Some(v) => {
                        let close = v.find('"').unwrap();
                        attrs_text = &v[close + 1..];
                        v[..close].replace("&#39;", "'").replace("&amp;", "&")
                    }
                    None => String::new(),
                };
                attrs.insert(name, value);
            }
            nodes.push(Node {
                tag: tag.to_string(),
                attrs,
                parent: open.last().copied(),
                words: String::new(),
            });
            let void = ["img", "br", "input", "source", "hr", "meta"].contains(&tag);
            if !closed && !void {
                open.push(nodes.len() - 1);
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            if let Some(&at) = open.last() {
                nodes[at].words.push_str(rest[..end].trim());
            }
            rest = &rest[end..];
        }
    }
    nodes
}

// ---- CSS -----------------------------------------------------------------------------------------

/// One step of a selector: a tag and/or classes, and whether it must be the direct parent of the
/// step after it.
struct Step {
    tag: String,
    classes: Vec<String>,
    attrs: Vec<String>,
    direct: bool,
}

struct Rule {
    steps: Vec<Step>,
    weight: u32,
    decls: Vec<(String, String)>,
}

fn declarations(text: &str) -> Vec<(String, String)> {
    text.split(';')
        .filter_map(|d| d.split_once(':'))
        .map(|(p, v)| (p.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// The sheets as (selector, declarations). At-rules (animations, media queries) are left out.
fn blocks(css: &str) -> Vec<(String, String)> {
    let mut text = css.to_string();
    while let Some(a) = text.find("/*") {
        let b = text[a..].find("*/").map_or(text.len(), |i| a + i + 2);
        text.replace_range(a..b, "");
    }
    let mut out = Vec::new();
    let (mut depth, mut from, mut selector) = (0, 0, String::new());
    for (i, c) in text.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    selector = text[from..i].trim().to_string();
                    from = i + 1;
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if !selector.starts_with('@') {
                        out.push((selector.clone(), text[from..i].to_string()));
                    }
                    from = i + 1;
                }
            }
            _ => {}
        }
    }
    out
}

fn rules() -> Vec<Rule> {
    let mut out = Vec::new();
    for (selectors, body) in SHEETS.iter().flat_map(|s| blocks(s)) {
        for selector in selectors.split(',') {
            // `:where()` selects like the rest but weighs nothing.
            let inside = selector
                .trim()
                .strip_prefix(":where(")
                .and_then(|s| s.strip_suffix(')'));
            let selector = inside.unwrap_or(selector);
            // States (hover, focus, disabled, placeholders) are not how a screen rests.
            if selector.contains(':') {
                continue;
            }
            let mut steps: Vec<Step> = Vec::new();
            let mut weight = 0;
            for word in selector.replace('>', " > ").split_whitespace() {
                if word == ">" {
                    if let Some(s) = steps.last_mut() {
                        s.direct = true;
                    }
                    continue;
                }
                let (word, attrs) = match word.split_once('[') {
                    Some((w, a)) => (w, vec![a.trim_end_matches(']').to_string()]),
                    None => (word, Vec::new()),
                };
                let mut parts = word.split('.');
                let tag = parts.next().unwrap_or_default().replace('*', "");
                let classes: Vec<_> = parts.map(str::to_string).collect();
                weight += (classes.len() + attrs.len()) as u32 * 100 + u32::from(!tag.is_empty());
                steps.push(Step {
                    tag,
                    classes,
                    attrs,
                    direct: false,
                });
            }
            out.push(Rule {
                steps,
                weight: if inside.is_some() { 0 } else { weight },
                decls: declarations(&body),
            });
        }
    }
    out
}

fn fits(step: &Step, node: &Node) -> bool {
    let has = |class: &String| {
        node.attrs
            .get("class")
            .is_some_and(|c| c.split_whitespace().any(|w| w == class))
    };
    (step.tag.is_empty() || step.tag == node.tag)
        && step.classes.iter().all(has)
        && step.attrs.iter().all(|a| node.attrs.contains_key(a))
}

fn matches(steps: &[Step], nodes: &[Node], at: usize) -> bool {
    let Some((last, before)) = steps.split_last() else {
        return true;
    };
    if !fits(last, &nodes[at]) {
        return false;
    }
    let Some(next) = before.last() else {
        return true;
    };
    let mut parent = nodes[at].parent;
    while let Some(p) = parent {
        if matches(before, nodes, p) {
            return true;
        }
        if next.direct {
            break;
        }
        parent = nodes[p].parent;
    }
    false
}

// ---- Colours -------------------------------------------------------------------------------------

type Rgba = [f64; 4];

/// Split at the top level only: commas inside brackets stay.
fn split_args(text: &str) -> Vec<&str> {
    let (mut depth, mut from, mut out) = (0, 0, Vec::new());
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text[from..i].trim());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(text[from..].trim());
    out
}

fn colour(value: &str) -> Option<Rgba> {
    let v = value.trim();
    if v == "transparent" {
        return Some([0.0; 4]);
    }
    if let Some(hex) = v.strip_prefix('#') {
        let hex: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => hex.to_string(),
        };
        let at = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
        return Some([at(0)?.into(), at(2)?.into(), at(4)?.into(), 1.0]);
    }
    if let Some(inner) = v.strip_prefix("rgba(").or_else(|| v.strip_prefix("rgb(")) {
        let n: Vec<f64> = split_args(inner.strip_suffix(')')?)
            .iter()
            .filter_map(|p| p.parse().ok())
            .collect();
        return Some([n[0], n[1], n[2], n.get(3).copied().unwrap_or(1.0)]);
    }
    if let Some(inner) = v.strip_prefix("color-mix(") {
        let args = split_args(inner.strip_suffix(')')?);
        let part = |text: &str| match text.rsplit_once(' ') {
            Some((c, p)) if p.ends_with('%') => {
                Some((colour(c)?, p.trim_end_matches('%').parse::<f64>().ok()))
            }
            _ => Some((colour(text)?, None)),
        };
        let (a, share) = part(args.get(1)?)?;
        let (b, other) = part(args.get(2)?)?;
        let share = share.or(other.map(|o| 100.0 - o)).unwrap_or(50.0) / 100.0;
        if b[3] == 0.0 {
            return Some([a[0], a[1], a[2], a[3] * share]);
        }
        return Some(std::array::from_fn(|i| a[i] * share + b[i] * (1.0 - share)));
    }
    None
}

fn over(top: Rgba, bottom: Rgba) -> Rgba {
    let a = top[3];
    let mix = |i: usize| top[i] * a + bottom[i] * (1.0 - a);
    [mix(0), mix(1), mix(2), 1.0]
}

fn hex(c: Rgba) -> String {
    let [r, g, b, _] = c.map(|v| v.round().clamp(0.0, 255.0) as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn resolve(value: &str, vars: &HashMap<String, String>) -> String {
    let Some(start) = value.find("var(") else {
        return value.to_string();
    };
    let mut depth = 0;
    let end = value[start..]
        .char_indices()
        .find(|(_, c)| {
            depth += i32::from(*c == '(') - i32::from(*c == ')');
            *c == ')' && depth == 0
        })
        .map(|(i, _)| start + i)
        .expect("a closed var()");
    let args = split_args(&value[start + 4..end]);
    let found = vars
        .get(args[0])
        .filter(|v| !v.is_empty())
        .cloned()
        .unwrap_or_else(|| args.get(1).map_or(String::new(), |f| f.to_string()));
    resolve(
        &format!("{}{found}{}", &value[..start], &value[end + 1..]),
        vars,
    )
}

// ---- The cascade ---------------------------------------------------------------------------------

#[derive(Clone)]
struct Look {
    vars: HashMap<String, String>,
    colour: Rgba,
    behind: Rgba,
    /// How see-through this part is, and what shows through it.
    opacity: f64,
    through: Rgba,
    disabled: bool,
}

/// Every piece of text on a screen: (its element, the words, the contrast).
fn contrasts(html: &str, rules: &[Rule]) -> Vec<(String, String, f64)> {
    let nodes = parse_html(html);
    let white = [255.0, 255.0, 255.0, 1.0];
    let root = Look {
        vars: HashMap::new(),
        colour: [0.0, 0.0, 0.0, 1.0],
        behind: white,
        opacity: 1.0,
        through: white,
        disabled: false,
    };
    let mut looks: Vec<Look> = Vec::with_capacity(nodes.len());
    let mut out = Vec::new();
    for (at, node) in nodes.iter().enumerate() {
        let mut look = node
            .parent
            .map_or_else(|| root.clone(), |p| looks[p].clone());
        let inline = declarations(node.attrs.get("style").map_or("", String::as_str));
        let mut won: HashMap<&str, ((bool, u32, usize), &str)> = HashMap::new();
        let sheet = rules
            .iter()
            .enumerate()
            .filter(|(_, r)| matches(&r.steps, &nodes, at))
            .flat_map(|(order, r)| r.decls.iter().map(move |d| (r.weight, order, d)));
        let own = inline.iter().map(|d| (1_000_000, usize::MAX, d));
        for (weight, order, (property, value)) in sheet.chain(own) {
            let important = value.ends_with("!important");
            let value = value.trim_end_matches("!important").trim();
            let rank = (important, weight, order);
            let property = match property.as_str() {
                "background-color" => "background",
                p => p,
            };
            if won.get(property).is_none_or(|(r, _)| *r <= rank) {
                won.insert(property, (rank, value));
            }
        }
        // This element's own variables may name each other, whatever order they come in.
        let own: Vec<_> = won
            .keys()
            .filter(|p| p.starts_with("--"))
            .copied()
            .collect();
        for property in &own {
            look.vars
                .insert(property.to_string(), won[property].1.to_string());
        }
        for property in &own {
            let value = resolve(won[property].1, &look.vars);
            look.vars.insert(property.to_string(), value);
        }
        let set = |p: &str| won.get(p).map(|(_, v)| resolve(v, &look.vars));
        let (text, fill, opacity) = (set("color"), set("background"), set("opacity"));
        if let Some(text) = text.filter(|t| t != "inherit" && t != "currentColor") {
            look.colour = colour(&text).unwrap_or_else(|| panic!("unknown colour: {text}"));
        }
        let under = look.behind;
        if let Some(c) = fill.as_deref().and_then(colour) {
            look.behind = over(c, look.behind);
        }
        if let Some(o) = opacity.and_then(|o| o.parse::<f64>().ok()) {
            // 0 is something waiting to be shown, not faint text.
            if o > 0.0 && o < 1.0 {
                look.through = under;
                look.opacity *= o;
            }
        }
        look.disabled |= node.attrs.contains_key("disabled");
        let in_drawing =
            std::iter::successors(Some(at), |&i| nodes[i].parent).any(|i| nodes[i].tag == "svg");
        if !node.words.is_empty() && !look.disabled && !in_drawing {
            let seen = |c: Rgba| over([c[0], c[1], c[2], look.opacity], look.through);
            let ink = seen(over(look.colour, look.behind));
            let ratio = contrast_ratio(&hex(ink), &hex(seen(look.behind))).unwrap();
            let name = format!(
                "{}.{} {} on {}",
                node.tag,
                node.attrs.get("class").map_or("", String::as_str),
                hex(ink),
                hex(seen(look.behind))
            );
            out.push((name, node.words.clone(), ratio));
        }
        looks.push(look);
    }
    out
}

#[test]
fn every_text_on_every_screen_can_be_read() {
    let owner = Owner::new();
    owner.set();
    let rules = rules();
    let layouts: Vec<_> = TimelineLayout::ALL.into_iter().map(Some).collect();
    let mut failed = Vec::new();
    let mut checked = 0;
    for (brand, theme) in brands() {
        // Every timeline style, then the showcase in every one of its styles.
        let showcases = ShowcaseStyle::ALL
            .into_iter()
            .chain([ShowcaseStyle::Wheel])
            .map(|s| (None, s));
        let timelines = layouts.iter().map(|l| (*l, ShowcaseStyle::Grid));
        let kinds = [ShowKind::CaseStudies, ShowKind::Feedback, ShowKind::Welcome]
            .map(|k| (None, ShowcaseStyle::Grid, k));
        let all = timelines
            .chain(showcases)
            .map(|(l, s)| (l, s, ShowKind::Products));
        for (layout, style, kind) in all.chain(kinds) {
            for colours in [
                ItemColors::Single,
                ItemColors::Palette,
                ItemColors::Accent,
                ItemColors::Tints,
            ] {
                let mut frame = frame(&theme, layout, colours);
                frame.showcase.style = style;
                frame.showcase.kind = kind;
                // The three welcome designs, spread over the colour settings.
                frame.welcome.design = match colours {
                    ItemColors::Single => WelcomeDesign::Spotlight,
                    ItemColors::Palette => WelcomeDesign::Split,
                    _ => WelcomeDesign::Together,
                };
                for (screen, html) in screens(&frame) {
                    let found = contrasts(&html, &rules);
                    // The wall has no details screen.
                    if matches!(kind, ShowKind::Feedback | ShowKind::Welcome) && screen == "detail"
                    {
                        continue;
                    }
                    let title = if screen == "welcome" {
                        "Touch here"
                    } else {
                        "Title 0"
                    };
                    assert!(
                        found.iter().any(|(_, words, _)| words == title),
                        "{screen} of {layout:?} was not drawn: {html}"
                    );
                    checked += found.len();
                    for (element, words, ratio) in found {
                        // The editor's grey hints for what is still empty; screens leave them out.
                        if ratio < 4.5 && !element.contains("wl-hint") {
                            failed.push(format!(
                                "{brand} · {layout:?} {style:?} · {colours:?} · {screen}: \"{words}\" {element} = {ratio:.2}"
                            ));
                        }
                    }
                }
            }
        }
    }
    println!("{checked} pieces of text checked");
    assert!(
        failed.is_empty(),
        "{} of {checked} pieces of text are below 4.5:1\n{}",
        failed.len(),
        failed.join("\n")
    );
}

/// The accent is kept for years and step labels wherever it can be read.
#[test]
fn the_accent_marks_labels_only_where_it_reads() {
    let owner = Owner::new();
    owner.set();
    let rules = rules();
    let (_, white_tusker) = &brands()[0];
    let labels = |layout| {
        let frame = frame(white_tusker, Some(layout), ItemColors::Single);
        let [(_, main), _, _] = screens(&frame);
        contrasts(&main, &rules)
            .into_iter()
            .filter(|(_, words, _)| words == "2001")
            .map(|(element, _, _)| element)
            .collect::<Vec<_>>()
    };
    // On the white page the red reads (4.6:1); on the faint card of the Cards style it does not.
    let on_page = labels(TimelineLayout::Chain);
    assert!(
        on_page.iter().any(|e| e.ends_with("#e31d3e on #ffffff")),
        "{on_page:?}"
    );
    let on_card = labels(TimelineLayout::Cards);
    assert!(
        on_card.iter().all(|e| !e.contains("#e31d3e on")),
        "{on_card:?}"
    );
}

/// The drawn screens above are not all there is (maps, attachments, editing). So no style sheet may
/// name a text colour of its own: it inherits, or takes the one that goes with a background.
#[test]
fn every_text_colour_comes_from_its_background() {
    // Fixed pairs: white on the dark of the welcome pictures, video controls,
    // the swipe hint and the editor's toolbar.
    const ON_DARK: [&str; 8] = [
        // The editor's slide arrows, on their own 60% black.
        ".idle-turn",
        // Over its own 62% black shade.
        ".stage .wl-spot",
        ".idle-words",
        ".idle.pictures .idle-prompt",
        ".pan-hint",
        ".tl2-toolbar button",
        ".vid-",
        ".stage .dz-arrow",
    ];
    let mut wrong = Vec::new();
    for (selector, body) in SHEETS
        .iter()
        .copied()
        .chain([crate::design::CSS])
        .flat_map(blocks)
    {
        for (property, value) in declarations(&body) {
            if property != "color" {
                continue;
            }
            let value = value.trim_end_matches("!important").trim();
            let paired = value == "inherit"
                || value.starts_with("var(--on-")
                || value.starts_with("var(--tag-text")
                || value == "var(--label)";
            let on_dark = value == "#fff" && ON_DARK.iter().any(|s| selector.starts_with(s));
            if !paired && !on_dark {
                wrong.push(format!("{selector} {{ color: {value} }}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
