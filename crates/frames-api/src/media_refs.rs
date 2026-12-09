//! The one place that knows where a media id can be referenced from.
//!
//! Use [`referenced`] (or [`missing`]) in every delete or migration that removes media, and add new
//! places a media id can live here, so nothing else has to be kept in step.
//!
//! Frame, template and theme content is free-form JSON, so references are found by shape: a UUID
//! under a media-ish key (see [`MEDIA_KEYS`]), the `id` of an entry in a `slides`, `media` or
//! `attachments` list, or a `/media/<id>` or `/api/media/<id>` URL. The test below builds one of
//! every type in frames-core that holds a media id, so a new field has to be added here.

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

/// Keys whose string value is a media id.
const MEDIA_KEYS: &[&str] = &[
    "media",
    "cover",
    "image",
    "logo",
    "thumbnail",
    "poster",
    "video",
    "voice_over",
    "background_media",
    "background",
    "client_logo",
    "photo",
];
/// Lists whose entries are `{ "id": <media id>, ... }`.
/// ("pictures": touchpoints saved before their slides were called "media".)
const MEDIA_LISTS: &[&str] = &["slides", "media", "attachments", "pictures"];

/// One reference from a record to a media id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaRef {
    /// Which column holds it, e.g. `frames.theme_snapshot`.
    pub source: &'static str,
    pub owner: Uuid,
    pub media_id: Uuid,
    /// The owner is a soft-deleted frame, which nobody can see or open.
    pub deleted: bool,
}

/// Every media id mentioned in a JSON document.
pub fn in_json(doc: &Value) -> Vec<Uuid> {
    let mut out = Vec::new();
    walk(doc, "", "", &mut out);
    out
}

fn walk(v: &Value, key: &str, list: &str, out: &mut Vec<Uuid>) {
    match v {
        Value::String(s) => {
            if MEDIA_KEYS.contains(&key) || (key == "id" && MEDIA_LISTS.contains(&list)) {
                if let Ok(id) = Uuid::parse_str(s) {
                    out.push(id);
                }
            }
            urls(s, out);
        }
        Value::Array(items) => items.iter().for_each(|x| walk(x, key, list, out)),
        Value::Object(map) => {
            // A deck's "slides" are slides, not the welcome loop's pictures: their ids are their own.
            let list = if map.contains_key("elements") {
                ""
            } else {
                key
            };
            map.iter().for_each(|(k, x)| walk(x, k, list, out))
        }
        _ => {}
    }
}

/// `/media/<id>` and `/api/media/<id>` inside any string (links, CSS, markup).
fn urls(s: &str, out: &mut Vec<Uuid>) {
    let mut rest = s;
    while let Some(i) = rest.find("/media/") {
        rest = &rest[i + "/media/".len()..];
        if let Some(id) = rest.get(..36).and_then(|t| Uuid::parse_str(t).ok()) {
            out.push(id);
        }
    }
}

/// Every media reference held by any frame (soft-deleted ones are marked), template, brand, theme or
/// company.
pub async fn referenced(pool: &PgPool) -> sqlx::Result<Vec<MediaRef>> {
    let mut refs = Vec::new();
    let deleted: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM frames WHERE deleted_at IS NOT NULL")
            .fetch_all(pool)
            .await?;
    let mut push = |source: &'static str, owner: Uuid, ids: Vec<Uuid>| {
        let gone = source.starts_with("frames.") && deleted.contains(&owner);
        refs.extend(ids.into_iter().map(|media_id| MediaRef {
            source,
            owner,
            media_id,
            deleted: gone,
        }));
    };

    let rows: Vec<(Uuid, Option<Uuid>, Value, Option<Value>)> =
        sqlx::query_as("SELECT id, thumbnail_media_id, content, theme_snapshot FROM frames")
            .fetch_all(pool)
            .await?;
    for (id, thumb, content, snapshot) in rows {
        push("frames.thumbnail_media_id", id, thumb.into_iter().collect());
        push("frames.content", id, in_json(&content));
        push(
            "frames.theme_snapshot",
            id,
            snapshot.map(|s| in_json(&s)).unwrap_or_default(),
        );
    }
    let rows: Vec<(Uuid, Option<Uuid>, Value)> =
        sqlx::query_as("SELECT id, preview_media_id, content FROM templates")
            .fetch_all(pool)
            .await?;
    for (id, preview, content) in rows {
        push(
            "templates.preview_media_id",
            id,
            preview.into_iter().collect(),
        );
        push("templates.content", id, in_json(&content));
    }
    let rows: Vec<(Uuid, Value)> = sqlx::query_as("SELECT id, logos FROM brands")
        .fetch_all(pool)
        .await?;
    for (id, logos) in rows {
        push("brands.logos", id, in_json(&logos));
    }
    let rows: Vec<(Uuid, Value)> = sqlx::query_as("SELECT id, tokens FROM brand_themes")
        .fetch_all(pool)
        .await?;
    for (id, tokens) in rows {
        push("brand_themes.tokens", id, in_json(&tokens));
    }
    let rows: Vec<(Uuid, Uuid)> =
        sqlx::query_as("SELECT id, logo_media_id FROM companies WHERE logo_media_id IS NOT NULL")
            .fetch_all(pool)
            .await?;
    for (id, media) in rows {
        push("companies.logo_media_id", id, vec![media]);
    }
    // Built-in templates are code, not rows: they use the pictures imported from their addresses.
    let wanted = frames_core::template_media_urls();
    let rows: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM media WHERE source_urls && $1")
        .bind(&wanted)
        .fetch_all(pool)
        .await?;
    for id in rows {
        push("templates.builtin", id, vec![id]);
    }
    Ok(refs)
}

/// References to media that no longer exists. Should always be empty. Soft-deleted frames don't
/// count: their pictures may be deleted.
pub async fn missing(pool: &PgPool) -> sqlx::Result<Vec<MediaRef>> {
    let live: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM media")
        .fetch_all(pool)
        .await?;
    Ok(referenced(pool)
        .await?
        .into_iter()
        .filter(|r| !r.deleted && !live.contains(&r.media_id))
        .collect())
}

/// Deletes media nothing uses that is more than a day old (newer files may still be on their way
/// into a frame), and returns what went. Pictures of soft-deleted frames count as used, and so does
/// any file whose id appears anywhere in stored content, whether or not [`referenced`] knows the
/// field: this runs by itself, so it errs towards keeping.
pub async fn sweep(pool: &PgPool) -> sqlx::Result<Vec<(Uuid, String)>> {
    let used: Vec<Uuid> = referenced(pool)
        .await?
        .into_iter()
        .map(|r| r.media_id)
        .collect();
    sqlx::query_as(
        "WITH stored AS (              SELECT content::text || coalesce(theme_snapshot::text, '') AS t FROM frames              UNION ALL SELECT content::text FROM templates              UNION ALL SELECT logos::text FROM brands              UNION ALL SELECT tokens::text FROM brand_themes          )          DELETE FROM media m          WHERE m.created_at < now() - interval '24 hours'            AND NOT (m.id = ANY($1))            AND NOT EXISTS (SELECT 1 FROM stored WHERE strpos(stored.t, m.id::text) > 0)          RETURNING m.id, m.filename",
    )
    .bind(&used)
    .fetch_all(pool)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_ids_by_shape_and_ignores_other_uuids() {
        let (a, b, c, d, other) = (
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
            Uuid::new_v4(),
        );
        let doc = json!({
            "theme": { "logo": a.to_string() },
            "idle": { "slides": [{ "id": b.to_string(), "caption": "" }] },
            "welcome": { "client_logo": a.to_string(), "background": b.to_string() },
            "main": { "items": [{
                "id": other.to_string(),
                "cover": c.to_string(),
                "detail": { "media": [{ "id": d.to_string() }] },
            }]},
            "css": format!("background:url(/api/media/{a})"),
        });
        let mut found = in_json(&doc);
        found.sort();
        found.dedup();
        let mut want = vec![a, b, c, d];
        want.sort();
        assert_eq!(found, want);
    }

    #[test]
    fn finds_the_media_of_a_deck_and_not_its_own_ids() {
        let mut ids: Vec<Uuid> = (0..4).map(|_| Uuid::new_v4()).collect();
        let [cover, back, sound, picture] = ids[..] else {
            unreachable!()
        };
        let doc = json!({ "slides": [{
            "id": Uuid::new_v4().to_string(),
            "background": back,
            "elements": [
                { "id": Uuid::new_v4(), "kind": { "kind": "block", "cards": [
                    { "id": Uuid::new_v4(), "cover": cover },
                ]}},
                { "id": Uuid::new_v4(), "kind": { "kind": "slider", "media": [
                    { "id": picture, "voice_over": sound },
                ]}},
            ],
        }]});
        let mut found = in_json(&doc);
        found.sort();
        ids.sort();
        assert_eq!(found, ids);
    }

    #[test]
    fn finds_the_media_of_slides_saved_inside_a_frame() {
        let id = Uuid::new_v4();
        let doc = serde_json::json!({
            "main": { "events": [] },
            "deck": { "slides": [ { "id": Uuid::new_v4(), "background": id, "elements": [] } ] }
        });
        assert_eq!(in_json(&doc), vec![id]);
    }

    #[test]
    fn finds_every_media_field_of_the_core_types() {
        use frames_core::*;

        let mut ids = Vec::new();
        let mut id = || {
            ids.push(Uuid::new_v4());
            ids[ids.len() - 1]
        };
        let media = |id| frames_core::MediaRef {
            id,
            headline: String::new(),
            caption: String::new(),
            voice_over: None,
            title: String::new(),
            rotate: 0,
            map: None,
        };
        let detail = Detail {
            media: vec![
                media(id()),
                frames_core::MediaRef {
                    voice_over: Some(id()),
                    map: Some(MapView {
                        photo: Some(id()),
                        more: vec![MapPin {
                            photo: Some(id()),
                            ..MapPin::default()
                        }],
                        ..MapView::default()
                    }),
                    ..media(id())
                },
            ],
            attachments: vec![
                Attachment::Map {
                    image: Some(id()),
                    mode: MapMode::default(),
                    pins: Vec::new(),
                    regions: Vec::new(),
                },
                Attachment::Video {
                    chapters: vec![Chapter {
                        title: String::new(),
                        video: id(),
                        voice_over: Some(id()),
                        transcript: String::new(),
                    }],
                    auto_advance: false,
                    title: String::new(),
                    description: String::new(),
                },
                Attachment::Touchpoints {
                    image: Some(id()),
                    points: Vec::new(),
                    title: String::new(),
                    description: String::new(),
                },
            ],
            ..Detail::default()
        };
        let picture = |id| LayerItem::new(LayerKind::Image { media: Some(id) });
        let popup = LayerItem::new(LayerKind::Touch(Box::new(Touch {
            media: vec![
                TouchMedia {
                    id: id(),
                    ..TouchMedia::default()
                },
                TouchMedia {
                    id: id(),
                    map: Some(MapView {
                        photo: Some(id()),
                        ..MapView::default()
                    }),
                    ..TouchMedia::default()
                },
            ],
            ..Touch::default()
        })));
        let detail = Detail {
            layer: vec![picture(id()), popup],
            ..detail
        };
        let item = ShowcaseItem {
            text: String::new(),
            picture_focus: Default::default(),
            cover_rotate: 0,
            more_filters: Vec::new(),
            id: Uuid::new_v4(),
            cover: Some(id()),
            filter: None,
            detail,
        };
        let idle = IdleLoop {
            slides: vec![media(id())],
            layer: vec![picture(id())],
            ..IdleLoop::default()
        };
        let theme = Theme {
            logo: Some(id()),
            ..Theme::default()
        };
        let mut page = Page::new("p");
        page.background_media = Some(id());
        page.elements = vec![
            Element::new(ElementKind::Image {
                media: Some(id()),
                radius: 0,
                round: false,
                fill_frame: false,
            }),
            Element::new(ElementKind::Video {
                media: Some(id()),
                looped: true,
            }),
        ];
        let logo = Logo {
            name: "Light".into(),
            media: id(),
        };
        let marker = Marker::Image(id());

        // The main screen's free-hand pictures, as a frame saves them.
        let layer = vec![picture(id())];

        let doc = json!({
            "layer": layer, "item": item, "idle": idle, "theme": theme, "page": page,
            "logos": [logo], "marker": marker,
        });
        let found = in_json(&doc);
        let missed: Vec<_> = ids.iter().filter(|i| !found.contains(i)).collect();
        assert!(missed.is_empty(), "not found: {missed:?} in {doc:#}");
        assert_eq!(found.len(), ids.len(), "{doc:#}");
    }
}
