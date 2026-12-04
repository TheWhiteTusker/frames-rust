//! The built-in templates. They exist only here, never as database rows: White Tusker content from
//! `templates/white-tusker.json` (one per timeline style, three showcases) and a plain, empty
//! timeline and showcase. Their ids are fixed, so a link or a "Use template" keeps meaning the same
//! template.
//!
//! Pictures are named by their source URL in the JSON. The caller says which media each URL was
//! imported as (`cargo run -p frames-api -- seed-media`); a picture that was never imported leaves
//! its slot empty. Text still to be supplied is marked `NEEDS_INPUT` in the JSON and never reaches a
//! template.

use crate::{
    Attachment, Detail, Filter, InteractiveFrame, MainType, MainView, Marker, MediaId, MediaRef,
    ShowcaseItem, Theme, TimelineEvent, TimelineLayout,
};
use serde_json::Value;
use uuid::Uuid;

const CONTENT: &str = include_str!("../templates/white-tusker.json");
const MISSING: &str = "NEEDS_INPUT";

#[derive(Debug, Clone)]
pub struct BuiltinTemplate {
    pub id: Uuid,
    pub name: String,
    pub main_type: MainType,
    /// An empty starting point, with no sample content.
    pub plain: bool,
    pub content: InteractiveFrame,
}

/// Which media a source URL was imported as.
pub type MediaLookup<'a> = &'a dyn Fn(&str) -> Option<MediaId>;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(0xb17e_0000_0000_4000_8000_0000_0000_0000 + n)
}

/// A stable id for the `ix`th item (or filter) of template `n`.
fn part_id(n: u128, ix: usize) -> Uuid {
    id((n << 32) + 1 + ix as u128)
}

fn content() -> Value {
    serde_json::from_str(CONTENT).expect("white-tusker.json is checked by the tests")
}

/// A string field; empty if absent or still to be supplied.
fn text(v: &Value, key: &str) -> String {
    v[key]
        .as_str()
        .filter(|s| !s.contains(MISSING))
        .unwrap_or_default()
        .to_string()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

fn by_id<'a>(all: &'a Value, group: &str, wanted: &str) -> &'a Value {
    list(all, group)
        .iter()
        .find(|t| t["id"] == wanted)
        .unwrap_or(&Value::Null)
}

fn url(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.starts_with("https://"))
}

fn picture(id: MediaId) -> MediaRef {
    MediaRef {
        id,
        headline: String::new(),
        caption: String::new(),
        voice_over: None,
        map: None,
    }
}

/// The pictures for the given URLs, in order, without the ones that were never imported.
fn pictures<'a>(urls: impl Iterator<Item = &'a Value>, media: MediaLookup) -> Vec<MediaRef> {
    urls.filter_map(url)
        .filter_map(media)
        .map(picture)
        .collect()
}

/// "Our journey" is used only once every item has a numeric year.
fn journey_complete(journey: &Value) -> bool {
    let items = list(journey, "items");
    !items.is_empty() && items.iter().all(|i| i["year"].as_i64().is_some())
}

/// The timeline content a style shows, following `template_mapping`.
fn timeline_for(all: &Value, style: TimelineLayout) -> &Value {
    let wants_journey = all["template_mapping"]["timeline"][style.label()]
        .as_str()
        .is_some_and(|m| m.starts_with("our-journey"));
    let journey = by_id(all, "timelines", "our-journey");
    if wants_journey && journey_complete(journey) {
        journey
    } else {
        by_id(all, "timelines", "how-we-work")
    }
}

fn welcome(all: &Value, frame: &mut InteractiveFrame, media: MediaLookup) {
    let loop_ = &all["welcome_loop"];
    frame.idle.prompt = text(loop_, "prompt");
    frame.idle.slides = list(loop_, "slides")
        .iter()
        .filter_map(|s| {
            Some(MediaRef {
                id: media(url(&s["media"])?)?,
                headline: text(s, "headline"),
                caption: text(s, "body"),
                voice_over: None,
                map: None,
            })
        })
        .collect();
}

fn events(n: u128, timeline: &Value, media: MediaLookup) -> Vec<TimelineEvent> {
    let mut items: Vec<&Value> = list(timeline, "items").iter().collect();
    items.sort_by_key(|i| i["sort"].as_i64().or_else(|| i["year"].as_i64()));
    items
        .into_iter()
        .enumerate()
        .map(|(ix, i)| TimelineEvent {
            id: part_id(n, ix),
            // Step timelines have no years: the step number orders them and the label is shown.
            year: i["year"]
                .as_i64()
                .or_else(|| i["sort"].as_i64())
                .and_then(|y| i32::try_from(y).ok())
                .unwrap_or_default(),
            date_label: text(i, "date_label"),
            custom_label: false,
            filter: None,
            marker: i["marker_icon"]
                .as_str()
                .map_or(Marker::Year, |icon| Marker::Icon(icon.to_string())),
            text: text(i, "text"),
            colour: Some(ix as u32),
            detail: Detail {
                title: text(i, "title"),
                body: text(i, "body"),
                media: pictures(list(i, "media").iter(), media),
                ..Detail::default()
            },
        })
        .collect()
}

fn showcase(
    n: u128,
    source: &Value,
    theme: &Theme,
    media: MediaLookup,
) -> (Vec<Filter>, Vec<ShowcaseItem>) {
    let labels: Vec<&str> = list(source, "filters")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    // Filter colours come from the theme, like a timeline's item colours.
    let filters: Vec<Filter> = labels
        .iter()
        .zip(theme.sequence(labels.len()))
        .enumerate()
        .map(|(ix, (label, color))| Filter {
            id: part_id(n, 1000 + ix),
            label: (*label).to_string(),
            color,
        })
        .collect();
    let items = list(source, "items")
        .iter()
        .enumerate()
        .map(|(ix, i)| {
            // A client's logo is its card picture; a project has a photo.
            let logo = url(&i["logo"]);
            let cover = logo.or_else(|| url(&i["cover"]));
            let first = if logo.is_some() {
                &i["logo"]
            } else {
                &i["cover"]
            };
            let gallery = pictures(std::iter::once(first).chain(list(i, "media")), media);
            // A film still to be supplied leaves an empty video slot, which screens don't show.
            let attachments = if i["video"].is_null() {
                Vec::new()
            } else {
                vec![Attachment::Video {
                    chapters: Vec::new(),
                    auto_advance: false,
                }]
            };
            ShowcaseItem {
                id: part_id(n, ix),
                cover: cover.and_then(media),
                filter: i["filter"]
                    .as_str()
                    .and_then(|f| filters.iter().find(|x| x.label == f))
                    .map(|f| f.id),
                detail: Detail {
                    title: text(i, "title"),
                    subtitle: text(i, "subtitle"),
                    body: text(i, "body"),
                    media: gallery,
                    attachments,
                    layer: Vec::new(),
                },
            }
        })
        .collect();
    (filters, items)
}

fn build(all: &Value, theme: &Theme, media: MediaLookup) -> Vec<BuiltinTemplate> {
    let blank = |main_type| InteractiveFrame::new(main_type, 1920, 1080, theme.clone());
    let template = |n, name: String, plain, content: InteractiveFrame| BuiltinTemplate {
        id: id(n),
        name,
        main_type: content.main_type(),
        plain,
        content,
    };
    let mut out = vec![template(
        101,
        "Plain timeline".into(),
        true,
        blank(MainType::Timeline),
    )];

    for (n, style) in (1u128..).zip(TimelineLayout::ALL) {
        let source = timeline_for(all, style);
        let mut frame = blank(MainType::Timeline);
        frame.heading = text(source, "title");
        frame.subtitle = text(source, "subtitle");
        welcome(all, &mut frame, media);
        if let MainView::Timeline {
            layout,
            events: list,
            ..
        } = &mut frame.main
        {
            *layout = style;
            *list = events(n, source, media);
        }
        let name = format!("{} · {}", style.label(), text(source, "title"));
        out.push(template(n, name, false, frame));
    }

    out.push(template(
        100,
        "Plain showcase".into(),
        true,
        blank(MainType::Showcase),
    ));
    let wanted = list(&all["template_mapping"], "showcase");
    for (n, key) in (102u128..).zip(wanted.iter().filter_map(Value::as_str)) {
        let source = by_id(all, "showcases", key);
        let mut frame = blank(MainType::Showcase);
        frame.heading = text(source, "title");
        frame.subtitle = text(source, "subtitle");
        welcome(all, &mut frame, media);
        let (filters, items) = showcase(n, source, theme, media);
        frame.extras.video = items.iter().any(|i| !i.detail.attachments.is_empty());
        frame.main = MainView::Showcase { filters, items };
        let name = format!("Showcase · {}", text(source, "title"));
        out.push(template(n, name, false, frame));
    }
    out
}

/// Every built-in template in the given look, in the order they are listed.
pub fn builtin_templates(theme: &Theme, media: MediaLookup) -> Vec<BuiltinTemplate> {
    build(&content(), theme, media)
}

/// The White Tusker logo's source URL.
pub fn template_logo_url() -> String {
    text(&content()["media_import"], "logo")
}

/// Every picture the content names, once each: what `seed-media` downloads.
pub fn template_media_urls() -> Vec<String> {
    fn walk(v: &Value, key: &str, out: &mut Vec<String>) {
        match v {
            Value::String(s)
                if matches!(key, "logo" | "og_image" | "media" | "cover")
                    && s.starts_with("https://")
                    && !out.contains(s) =>
            {
                out.push(s.clone());
            }
            Value::Array(items) => items.iter().for_each(|x| walk(x, key, out)),
            Value::Object(map) => map.iter().for_each(|(k, x)| walk(x, k, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(&content(), "", &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ICON_IDS;

    /// A media id made from the URL, standing in for an import.
    fn fake(url: &str) -> Option<MediaId> {
        let n = url.bytes().fold(0xcbf2_9ce4_8422_2325u128, |h, b| {
            (h ^ u128::from(b)).wrapping_mul(0x100_0000_01b3)
        });
        Some(Uuid::from_u128(n))
    }

    fn all() -> Vec<BuiltinTemplate> {
        builtin_templates(&Theme::default(), &fake)
    }

    fn named<'a>(list: &'a [BuiltinTemplate], name: &str) -> &'a InteractiveFrame {
        &list
            .iter()
            .find(|t| t.name == name)
            .unwrap_or_else(|| panic!("no template {name}"))
            .content
    }

    #[test]
    fn two_plain_nine_timelines_and_three_showcases_with_stable_ids() {
        let (a, b) = (all(), all());
        let names: Vec<&str> = a.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Plain timeline",
                "Cards · How we work",
                "Chain · How we work",
                "Tab cards · How we work",
                "Road · How we work",
                "Pins · How we work",
                "Journey · How we work",
                "Honeycomb · How we work",
                "Branches · How we work",
                "Wave · How we work",
                "Plain showcase",
                "Showcase · What we do",
                "Showcase · Selected work",
                "Showcase · Our clients",
            ]
        );
        assert!(a.iter().zip(&b).all(|(x, y)| x.id == y.id));
        let mut ids: Vec<_> = a.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), a.len());
        assert!(a.iter().all(|t| t.content.main_type() == t.main_type));
        assert_eq!(a.iter().filter(|t| t.plain).count(), 2);
    }

    #[test]
    fn nothing_still_to_be_supplied_reaches_a_template() {
        assert!(CONTENT.contains(MISSING), "the check below checks nothing");
        let missing: &MediaLookup = &(&fake as MediaLookup);
        for media in [*missing, &|_: &str| None] {
            for t in builtin_templates(&Theme::default(), media) {
                let json = serde_json::to_string(&t.content).unwrap();
                assert!(!json.contains(MISSING), "{}: {json}", t.name);
                assert!(!t.name.contains(MISSING));
            }
        }
        assert!(template_media_urls().iter().all(|u| !u.contains(MISSING)));
    }

    #[test]
    fn our_journey_is_used_once_every_year_is_a_number() {
        let mut raw = content();
        let ix = list(&raw, "timelines")
            .iter()
            .position(|t| t["id"] == "our-journey")
            .unwrap();
        for (n, item) in raw["timelines"][ix]["items"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            item["year"] = Value::from(2021 + n);
        }
        let built = build(&raw, &Theme::default(), &fake);
        for style in ["Cards", "Road", "Journey", "Wave"] {
            let frame = named(&built, &format!("{style} · Our journey"));
            let MainView::Timeline { events, .. } = &frame.main else {
                panic!("not a timeline")
            };
            assert_eq!(events[0].year, 2021);
            assert_eq!(events[0].date_label, "");
            assert_eq!(events[0].marker, Marker::Year);
        }
        named(&built, "Chain · How we work");
    }

    #[test]
    fn how_we_work_has_steps_icons_and_pictures() {
        let built = all();
        let frame = named(&built, "Chain · How we work");
        assert_eq!(frame.heading, "How we work");
        assert_eq!(frame.subtitle, "From brief to a space people remember");
        assert_eq!(frame.idle.slides.len(), 3);
        assert_eq!(frame.idle.slides[0].headline, "Every brand has a story.");
        assert_eq!(frame.idle.prompt, "Touch to explore");
        let MainView::Timeline { events, .. } = &frame.main else {
            panic!("not a timeline")
        };
        let labels: Vec<&str> = events.iter().map(|e| e.date_label.as_str()).collect();
        assert_eq!(
            labels,
            ["Step 1", "Step 2", "Step 3", "Step 4", "Step 5", "Step 6"]
        );
        for e in events {
            let Marker::Icon(icon) = &e.marker else {
                panic!("no icon")
            };
            assert!(ICON_IDS.contains(&icon.as_str()), "unknown icon {icon}");
            assert_eq!(e.detail.media.len(), 1);
        }
    }

    #[test]
    fn showcases_have_filters_galleries_logos_and_an_empty_video_slot() {
        let built = all();
        let MainView::Showcase { filters, items } = &named(&built, "Showcase · Selected work").main
        else {
            panic!("not a showcase")
        };
        assert_eq!(filters.len(), 4);
        assert!(items.iter().all(|i| i.filter.is_some()));
        assert_eq!(items[0].detail.media.len(), 4);
        assert_eq!(Some(items[0].detail.media[0].id), items[0].cover);
        let film = items
            .iter()
            .find(|i| i.detail.title == "Anamorphic story build")
            .unwrap();
        assert!(matches!(
            film.detail.attachments.as_slice(),
            [Attachment::Video { chapters, .. }] if chapters.is_empty()
        ));

        let MainView::Showcase { items, .. } = &named(&built, "Showcase · Our clients").main
        else {
            panic!("not a showcase")
        };
        assert_eq!(items.len(), 22);
        assert!(items.iter().all(|i| i.cover.is_some()));
    }

    #[test]
    fn pictures_that_were_not_imported_leave_empty_slots() {
        for t in builtin_templates(&Theme::default(), &|_| None) {
            assert!(t.content.idle.slides.is_empty());
            let json = serde_json::to_string(&t.content).unwrap();
            assert!(!json.contains("https://"), "{}", t.name);
        }
        assert!(template_media_urls().contains(&template_logo_url()));
        let urls = template_media_urls();
        assert_eq!(urls.iter().filter(|u| u.ends_with(".svg")).count(), 22);
        assert!(urls.len() >= 59, "{}", urls.len());
    }
}
