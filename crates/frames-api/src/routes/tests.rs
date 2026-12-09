//! API tests. Each one gets its own throw-away database (sqlx::test), migrated from /migrations,
//! so they need the local Postgres running (docker start frames-rust-db-1). See `test_db.rs`.

use super::{api, AppState};
use crate::geo::{Geocoder, Place, TileSource};
use crate::services::{LogPublisher, MockScreenProvider};
use axum::{
    body::{to_bytes, Body},
    http::{Method, Request, StatusCode},
    Router,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::Arc;
use tower::ServiceExt;

fn app(pool: PgPool) -> Router {
    api(AppState {
        pool: pool.clone(),
        screens: Arc::new(MockScreenProvider::from_file("does-not-exist.toml")),
        publisher: Arc::new(LogPublisher { pool }),
        geocoder: Arc::new(FakeGeocoder::default()),
        tiles: Arc::new(TileSource::new(Default::default(), Vec::new()).unwrap()),
    })
}

async fn call(app: &Router, method: Method, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(v) => {
            req = req.header("content-type", "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let resp = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

async fn create(app: &Router, name: &str, kind: &str, main: Option<&str>, w: u32, h: u32) -> Value {
    let (status, frame) = call(
        app,
        Method::POST,
        "/api/frames",
        Some(json!({ "name": name, "kind": kind, "main_type": main, "width": w, "height": h })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    frame
}

fn names(list: &Value) -> Vec<String> {
    let mut v: Vec<String> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_string())
        .collect();
    v.sort();
    v
}

#[sqlx::test(migrations = "../../migrations")]
async fn list_filters_by_type_shape_and_name(pool: PgPool) {
    let app = app(pool);
    create(&app, "Alpha", "interactive", Some("timeline"), 1920, 1080).await;
    create(&app, "Beta", "design", None, 1080, 1080).await;
    create(
        &app,
        "Gamma 50%",
        "interactive",
        Some("showcase"),
        1080,
        1920,
    )
    .await;

    let (status, all) = call(&app, Method::GET, "/api/frames", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(names(&all), ["Alpha", "Beta", "Gamma 50%"]);

    let by = |q: &'static str| {
        let app = app.clone();
        async move { call(&app, Method::GET, &format!("/api/frames?{q}"), None).await }
    };
    assert_eq!(names(&by("kind=design").await.1), ["Beta"]);
    assert_eq!(
        names(&by("kind=interactive").await.1),
        ["Alpha", "Gamma 50%"]
    );
    assert_eq!(names(&by("shape=landscape").await.1), ["Alpha"]);
    assert_eq!(names(&by("shape=portrait").await.1), ["Gamma 50%"]);
    assert_eq!(names(&by("shape=square").await.1), ["Beta"]);
    assert_eq!(
        names(&by("kind=interactive&shape=portrait").await.1),
        ["Gamma 50%"]
    );
    assert!(by("kind=design&shape=landscape")
        .await
        .1
        .as_array()
        .unwrap()
        .is_empty());

    // Name search ignores case and treats % literally.
    assert_eq!(names(&by("q=ALP").await.1), ["Alpha"]);
    assert_eq!(names(&by("q=50%25").await.1), ["Gamma 50%"]);
    assert_eq!(names(&by("q=%25").await.1), ["Gamma 50%"]);
    assert!(by("q=nothing").await.1.as_array().unwrap().is_empty());

    // Blank filters mean "no filter"; bad values are rejected.
    assert_eq!(by("kind=&shape=&q=").await.1.as_array().unwrap().len(), 3);
    assert_eq!(by("kind=poster").await.0, StatusCode::BAD_REQUEST);
    assert_eq!(by("shape=wide").await.0, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrations = "../../migrations")]
async fn list_returns_a_light_preview(pool: PgPool) {
    let app = app(pool);
    let frame = create(&app, "Big", "interactive", Some("timeline"), 1920, 1080).await;

    // 20 events, each with a long body, three pictures and an attachment.
    let media =
        |n: u32| json!({ "id": format!("00000000-0000-0000-0000-{n:012}"), "caption": "c" });
    let events: Vec<Value> = (0..20u32)
        .map(|i| {
            json!({
                "id": format!("10000000-0000-0000-0000-{i:012}"),
                "year": 2000 + i,
                "detail": {
                    "title": format!("Event {i}"),
                    "subtitle": "sub",
                    "body": "x".repeat(5000),
                    "media": [media(1), media(2), media(3)],
                    "attachments": [{ "kind": "video", "chapters": [], "auto_advance": false }],
                }
            })
        })
        .collect();
    let mut content = frame["content"].clone();
    content["main"] = json!({ "kind": "timeline", "filters": [], "events": events });
    content["idle"] = json!({ "slides": [media(1), media(2)], "prompt": "Hi", "timeout_secs": 30 });
    let id = frame["id"].as_str().unwrap();
    let (status, _) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{id}"),
        Some(json!({ "content": content })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (_, list) = call(&app, Method::GET, "/api/frames", None).await;
    let preview = &list[0]["preview"];
    assert!(
        list[0].get("content").is_none(),
        "list must not return full content"
    );
    assert_eq!(preview["main"]["kind"], "timeline");
    let shown = preview["main"]["events"].as_array().unwrap();
    assert_eq!(shown.len(), 8, "only the first few items");
    assert_eq!(shown[0]["detail"]["title"], "Event 0");
    assert!(shown[0]["detail"].get("body").is_none(), "no item bodies");
    assert!(
        shown[0]["detail"].get("attachments").is_none(),
        "no attachments"
    );
    assert_eq!(shown[0]["detail"]["media"].as_array().unwrap().len(), 1);
    assert_eq!(preview["idle"]["slides"].as_array().unwrap().len(), 1);
    assert!(preview.to_string().len() < 4000, "preview stays small");
    // The theme and size come along so the thumbnail can be drawn.
    assert!(preview["theme"]["accent"].is_string());
    assert_eq!(preview["width"], 1920);
}

#[sqlx::test(migrations = "../../migrations")]
async fn duplicate_then_delete(pool: PgPool) {
    let app = app(pool);
    let original = create(&app, "Lobby", "interactive", Some("showcase"), 1920, 1080).await;
    let id = original["id"].as_str().unwrap();

    let (status, copy) = call(
        &app,
        Method::POST,
        &format!("/api/frames/{id}/duplicate"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(copy["name"], "Lobby copy");
    assert_ne!(copy["id"], original["id"]);
    assert_ne!(copy["slug"], original["slug"]);
    assert_eq!(copy["content"], original["content"]);
    assert_eq!(copy["width"], 1920);

    // Delete is soft: gone from the list and from lookups, but the copy is untouched.
    let (status, _) = call(&app, Method::DELETE, &format!("/api/frames/{id}"), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, Method::GET, "/api/frames", None).await;
    assert_eq!(names(&list), ["Lobby copy"]);
    let (status, _) = call(&app, Method::GET, &format!("/api/frames/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let slug = original["slug"].as_str().unwrap();
    let (status, _) = call(&app, Method::GET, &format!("/api/play/{slug}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A deleted frame can be neither duplicated nor deleted again.
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("/api/frames/{id}/duplicate"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = call(&app, Method::DELETE, &format!("/api/frames/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn rename_and_unknown_api_path(pool: PgPool) {
    let app = app(pool);
    let frame = create(&app, "Old name", "design", None, 1080, 1080).await;
    let id = frame["id"].as_str().unwrap();
    let (status, renamed) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{id}"),
        Some(json!({ "name": "  New name " })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["name"], "New name");

    let (status, body) = call(&app, Method::GET, "/api/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        body["error"].is_string(),
        "unknown API paths answer with JSON"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn create_from_template_with_brand_and_extras(pool: PgPool) {
    let app = app(pool);

    let company = first_company(&app).await;
    let brand = make_brand(&app, &company, "Acme", "#ff6600").await;
    let brand_id = brand["id"].as_str().unwrap();

    // The plain default templates are available to everyone.
    let (_, templates) = call(
        &app,
        Method::GET,
        &format!("/api/templates?brand_id={brand_id}&kind=interactive&main_type=showcase"),
        None,
    )
    .await;
    let template = &templates.as_array().unwrap()[0];
    assert_eq!(template["main_type"], "showcase");

    let (status, frame) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "name": "Range", "kind": "interactive", "main_type": "showcase", "brand_id": brand_id,
            "width": 1080, "height": 1920, "interaction": "remote", "template_id": template["id"],
            "extras": { "map": true, "touchpoints": true },
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    let content = &frame["content"];
    assert_eq!(content["width"], 1080);
    assert_eq!(content["height"], 1920);
    assert_eq!(content["interaction"], "remote");
    assert_eq!(
        content["theme"]["accent"], "#ff6600",
        "theme is copied from the brand"
    );
    assert_eq!(
        content["extras"],
        json!({ "map": true, "video": false, "touchpoints": true })
    );
    assert_eq!(frame["interaction"], "remote");

    // A template for another main type is refused, and so is a size outside 200 to 7680.
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "kind": "interactive", "main_type": "timeline", "width": 1920, "height": 1080,
            "template_id": template["id"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({ "kind": "design", "width": 100, "height": 1080 })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Frames made before extras existed still load, with everything off.
    let old: frames_core::InteractiveFrame =
        serde_json::from_str(r#"{"width":1920,"height":1080,"main":{"kind":"timeline"}}"#).unwrap();
    assert_eq!(old.extras, frames_core::Extras::default());
}

#[sqlx::test(migrations = "../../migrations")]
async fn media_in_use_cannot_be_deleted(pool: PgPool) {
    let app = app(pool.clone());
    let mut ids = Vec::new();
    for n in 0..2 {
        let id: uuid::Uuid = sqlx::query_scalar(
            "INSERT INTO media (filename, mime, size_bytes, sha256, data) \
             VALUES ('a.png', 'image/png', 1, $1, decode('00', 'hex')) RETURNING id",
        )
        .bind(format!("sha{n}"))
        .fetch_one(&pool)
        .await
        .unwrap();
        ids.push(id);
    }
    // The first is a brand's logo.
    let company = first_company(&app).await;
    let brand = first_brand(&app, &company).await;
    let (status, body) = call(
        &app,
        Method::PUT,
        &format!("/api/brands/{}", brand["id"].as_str().unwrap()),
        Some(json!({ "logos": [{ "name": "Light", "media": ids[0] }] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");

    let (status, body) = call(
        &app,
        Method::DELETE,
        &format!("/api/media/{}", ids[0]),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/media/{}", ids[1]),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/media/{}", ids[1]),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrations = "../../migrations")]
async fn design_frames_start_with_a_page_and_are_validated_on_save(pool: PgPool) {
    let app = app(pool);
    let frame = create(&app, "Poster", "design", None, 1080, 1920).await;
    let id = frame["id"].as_str().unwrap().to_string();
    assert_eq!(frame["content"]["pages"].as_array().unwrap().len(), 1);
    assert_eq!(frame["content"]["width"], 1080);

    // An element may hang off the page and stays where it was put.
    let mut content = frame["content"].clone();
    content["pages"][0]["elements"] = json!([{
        "id": uuid::Uuid::nil(), "x": 95.0, "y": 0.0, "w": 40.0, "h": 10.0,
        "kind": { "kind": "text", "text": "Hi" }
    }]);
    let (status, saved) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{id}"),
        Some(json!({ "content": content })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let el = &saved["content"]["pages"][0]["elements"][0];
    assert_eq!(
        (el["x"].as_f64(), el["w"].as_f64()),
        (Some(95.0), Some(40.0))
    );

    // The gallery preview keeps only the first page.
    let (_, list) = call(&app, Method::GET, "/api/frames?kind=design", None).await;
    assert_eq!(list[0]["preview"]["pages"].as_array().unwrap().len(), 1);
}

async fn first_company(app: &Router) -> Value {
    let (_, list) = call(app, Method::GET, "/api/companies", None).await;
    list[0].clone()
}

async fn make_company(app: &Router, name: &str) -> Value {
    let (status, company) = call(
        app,
        Method::POST,
        "/api/companies",
        Some(json!({ "name": name })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{company}");
    company
}

fn palette(accent: &str) -> Value {
    let colour =
        |name: &str, hex: &str| json!({ "id": uuid::Uuid::new_v4(), "name": name, "hex": hex });
    json!([
        colour("Background", "#101418"),
        colour("Surface", "#1b2128"),
        colour("Text", "#f4f6f8"),
        colour("Muted", "#9aa5b1"),
        colour("Accent", accent),
        colour("Accent text", "#08121c"),
    ])
}

async fn make_brand(app: &Router, company: &Value, name: &str, accent: &str) -> Value {
    let (status, brand) = call(
        app,
        Method::POST,
        "/api/brands",
        Some(json!({ "company_id": company["id"], "name": name, "palette": palette(accent) })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{brand}");
    brand
}

async fn frame_in(
    app: &Router,
    name: &str,
    company: &Value,
    brand: Option<&Value>,
) -> (StatusCode, Value) {
    call(
        app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "name": name, "kind": "interactive", "main_type": "timeline", "width": 1920,
            "height": 1080,
            "brand_id": brand.map_or_else(|| company["default_brand_id"].clone(), |b| b["id"].clone()),
        })),
    )
    .await
}

async fn themes_of(app: &Router, brand: &Value) -> Value {
    let (_, list) = call(
        app,
        Method::GET,
        &format!("/api/brands/{}/themes", brand["id"].as_str().unwrap()),
        None,
    )
    .await;
    list
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_new_company_and_brand_each_get_a_default_and_it_is_the_one_used(pool: PgPool) {
    let app = app(pool);
    let company = make_company(&app, "Lattice Lane").await;
    assert_eq!(company["brand_count"], 1);
    assert_eq!(company["default_brand_name"], "Lattice Lane");

    let (_, brands) = call(
        &app,
        Method::GET,
        &format!("/api/brands?company={}", company["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(brands.as_array().unwrap().len(), 1);
    assert_eq!(brands[0]["is_default"], true);
    assert_eq!(brands[0]["theme_count"], 1);
    let themes = themes_of(&app, &brands[0]).await;
    assert_eq!(themes[0]["is_default"], true);
    assert_eq!(
        themes[0]["resolved"]["accent"], "#4da3ff",
        "palette colours are filled in"
    );

    // A frame made without choosing anything gets the company's default brand and theme.
    let (status, frame) = frame_in(&app, "Plain", &company, None).await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    assert_eq!(frame["brand_id"], brands[0]["id"]);
    assert_eq!(frame["theme_id"], themes[0]["id"]);
    assert_eq!(frame["company_id"], company["id"]);
    assert_eq!(frame["theme_outdated"], false);
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_theme_must_belong_to_its_brand_and_a_frame_may_have_no_brand(pool: PgPool) {
    let app = app(pool);
    let one = make_company(&app, "One").await;
    let two = make_company(&app, "Two").await;
    let other = make_brand(&app, &two, "Other", "#123456").await;
    let mine = first_brand(&app, &one).await;
    let theme = themes_of(&app, &other).await[0].clone();
    let (status, _) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "kind": "design", "width": 1920, "height": 1080,
            "brand_id": mine["id"], "theme_id": theme["id"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Any brand may be used by any frame; the company is derived from the brand.
    let (status, frame) = frame_in(&app, "Other", &two, Some(&other)).await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    assert_eq!(frame["company_id"], two["id"]);

    // No brand: the plain default look, nothing to be outdated.
    let (status, bare) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "name": "Bare", "kind": "interactive", "main_type": "timeline", "width": 1920,
            "height": 1080, "no_brand": true,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{bare}");
    assert!(bare["brand_id"].is_null() && bare["theme_id"].is_null());
    assert!(bare["company_id"].is_null());
    assert_eq!(bare["theme_outdated"], false);
    // It can still be given a theme later, which also gives it a brand.
    let (status, themed) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{}", bare["id"].as_str().unwrap()),
        Some(json!({ "theme_id": theme["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{themed}");
    assert_eq!(themed["brand_id"], other["id"]);
    assert_eq!(themed["company_id"], two["id"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn exactly_one_default_brand_and_theme_and_the_last_cannot_go(pool: PgPool) {
    let app = app(pool);
    let company = make_company(&app, "Acme").await;
    let first = first_brand(&app, &company).await;
    let second = make_brand(&app, &company, "Second", "#222222").await;
    assert_eq!(second["is_default"], false);

    let uri = format!("/api/brands/{}/default", second["id"].as_str().unwrap());
    let (status, _) = call(&app, Method::POST, &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = call(
        &app,
        Method::GET,
        &format!("/api/brands?company={}", company["id"].as_str().unwrap()),
        None,
    )
    .await;
    let defaults: Vec<_> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["is_default"] == true)
        .map(|b| b["name"].clone())
        .collect();
    assert_eq!(defaults, [json!("Second")]);

    // The default can't be deleted until another brand is the default; the last brand never can.
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/brands/{}", second["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("/api/brands/{}/default", first["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/brands/{}", second["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = call(
        &app,
        Method::GET,
        &format!("/api/brands?company={}", company["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(list[0]["id"], first["id"]);
    assert_eq!(list[0]["is_default"], true);
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/brands/{}", first["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // The same rules for themes.
    let themes = themes_of(&app, &first).await;
    let default_theme = themes[0].clone();
    let (status, light) = call(
        &app,
        Method::POST,
        &format!("/api/brands/{}/themes", first["id"].as_str().unwrap()),
        Some(json!({ "name": "Light" })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{light}");
    assert_eq!(light["is_default"], false);
    let (status, _) = call(
        &app,
        Method::POST,
        &format!("/api/themes/{}/default", light["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let themes = themes_of(&app, &first).await;
    assert_eq!(
        themes
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["is_default"] == true)
            .count(),
        1
    );
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/themes/{}", light["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let themes = themes_of(&app, &first).await;
    assert_eq!(themes[0]["id"], default_theme["id"]);
    assert_eq!(themes[0]["is_default"], true);
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/themes/{}", default_theme["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

async fn first_brand(app: &Router, company: &Value) -> Value {
    let (_, list) = call(
        app,
        Method::GET,
        &format!("/api/brands?company={}", company["id"].as_str().unwrap()),
        None,
    )
    .await;
    list[0].clone()
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_company_goes_only_with_a_single_unused_brand(pool: PgPool) {
    let app = app(pool);
    let company = make_company(&app, "Acme").await;
    let uri = format!("/api/companies/{}", company["id"].as_str().unwrap());
    // More than one brand: refused.
    let extra = make_brand(&app, &company, "Extra", "#222222").await;
    let (status, body) = call(&app, Method::DELETE, &uri, None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body["error"].as_str().unwrap().contains("2 brands"));
    call(
        &app,
        Method::DELETE,
        &format!("/api/brands/{}", extra["id"].as_str().unwrap()),
        None,
    )
    .await;
    // One brand that a frame uses: refused.
    let (_, frame) = frame_in(&app, "Wall", &company, None).await;
    let (status, _) = call(&app, Method::DELETE, &uri, None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    call(
        &app,
        Method::DELETE,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        None,
    )
    .await;
    // One unused brand: fine.
    let (status, _) = call(&app, Method::DELETE, &uri, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrations = "../../migrations")]
async fn moving_a_brand_keeps_its_themes_and_frames_and_the_defaults_valid(pool: PgPool) {
    let app = app(pool);
    let one = make_company(&app, "One").await;
    let two = make_company(&app, "Two").await;
    let a = first_brand(&app, &one).await; // default of One
    let b = make_brand(&app, &one, "B", "#222222").await;
    let (_, frame) = frame_in(&app, "On B", &one, Some(&b)).await;
    let (_, light) = call(
        &app,
        Method::POST,
        &format!("/api/brands/{}/themes", b["id"].as_str().unwrap()),
        Some(json!({ "name": "Light" })),
    )
    .await;
    let mv = |id: &Value| format!("/api/brands/{}/move", id.as_str().unwrap());

    // A non-default brand moves freely, with its themes and frames.
    let (status, moved) = call(
        &app,
        Method::POST,
        &mv(&b["id"]),
        Some(json!({ "company_id": two["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{moved}");
    assert_eq!(moved["company_id"], two["id"]);
    assert_eq!(moved["theme_count"], 2);
    assert_eq!(moved["used_in"], 1);
    assert_eq!(themes_of(&app, &moved).await.as_array().unwrap().len(), 2);
    let (_, f) = call(
        &app,
        Method::GET,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(
        f["company_id"], two["id"],
        "the frame's company follows its brand"
    );
    assert_eq!(f["theme_id"], b["default_theme_id"]);
    let _ = light;

    // The only brand of a company can't leave it.
    let (status, _) = call(
        &app,
        Method::POST,
        &mv(&a["id"]),
        Some(json!({ "company_id": two["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Moving a default brand needs the new default of the old company.
    // Two's own first brand is its default; the moved brand is not.
    let default_brand = first_brand(&app, &two).await;
    assert_eq!(default_brand["is_default"], true);
    let other = &moved;
    let (status, _) = call(
        &app,
        Method::POST,
        &mv(&default_brand["id"]),
        Some(json!({ "company_id": one["id"] })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "the new default is required"
    );
    let (status, _) = call(
        &app,
        Method::POST,
        &mv(&default_brand["id"]),
        Some(json!({ "company_id": one["id"], "new_default_brand_id": other["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, two_after) = call(
        &app,
        Method::GET,
        &format!("/api/companies/{}", two["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(two_after["default_brand_id"], other["id"]);
    assert_eq!(two_after["brand_count"], 1);
    let (_, one_after) = call(
        &app,
        Method::GET,
        &format!("/api/companies/{}", one["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(
        one_after["brand_count"], 2,
        "the moved brand arrived in One"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_drava_migration_moves_it_to_white_tusker(pool: PgPool) {
    // A fresh database has White Tusker from migration 0008. Put Drava in a different company,
    // as the old seed did, and run the fix again.
    let app = app(pool.clone());
    let wt: Value = call(&app, Method::GET, "/api/companies", None)
        .await
        .1
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["slug"] == "white-tusker")
        .cloned()
        .expect("migration 0008 creates White Tusker");
    let lattice = make_company(&app, "Lattice Lane").await;
    let drava = make_brand(&app, &lattice, "Drava", "#92ff5f").await;
    let (_, defaults) = call(&app, Method::GET, "/api/companies", None).await;
    assert!(defaults.as_array().unwrap().len() >= 2);
    // Make Drava the default of Lattice Lane, so the fix has to hand that on.
    call(
        &app,
        Method::POST,
        &format!("/api/brands/{}/default", drava["id"].as_str().unwrap()),
        None,
    )
    .await;
    sqlx::raw_sql(include_str!(
        "../../../../migrations/0010_fix_drava_company.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();
    let (_, moved) = call(
        &app,
        Method::GET,
        &format!("/api/brands/{}", drava["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(moved["company_id"], wt["id"]);
    let (_, lattice_now) = call(
        &app,
        Method::GET,
        &format!("/api/companies/{}", lattice["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_ne!(lattice_now["default_brand_id"], drava["id"]);
    assert_eq!(lattice_now["default_brand_id"], lattice["default_brand_id"]);
}

#[sqlx::test(migrations = "../../migrations")]
async fn changing_a_palette_colour_marks_frames_outdated_until_applied(pool: PgPool) {
    let app = app(pool);
    let company = make_company(&app, "Acme").await;
    let brand = make_brand(&app, &company, "Drava", "#111111").await;
    let theme = themes_of(&app, &brand).await[0].clone();
    let theme_id = theme["id"].as_str().unwrap().to_string();
    let (_, frame) = frame_in(&app, "Wall", &company, Some(&brand)).await;
    assert_eq!(frame["theme_outdated"], false);
    assert_eq!(frame["content"]["theme"]["accent"], "#111111");

    // Renaming the brand changes no look, so nothing is outdated.
    let uri = format!("/api/brands/{}", brand["id"].as_str().unwrap());
    call(&app, Method::PUT, &uri, Some(json!({ "name": "Drava 2" }))).await;
    let (_, fresh) = call(
        &app,
        Method::GET,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(fresh["theme_outdated"], false);

    // A new hex for the accent colour bumps every theme that uses it.
    let mut colours = brand["palette"].clone();
    for c in colours.as_array_mut().unwrap() {
        if c["name"] == "Accent" {
            c["hex"] = json!("#abcdef");
        }
    }
    let (status, _) = call(&app, Method::PUT, &uri, Some(json!({ "palette": colours }))).await;
    assert_eq!(status, StatusCode::OK);
    let (_, changed) = call(&app, Method::GET, &format!("/api/themes/{theme_id}"), None).await;
    assert_eq!(
        changed["version"],
        json!(theme["version"].as_i64().unwrap() + 1)
    );
    assert_eq!(changed["resolved"]["accent"], "#abcdef");
    assert_eq!(changed["outdated_in"], 1);

    // The frame still renders from its snapshot, and is flagged.
    let (_, still) = call(
        &app,
        Method::GET,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(still["theme_outdated"], true);
    assert_eq!(still["content"]["theme"]["accent"], "#111111");
    let (_, flagged) = call(
        &app,
        Method::GET,
        &format!("/api/themes/{theme_id}/frames"),
        None,
    )
    .await;
    assert_eq!(flagged[0]["theme_outdated"], true);

    // Apply copies the new look into the frame and clears the flag.
    let (status, done) = call(
        &app,
        Method::POST,
        &format!("/api/themes/{theme_id}/apply"),
        Some(json!({ "frame_ids": [frame["id"]] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["updated"], 1);
    let (_, fresh) = call(
        &app,
        Method::GET,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(fresh["theme_outdated"], false);
    assert_eq!(fresh["content"]["theme"]["accent"], "#abcdef");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_palette_colour_in_use_cannot_be_deleted(pool: PgPool) {
    let app = app(pool);
    let company = make_company(&app, "Acme").await;
    let brand = make_brand(&app, &company, "Drava", "#111111").await;
    let colours: Vec<Value> = brand["palette"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["name"] != "Accent")
        .cloned()
        .collect();
    let uri = format!("/api/brands/{}", brand["id"].as_str().unwrap());
    let (status, body) = call(&app, Method::PUT, &uri, Some(json!({ "palette": colours }))).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("Accent"),
        "names the colour: {body}"
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn switching_theme_takes_the_themes_look_and_version(pool: PgPool) {
    let app = app(pool);
    let one = make_company(&app, "One").await;
    let brand = first_brand(&app, &one).await;
    let (_, light) = call(
        &app,
        Method::POST,
        &format!("/api/brands/{}/themes", brand["id"].as_str().unwrap()),
        Some(json!({ "name": "Light" })),
    )
    .await;
    let (_, frame) = frame_in(&app, "Wall", &one, None).await;

    // Switching theme is instant: the frame takes that theme's look and version.
    let (status, switched) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{}", frame["id"].as_str().unwrap()),
        Some(json!({ "theme_id": light["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{switched}");
    assert_eq!(switched["theme_id"], light["id"]);
    assert_eq!(switched["theme_name"], "Light");
}

#[sqlx::test(migrations = "../../migrations")]
async fn a_frame_made_from_a_template_is_a_copy(pool: PgPool) {
    let app = app(pool);
    let (_, templates) = call(
        &app,
        Method::GET,
        "/api/templates?scope=all&kind=interactive",
        None,
    )
    .await;
    let builtin = templates
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["builtin"] == true)
        .unwrap()
        .clone();
    let (status, _) = call(
        &app,
        Method::PUT,
        &format!("/api/templates/{}", builtin["id"].as_str().unwrap()),
        Some(json!({ "name": "Renamed" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "built-in templates are read-only"
    );
    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/templates/{}", builtin["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Save a frame as a template, then make a new frame from it.
    let source = create(&app, "Source", "interactive", Some("timeline"), 1920, 1080).await;
    let (status, saved) = call(
        &app,
        Method::POST,
        "/api/templates",
        Some(json!({ "frame_id": source["id"], "name": "Mine" })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "a brand is required: {saved}"
    );
    let (status, saved) = call(
        &app,
        Method::POST,
        "/api/templates",
        Some(json!({ "frame_id": source["id"], "name": "Mine", "brand_id": source["brand_id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    assert_eq!(saved["builtin"], false);
    let (status, copy) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "name": "From template", "kind": "interactive", "main_type": "timeline",
            "width": 1080, "height": 1920, "template_id": saved["id"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{copy}");
    assert_eq!(
        copy["width"], 1080,
        "the copy takes the size chosen, not the template's"
    );
    assert_ne!(copy["id"], source["id"]);

    // Changing the copy leaves the template alone.
    let mut content = copy["content"].clone();
    content["main"]["filters"] = json!([]);
    content["idle"]["prompt"] = json!("Changed");
    let (status, _) = call(
        &app,
        Method::PUT,
        &format!("/api/frames/{}", copy["id"].as_str().unwrap()),
        Some(json!({ "content": content })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, template) = call(
        &app,
        Method::GET,
        &format!("/api/templates/{}", saved["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_ne!(template["content"]["idle"]["prompt"], "Changed");

    // Editing a user template saves, and it can be renamed and deleted.
    let uri = format!("/api/templates/{}", saved["id"].as_str().unwrap());
    let (status, renamed) = call(&app, Method::PUT, &uri, Some(json!({ "name": "Better" }))).await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    assert_eq!(renamed["name"], "Better");
    let (status, _) = call(&app, Method::DELETE, &uri, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
}

/// Guards every migration or delete that removes media: nothing may point at a media id that is gone.
#[sqlx::test(migrations = "../../migrations")]
async fn no_record_refers_to_missing_media(pool: PgPool) {
    let app = app(pool.clone());
    let media: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO media (filename, mime, size_bytes, sha256, data)          VALUES ('a.png', 'image/png', 1, 'shaX', decode('00', 'hex')) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let company = first_company(&app).await;
    let brand = first_brand(&app, &company).await;
    let (status, body) = call(
        &app,
        Method::PUT,
        &format!("/api/brands/{}", brand["id"].as_str().unwrap()),
        Some(json!({ "logos": [{ "name": "Light", "media": media }] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    // A frame whose own content and theme snapshot both use the file.
    let frame = create(
        &app,
        "Uses media",
        "interactive",
        Some("timeline"),
        1920,
        1080,
    )
    .await;
    let id = frame["id"].as_str().unwrap();
    sqlx::query(
        "UPDATE frames SET content = jsonb_set(content, '{theme,logo}', to_jsonb($2::text)),          theme_snapshot = jsonb_set(theme_snapshot, '{logo}', to_jsonb($2::text)) WHERE id = $1::uuid",
    )
    .bind(id)
    .bind(media.to_string())
    .execute(&pool)
    .await
    .unwrap();

    let refs = crate::media_refs::referenced(&pool).await.unwrap();
    for source in ["brands.logos", "frames.content", "frames.theme_snapshot"] {
        assert!(
            refs.iter()
                .any(|r| r.source == source && r.media_id == media),
            "{source} not found"
        );
    }
    assert_eq!(crate::media_refs::missing(&pool).await.unwrap(), vec![]);

    // Removing the file behind the references' back must be caught.
    sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(media)
        .execute(&pool)
        .await
        .unwrap();
    let gone = crate::media_refs::missing(&pool).await.unwrap();
    assert!(
        gone.iter().all(|r| r.media_id == media) && gone.len() >= 3,
        "{gone:?}"
    );

    // And the delete route refuses while a theme snapshot alone still uses it.
    let kept: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO media (filename, mime, size_bytes, sha256, data)          VALUES ('b.png', 'image/png', 1, 'shaY', decode('00', 'hex')) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE frames SET content = jsonb_set(content, '{theme,logo}', '\"\"'::jsonb),          theme_snapshot = jsonb_set(theme_snapshot, '{logo}', to_jsonb($2::text)) WHERE id = $1::uuid",
    )
    .bind(id)
    .bind(kept.to_string())
    .execute(&pool)
    .await
    .unwrap();
    let (status, body) = call(&app, Method::DELETE, &format!("/api/media/{kept}"), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[sqlx::test(migrations = "../../migrations")]
async fn templates_use_the_template_brand_as_it_is_now(pool: PgPool) {
    let app = app(pool.clone());
    // The migration points the setting at the "White Tusker" brand it finds.
    let (_, look) = call(&app, Method::GET, "/api/templates/look", None).await;
    assert!(look["brand_id"].is_string(), "{look}");
    sqlx::query("DELETE FROM app_settings")
        .execute(&pool)
        .await
        .unwrap();
    // No setting: nothing to show, and a frame from a template gets the neutral look.
    let (status, body) = call(&app, Method::GET, "/api/templates/look", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.is_null(), "{body}");
    let template = frames_core::builtin_templates(&Default::default(), &|_| None)[0].id;
    let from_template = json!({
        "name": "T", "kind": "interactive", "main_type": "timeline",
        "width": 1920, "height": 1080, "template_id": template,
    });
    let (status, frame) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(from_template.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    assert!(frame["brand_id"].is_null(), "{frame}");

    let company = first_company(&app).await;
    let (status, brand) = call(
        &app,
        Method::POST,
        "/api/brands",
        Some(json!({ "name": "Showroom", "company_id": company["id"] })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{brand}");
    sqlx::query("INSERT INTO app_settings (key, value) VALUES ('builtin_template_brand_id', $1)")
        .bind(brand["id"].as_str().unwrap())
        .execute(&pool)
        .await
        .unwrap();

    // A palette change shows up without anything else being updated.
    let mut palette = brand["palette"].clone();
    palette[0]["hex"] = json!("#123456");
    let (status, body) = call(
        &app,
        Method::PUT,
        &format!("/api/brands/{}", brand["id"].as_str().unwrap()),
        Some(json!({ "palette": palette })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (_, look) = call(&app, Method::GET, "/api/templates/look", None).await;
    assert_eq!(look["brand_id"], brand["id"]);
    assert_eq!(look["theme"]["background"], "#123456", "{look}");

    let (status, frame) = call(&app, Method::POST, "/api/frames", Some(from_template)).await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    assert_eq!(frame["brand_id"], brand["id"]);
    assert_eq!(frame["theme_id"], look["theme_id"]);
    assert_eq!(frame["content"]["theme"]["background"], "#123456");
}

#[sqlx::test(migrations = "../../migrations")]
async fn media_used_only_by_deleted_frames_can_be_deleted(pool: PgPool) {
    let app = app(pool.clone());
    let media: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO media (filename, mime, size_bytes, sha256, data) \
         VALUES ('c.png', 'image/png', 1, 'shaZ', decode('00', 'hex')) RETURNING id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let mut frames = Vec::new();
    for name in ["Gone", "Kept"] {
        let frame = create(&app, name, "interactive", Some("timeline"), 1920, 1080).await;
        let id = frame["id"].as_str().unwrap().to_string();
        sqlx::query(
            "UPDATE frames SET thumbnail_media_id = $2, \
             content = jsonb_set(content, '{theme,logo}', to_jsonb($2::text)) WHERE id = $1::uuid",
        )
        .bind(&id)
        .bind(media)
        .execute(&pool)
        .await
        .unwrap();
        frames.push(id);
    }
    let url = format!("/api/media/{media}");
    let flag = |list: Value| list[0]["only_deleted_frames"].clone();

    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/frames/{}", frames[0]),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, Method::GET, "/api/media", None).await;
    assert_eq!(flag(list), json!(false));
    let (status, body) = call(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(body.to_string().contains("1 frame(s)"), "{body}");

    let (status, _) = call(
        &app,
        Method::DELETE,
        &format!("/api/frames/{}", frames[1]),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, list) = call(&app, Method::GET, "/api/media", None).await;
    assert_eq!(flag(list), json!(true));
    // Asked without usage, the files are listed and use is not worked out.
    let (_, list) = call(&app, Method::GET, "/api/media?usage=false", None).await;
    assert_eq!(flag(list), json!(false));
    let (status, body) = call(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
    assert_eq!(crate::media_refs::missing(&pool).await.unwrap(), vec![]);
}

/// scripts/temp-db.ps1 relies on this to refuse the dev database.
#[sqlx::test(migrations = "../../migrations")]
async fn health_names_the_database(pool: PgPool) {
    let name: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let (status, body) = call(&app(pool), Method::GET, "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["database"], json!(name));
}

/// Built-in templates are defined in frames-core only. A migration or seed that stores one fails.
#[sqlx::test(migrations = "../../migrations")]
async fn no_built_in_template_is_stored(pool: PgPool) {
    crate::seed::dev_data(&pool).await.unwrap();
    let builtins = frames_core::builtin_templates(&Default::default(), &|_| None);
    let names: Vec<String> = builtins.iter().map(|t| t.name.clone()).collect();
    let ids: Vec<uuid::Uuid> = builtins.iter().map(|t| t.id).collect();
    let stored: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM templates \
         WHERE builtin OR id = ANY($1) OR (source_frame_id IS NULL AND name = ANY($2))",
    )
    .bind(&ids)
    .bind(&names)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(stored, Vec::<String>::new());

    // They are still offered, can be used, and cannot be changed or deleted.
    let app = app(pool);
    let (_, list) = call(
        &app,
        Method::GET,
        "/api/templates?scope=all&kind=interactive",
        None,
    )
    .await;
    let list = list.as_array().unwrap();
    assert_eq!(
        list.iter().filter(|t| t["builtin"] == true).count(),
        builtins.len()
    );
    let url = format!("/api/templates/{}", builtins[1].id);
    let (status, one) = call(&app, Method::GET, &url, None).await;
    assert_eq!(status, StatusCode::OK, "{one}");
    let (status, _) = call(&app, Method::PUT, &url, Some(json!({ "name": "x" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// With the fixture import (no downloads), built-ins get pictures, carry the template brand and
/// keep those pictures from being deleted.
#[sqlx::test(migrations = "../../migrations")]
async fn built_ins_have_a_brand_and_their_imported_pictures(pool: PgPool) {
    crate::seed::dev_data(&pool).await.unwrap();
    let first = crate::media_import::run(&pool, true).await.unwrap();
    assert!(first.fetched >= 59 && first.failed == 0, "{first:?}");
    let again = crate::media_import::run(&pool, true).await.unwrap();
    assert_eq!((again.fetched, again.already_there), (0, first.fetched));

    let app = app(pool.clone());
    let (_, brands) = call(&app, Method::GET, "/api/brands", None).await;
    let tusker = brands
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "White Tusker")
        .unwrap()
        .clone();
    assert_eq!(tusker["logos"][0]["name"], "Default");
    let (_, list) = call(&app, Method::GET, "/api/templates?scope=all", None).await;
    let list = list.as_array().unwrap();
    assert!(list
        .iter()
        .all(|t| t["brand_id"] == tusker["id"] && t["theme_id"] == tusker["default_theme_id"]));
    let clients = list
        .iter()
        .find(|t| t["name"] == "Showcase · Our clients")
        .unwrap();
    let media = clients["content"]["main"]["items"][0]["cover"]
        .as_str()
        .unwrap();
    assert!(clients["content"]["theme"]["logo"].is_string());
    let (status, body) = call(&app, Method::DELETE, &format!("/api/media/{media}"), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");

    // Using one in another brand restyles it and keeps the content.
    let drava = brands
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["name"] == "Drava")
        .unwrap();
    let work = list
        .iter()
        .find(|t| t["name"] == "Grid · Selected work")
        .unwrap();
    let (status, frame) = call(
        &app,
        Method::POST,
        "/api/frames",
        Some(json!({
            "name": "In Drava", "kind": "interactive", "main_type": "showcase",
            "width": 1920, "height": 1080, "template_id": work["id"], "brand_id": drava["id"],
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{frame}");
    let content = &frame["content"];
    assert_eq!(content["heading"], "Selected work");
    assert_eq!(content["theme"]["accent"], "#92ff5f");
    assert_eq!(content["main"]["filters"][0]["color"], "#92ff5f");
    assert_eq!(
        content["main"]["items"].as_array().unwrap().len(),
        work["content"]["main"]["items"].as_array().unwrap().len()
    );
}

#[sqlx::test(migrations = "../../migrations")]
async fn demo_frames_are_made_once(pool: PgPool) {
    crate::seed::dev_data(&pool).await.unwrap();
    let state = AppState {
        pool: pool.clone(),
        screens: Arc::new(MockScreenProvider::from_file("does-not-exist.toml")),
        publisher: Arc::new(LogPublisher { pool: pool.clone() }),
        geocoder: Arc::new(FakeGeocoder::default()),
        tiles: Arc::new(TileSource::new(Default::default(), Vec::new()).unwrap()),
    };
    assert!(
        crate::demo::run(&state).await.is_err(),
        "pictures come first"
    );
    crate::media_import::run(&pool, true).await.unwrap();
    assert_eq!(crate::demo::run(&state).await.unwrap(), Some(19));

    let app = app(pool);
    let (_, list) = call(&app, Method::GET, "/api/frames", None).await;
    let frames = list.as_array().unwrap();
    assert_eq!(frames.len(), 19);
    assert_eq!(frames[0]["name"], "White Tusker · Cards · How we work");
    assert!(frames
        .iter()
        .all(|f| f["brand_name"] == "White Tusker" && f["width"] == 1920 && f["height"] == 1080));
    let url = format!("/api/frames/{}", frames[0]["id"].as_str().unwrap());
    let (_, frame) = call(&app, Method::GET, &url, None).await;
    assert_eq!(frame["content"]["autoplay_show_details"], true);
    assert_eq!(frame["content"]["heading"], "How we work");

    // A deleted demo frame does not come back.
    let (status, _) = call(&app, Method::DELETE, &url, None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(crate::demo::run(&state).await.unwrap(), None);
    let (_, list) = call(&app, Method::GET, "/api/frames", None).await;
    assert_eq!(list.as_array().unwrap().len(), 18);
}

/// Counts what is asked of it, and always finds the same place.
#[derive(Default)]
struct FakeGeocoder(std::sync::atomic::AtomicUsize);

#[async_trait::async_trait]
impl Geocoder for FakeGeocoder {
    async fn search(&self, query: &str) -> crate::error::Result<Vec<Place>> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(vec![Place {
            name: query.to_string(),
            address: format!("{query}, India"),
            lat: 13.1,
            lon: 77.6,
            bounds: None,
            installed: false,
        }])
    }
}

#[sqlx::test(migrations = "../../migrations")]
async fn an_address_is_only_looked_up_once(pool: PgPool) {
    let geocoder = Arc::new(FakeGeocoder::default());
    let app = api(AppState {
        pool: pool.clone(),
        screens: Arc::new(MockScreenProvider::from_file("does-not-exist.toml")),
        publisher: Arc::new(LogPublisher { pool }),
        geocoder: geocoder.clone(),
        tiles: Arc::new(TileSource::new(Default::default(), Vec::new()).unwrap()),
    });
    for path in [
        "/api/geocode?q=BSF%20Campus",
        "/api/geocode?q=%20bsf%20%20campus",
    ] {
        let request = axum::http::Request::get(path)
            .body(axum::body::Body::empty())
            .unwrap();
        let response = tower::ServiceExt::oneshot(app.clone(), request)
            .await
            .unwrap();
        assert!(response.status().is_success());
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let found: Vec<Place> = serde_json::from_slice(&body).unwrap();
        assert_eq!(found[0].address, "bsf campus, India");
    }
    assert_eq!(geocoder.0.load(std::sync::atomic::Ordering::SeqCst), 1);
}

#[sqlx::test(migrations = "../../migrations")]
async fn the_sweep_removes_only_old_media_that_nothing_uses(pool: PgPool) {
    let app = app(pool.clone());
    let add = |name: &'static str, age: i32| {
        let pool = pool.clone();
        async move {
            sqlx::query_scalar::<_, uuid::Uuid>(
                "INSERT INTO media (filename, mime, size_bytes, sha256, data, created_at)                  VALUES ($1, 'image/png', 1, $1, decode('00', 'hex'),                  now() - make_interval(hours => $2)) RETURNING id",
            )
            .bind(name)
            .bind(age)
            .fetch_one(&pool)
            .await
            .unwrap()
        }
    };
    let unused = add("unused", 25).await;
    let new = add("new", 1).await;
    let frame_logo = add("frame", 48).await;
    let snapshot = add("snapshot", 48).await;
    let template = add("template", 48).await;
    let brand = add("brand", 48).await;
    let theme = add("theme", 48).await;
    let odd_field = add("odd", 48).await;

    // A deleted frame still counts.
    let frame = create(&app, "F", "interactive", Some("timeline"), 1920, 1080).await;
    let id = frame["id"].as_str().unwrap().to_string();
    sqlx::query(
        "UPDATE frames SET deleted_at = now(),          content = jsonb_set(jsonb_set(content, '{theme,logo}', to_jsonb($2::text)),                              '{later}', to_jsonb($3::text)),          theme_snapshot = jsonb_build_object('logo', $4::text) WHERE id = $1::uuid",
    )
    .bind(&id)
    .bind(frame_logo)
    .bind(odd_field)
    .bind(snapshot)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO templates (name, kind, main_type, content, preview_media_id)          SELECT 'T', kind, main_type, content, $1 FROM frames LIMIT 1",
    )
    .bind(template)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "UPDATE brands SET logos = jsonb_build_array(jsonb_build_object('media', $1::text))",
    )
    .bind(brand)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE brand_themes SET tokens = jsonb_set(tokens, '{logo}', to_jsonb($1::text))")
        .bind(theme)
        .execute(&pool)
        .await
        .unwrap();

    let gone = crate::media_refs::sweep(&pool).await.unwrap();
    assert_eq!(gone, vec![(unused, "unused".to_string())]);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM media")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 7, "{new} and everything in use stays");
}
