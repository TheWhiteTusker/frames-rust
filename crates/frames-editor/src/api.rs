//! Calls to the Frames REST API.

use frames_core::{
    BrandFonts, FrameKind, Logo, MainType, MediaId, PaletteColor, ResolvedTheme, ThemeDef,
};
use frames_render::{api_url, MediaKinds};
use gloo_net::http::{RequestBuilder, Response};
use serde::{de::DeserializeOwned, Deserialize};
use std::{collections::HashMap, sync::Arc};
use uuid::Uuid;

/// A frame as the gallery lists it: summary fields plus a light preview of its content.
#[derive(Clone, Deserialize)]
pub struct FrameItem {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub kind: FrameKind,
    pub main_type: Option<MainType>,
    #[serde(default)]
    pub brand_id: Option<Uuid>,
    #[serde(default)]
    pub brand_name: Option<String>,
    #[serde(default)]
    pub theme_outdated: bool,
    pub width: u32,
    pub height: u32,
    /// When it was last changed (RFC 3339).
    #[serde(default)]
    pub updated_at: String,
    pub preview: serde_json::Value,
}

#[derive(Clone, Deserialize)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub touch: bool,
    pub now_showing: Option<Uuid>,
}

#[derive(Deserialize)]
struct PushResponse {
    player_url: String,
}

#[derive(Deserialize)]
struct MediaRow {
    id: MediaId,
    mime: String,
}

/// Every request goes to the configured server (see `frames_render::api_url`).
struct Request;

impl Request {
    fn get(path: &str) -> RequestBuilder {
        gloo_net::http::Request::get(&api_url(path))
    }
    fn post(path: &str) -> RequestBuilder {
        gloo_net::http::Request::post(&api_url(path))
    }
    fn put(path: &str) -> RequestBuilder {
        gloo_net::http::Request::put(&api_url(path))
    }
    fn delete(path: &str) -> RequestBuilder {
        gloo_net::http::Request::delete(&api_url(path))
    }
}

fn network(e: gloo_net::Error) -> String {
    format!("Could not reach the server ({e})")
}

/// Turns an error response into the server's message.
async fn check(resp: Response) -> Result<Response, String> {
    if resp.ok() {
        return Ok(resp);
    }
    let message = resp
        .json::<serde_json::Value>()
        .await
        .ok()
        .and_then(|v| v["error"].as_str().map(String::from));
    Err(message.unwrap_or_else(|| format!("Server error {}", resp.status())))
}

async fn read<T: DeserializeOwned>(resp: Response) -> Result<T, String> {
    check(resp)
        .await?
        .json()
        .await
        .map_err(|e| format!("Unreadable response ({e})"))
}

pub async fn list_frames(kind: &str, q: &str) -> Result<Vec<FrameItem>, String> {
    let params = [("kind", kind), ("q", q)]
        .into_iter()
        .filter(|(_, v)| !v.is_empty());
    let resp = Request::get("/api/frames")
        .query(params)
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

/// Which media are videos, so thumbnails draw them correctly. Thumbnails still draw without it.
pub async fn media_kinds() -> MediaKinds {
    // Types only: working out how each file is used is slow and not needed here.
    let request = Request::get("/api/media").query([("usage", "false")]);
    let rows: Vec<MediaRow> = match request.send().await {
        Ok(resp) => read(resp).await.unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    MediaKinds(Arc::new(
        rows.into_iter()
            .map(|m| (m.id, m.mime))
            .collect::<HashMap<_, _>>(),
    ))
}

pub async fn screens() -> Result<Vec<Screen>, String> {
    read(Request::get("/api/screens").send().await.map_err(network)?).await
}

/// Returns the player URL the screen should open.
pub async fn push(frame: Uuid, screen_id: &str) -> Result<String, String> {
    let resp = Request::post(&format!("/api/frames/{frame}/push"))
        .json(&serde_json::json!({ "screen_id": screen_id }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    Ok(read::<PushResponse>(resp).await?.player_url)
}

pub async fn duplicate(frame: Uuid) -> Result<(), String> {
    let resp = Request::post(&format!("/api/frames/{frame}/duplicate"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn rename(frame: Uuid, name: &str) -> Result<(), String> {
    let resp = Request::put(&format!("/api/frames/{frame}"))
        .json(&serde_json::json!({ "name": name }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn delete(frame: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/frames/{frame}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

// ---- Brands, templates, uploads and creating frames (the wizard) ----

#[derive(Clone, Deserialize, PartialEq)]
pub struct BrandItem {
    pub id: Uuid,
    #[serde(default)]
    pub company_id: Option<Uuid>,
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default)]
    pub palette: Vec<PaletteColor>,
    #[serde(default)]
    pub logos: Vec<Logo>,
    pub fonts: BrandFonts,
    #[serde(default)]
    pub default_theme_id: Option<Uuid>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub theme_count: u32,
    #[serde(default)]
    pub used_in: u32,
}

impl BrandItem {
    /// The part of the brand a theme needs to resolve itself.
    pub fn core(&self) -> frames_core::Brand {
        frames_core::Brand {
            name: self.name.clone(),
            tagline: self.tagline.clone(),
            palette: self.palette.clone(),
            logos: self.logos.clone(),
            fonts: self.fonts.clone(),
        }
    }

    /// The theme made from the palette alone, for previews before a real theme is chosen.
    pub fn theme(&self) -> ResolvedTheme {
        let core = self.core();
        let mut theme = ThemeDef::from_palette(&core).resolve(&core);
        theme.brand_name = self.name.clone();
        theme
    }

    /// The first logo's media, for cards and pickers.
    pub fn logo_media(&self) -> Option<Uuid> {
        self.logos.first().map(|l| l.media)
    }

    pub fn hex(&self, index: usize) -> String {
        self.palette
            .get(index)
            .map(|c| c.hex.clone())
            .unwrap_or_else(|| "#888888".into())
    }
}

/// One look of a brand, with the resolved colours the renderer uses.
#[derive(Clone, Deserialize, PartialEq)]
pub struct ThemeItem {
    pub id: Uuid,
    pub brand_id: Uuid,
    pub name: String,
    pub tokens: ThemeDef,
    pub version: i32,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub used_in: u32,
    #[serde(default)]
    pub outdated_in: u32,
    pub resolved: ResolvedTheme,
}

impl TemplateItem {
    /// Which kind of showcase this is; a timeline counts as products.
    pub fn show_kind(&self) -> frames_core::ShowKind {
        serde_json::from_value(self.content["showcase"]["kind"].clone()).unwrap_or_default()
    }
}

#[derive(Clone, Deserialize)]
pub struct TemplateItem {
    pub id: Uuid,
    pub brand_id: Option<Uuid>,
    #[serde(default)]
    pub theme_id: Option<Uuid>,
    /// An empty built-in to start from.
    #[serde(default)]
    pub plain: bool,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub main_type: Option<String>,
    #[serde(default)]
    pub builtin: bool,
    pub content: serde_json::Value,
}

#[derive(Clone, Deserialize)]
pub struct UploadedMedia {
    pub id: Uuid,
    pub mime: String,
}

/// Every brand, grouped by company (alphabetical), each company's default first.
pub async fn brands() -> Result<Vec<BrandItem>, String> {
    read(Request::get("/api/brands").send().await.map_err(network)?).await
}

pub async fn create_brand(body: &serde_json::Value) -> Result<BrandItem, String> {
    let resp = Request::post("/api/brands")
        .json(body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

/// The built-in templates for this main type, plus the brand's own saved ones.
pub async fn templates(
    brand: Option<Uuid>,
    main_type: MainType,
) -> Result<Vec<TemplateItem>, String> {
    let mut params = vec![
        ("kind", "interactive".to_string()),
        (
            "main_type",
            match main_type {
                MainType::Timeline => "timeline",
                MainType::Showcase => "showcase",
            }
            .to_string(),
        ),
    ];
    if let Some(brand) = brand {
        params.push(("brand_id", brand.to_string()));
    }
    let resp = Request::get("/api/templates")
        .query(params.iter().map(|(k, v)| (*k, v.as_str())))
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

/// Uploads one file to the media library.
pub async fn upload(file: &web_sys::File) -> Result<UploadedMedia, String> {
    let form = web_sys::FormData::new().map_err(|_| "Could not prepare the upload".to_string())?;
    form.append_with_blob_and_filename("file", file, &file.name())
        .map_err(|_| "Could not prepare the upload".to_string())?;
    let resp = Request::post("/api/media")
        .body(form)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    let mut stored: Vec<UploadedMedia> = read(resp).await?;
    stored
        .pop()
        .ok_or_else(|| "The server stored nothing".to_string())
}

/// Creates a frame; returns its slug.
pub async fn create_frame(body: &serde_json::Value) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Created {
        slug: String,
    }
    let resp = Request::post("/api/frames")
        .json(body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    Ok(read::<Created>(resp).await?.slug)
}

pub async fn delete_brand(id: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/brands/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

#[derive(Deserialize, Clone, PartialEq)]
pub struct MediaFile {
    pub id: Uuid,
    pub filename: String,
    pub mime: String,
    pub size_bytes: i64,
    #[serde(default)]
    pub only_deleted_frames: bool,
    #[serde(default)]
    pub template_asset: bool,
}

pub async fn media_files() -> Result<Vec<MediaFile>, String> {
    read(Request::get("/api/media").send().await.map_err(network)?).await
}

/// A whole frame as the editor loads it.
#[derive(Clone, Deserialize)]
pub struct FrameDoc {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub kind: FrameKind,
    #[serde(default)]
    pub brand_id: Option<Uuid>,
    #[serde(default)]
    pub theme_id: Option<Uuid>,
    #[serde(default)]
    pub brand_name: Option<String>,
    #[serde(default = "default_side")]
    pub width: u32,
    #[serde(default = "default_side")]
    pub height: u32,
    #[serde(default)]
    pub theme_outdated: bool,
    pub content: serde_json::Value,
}

pub async fn frame_by_slug(slug: &str) -> Result<FrameDoc, String> {
    let resp = Request::get(&format!("/api/play/{slug}"))
        .send()
        .await
        .map_err(network)?;
    if resp.status() == 404 {
        return Err("There is no frame at this address.".to_string());
    }
    read(resp).await
}

/// A save from the autosave outbox: the body is already written out.
pub async fn put_json(url: &str, body: String) -> Result<(), String> {
    let resp = Request::put(url)
        .header("content-type", "application/json")
        .body(body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn delete_media(id: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/media/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

/// "Save as template": copies a frame's content for reuse.
pub async fn save_template(
    frame: Uuid,
    name: &str,
    brand: Uuid,
    theme: Option<Uuid>,
) -> Result<(), String> {
    let resp = Request::post("/api/templates")
        .json(&serde_json::json!({
            "frame_id": frame, "name": name, "brand_id": brand, "theme_id": theme,
        }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

fn default_side() -> u32 {
    1920
}

// ---- Brands tab, templates tab ----

pub async fn brand(id: Uuid) -> Result<BrandItem, String> {
    read(
        Request::get(&format!("/api/brands/{id}"))
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

pub async fn duplicate_brand(id: Uuid) -> Result<BrandItem, String> {
    let resp = Request::post(&format!("/api/brands/{id}/duplicate"))
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

/// A frame made with a theme, and whether the theme has changed since.
#[derive(Clone, Deserialize)]
pub struct BrandFrame {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub theme_outdated: bool,
    #[serde(default)]
    pub preview: serde_json::Value,
}

pub async fn theme_frames(id: Uuid) -> Result<Vec<BrandFrame>, String> {
    read(
        Request::get(&format!("/api/themes/{id}/frames"))
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

/// Copies the theme's current look into the chosen frames.
pub async fn apply_theme(id: Uuid, frames: &[Uuid]) -> Result<(), String> {
    let resp = Request::post(&format!("/api/themes/{id}/apply"))
        .json(&serde_json::json!({ "frame_ids": frames }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

// ---- Themes ----

pub async fn themes(brand: Uuid) -> Result<Vec<ThemeItem>, String> {
    read(
        Request::get(&format!("/api/brands/{brand}/themes"))
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

/// The brand and theme built-in templates belong to.
#[derive(Clone, Deserialize, PartialEq)]
pub struct TemplateLook {
    pub brand_id: Uuid,
    pub theme_id: Uuid,
    pub theme: frames_core::Theme,
}

pub async fn template_look() -> Result<Option<TemplateLook>, String> {
    read(
        Request::get("/api/templates/look")
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

/// Every theme of every brand (the Brands tab draws a preview of each brand's default).
pub async fn all_themes() -> Result<Vec<ThemeItem>, String> {
    read(Request::get("/api/themes").send().await.map_err(network)?).await
}

pub async fn theme(id: Uuid) -> Result<ThemeItem, String> {
    read(
        Request::get(&format!("/api/themes/{id}"))
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

pub async fn create_theme(
    brand: Uuid,
    name: &str,
    from: Option<Uuid>,
) -> Result<ThemeItem, String> {
    let resp = Request::post(&format!("/api/brands/{brand}/themes"))
        .json(&serde_json::json!({ "name": name, "from": from }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

pub async fn update_theme(id: Uuid, body: &serde_json::Value) -> Result<ThemeItem, String> {
    let resp = Request::put(&format!("/api/themes/{id}"))
        .json(body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

pub async fn delete_theme(id: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/themes/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn set_default_theme(id: Uuid) -> Result<(), String> {
    let resp = Request::post(&format!("/api/themes/{id}/default"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn duplicate_theme(id: Uuid) -> Result<ThemeItem, String> {
    let resp = Request::post(&format!("/api/themes/{id}/duplicate"))
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

// ---- Companies (they only group brands) ----

#[derive(Clone, Deserialize, PartialEq)]
pub struct CompanyItem {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub default_brand_id: Option<Uuid>,
    #[serde(default)]
    pub brand_count: u32,
    #[serde(default)]
    pub frame_count: u32,
}

pub async fn companies() -> Result<Vec<CompanyItem>, String> {
    read(
        Request::get("/api/companies")
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

/// A new company with its first brand, which becomes the default.
pub async fn create_company(name: &str, brand_name: &str) -> Result<CompanyItem, String> {
    let resp = Request::post("/api/companies")
        .json(&serde_json::json!({ "name": name, "brand_name": brand_name }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

pub async fn update_company(id: Uuid, body: &serde_json::Value) -> Result<CompanyItem, String> {
    let resp = Request::put(&format!("/api/companies/{id}"))
        .json(body)
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

pub async fn delete_company(id: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/companies/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

/// A company and its brands (the default first), for pickers that group brands by company.
#[derive(Clone, PartialEq)]
pub struct BrandGroup {
    pub company: CompanyItem,
    pub brands: Vec<BrandItem>,
}

/// All brands grouped under their companies, companies in alphabetical order.
pub async fn brand_groups() -> Result<Vec<BrandGroup>, String> {
    let mut companies = companies().await?;
    let brands = brands().await?;
    companies.sort_by_key(|c| c.name.to_lowercase());
    Ok(companies
        .into_iter()
        .map(|company| {
            let mut own: Vec<BrandItem> = brands
                .iter()
                .filter(|b| b.company_id == Some(company.id))
                .cloned()
                .collect();
            own.sort_by_key(|b| (!b.is_default, b.name.to_lowercase()));
            BrandGroup {
                company,
                brands: own,
            }
        })
        .collect())
}

/// Moves a brand to another company. `new_default` is needed when it was its company's default.
pub async fn move_brand(id: Uuid, company: Uuid, new_default: Option<Uuid>) -> Result<(), String> {
    let resp = Request::post(&format!("/api/brands/{id}/move"))
        .json(&serde_json::json!({ "company_id": company, "new_default_brand_id": new_default }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

/// Switches a frame to another theme (of any brand).
pub async fn set_frame_theme(frame: Uuid, theme: Uuid) -> Result<(), String> {
    let resp = Request::put(&format!("/api/frames/{frame}"))
        .json(&serde_json::json!({ "theme_id": theme }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

/// Every template, for the Templates tab.
pub async fn all_templates(kind: &str) -> Result<Vec<TemplateItem>, String> {
    let resp = Request::get("/api/templates")
        .query([("scope", "all"), ("kind", kind)])
        .send()
        .await
        .map_err(network)?;
    read(resp).await
}

pub async fn template(id: Uuid) -> Result<TemplateItem, String> {
    read(
        Request::get(&format!("/api/templates/{id}"))
            .send()
            .await
            .map_err(network)?,
    )
    .await
}

pub async fn rename_template(id: Uuid, name: &str) -> Result<(), String> {
    let resp = Request::put(&format!("/api/templates/{id}"))
        .json(&serde_json::json!({ "name": name }))
        .map_err(network)?
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

pub async fn delete_template(id: Uuid) -> Result<(), String> {
    let resp = Request::delete(&format!("/api/templates/{id}"))
        .send()
        .await
        .map_err(network)?;
    check(resp).await.map(|_| ())
}

/// A place found by address search.
#[derive(Clone, Deserialize, serde::Serialize)]
pub struct Place {
    pub name: String,
    pub address: String,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub bounds: Option<[f64; 4]>,
    /// Whether the installed map data reaches this place.
    #[serde(default)]
    pub installed: bool,
}

pub async fn geocode(q: &str) -> Result<Vec<Place>, String> {
    let sent = Request::get("/api/geocode").query([("q", q)]).send();
    read(sent.await.map_err(network)?).await
}
