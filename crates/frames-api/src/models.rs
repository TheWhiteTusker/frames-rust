use frames_core::{BrandFonts, Logo, PaletteColor, ResolvedTheme, ThemeDef};
use serde::{Deserialize, Serialize};
use sqlx::{types::Json, FromRow};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Serialize, FromRow)]
pub struct Company {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub logo_media_id: Option<Uuid>,
    pub default_brand_id: Option<Uuid>,
    pub external_ref: Option<String>,
    pub default_brand_name: Option<String>,
    pub brand_count: i32,
    pub frame_count: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

pub const COMPANY_COLS: &str = "id, name, slug, logo_media_id, default_brand_id, external_ref, \
     (SELECT b.name FROM brands b WHERE b.id = companies.default_brand_id) AS default_brand_name, \
     (SELECT count(*) FROM brands b WHERE b.company_id = companies.id)::int AS brand_count, \
     (SELECT count(*) FROM frames f JOIN brands b ON b.id = f.brand_id \
        WHERE b.company_id = companies.id AND f.deleted_at IS NULL)::int AS frame_count, \
     created_at, updated_at";

/// A brand: the identity shared by its themes.
#[derive(Serialize, FromRow)]
pub struct Brand {
    pub id: Uuid,
    pub company_id: Uuid,
    pub name: String,
    pub tagline: String,
    pub palette: Json<Vec<PaletteColor>>,
    pub logos: Json<Vec<Logo>>,
    pub fonts: Json<BrandFonts>,
    pub default_theme_id: Option<Uuid>,
    /// The company's default brand.
    pub is_default: bool,
    pub theme_count: i32,
    /// How many frames were made with this brand.
    pub used_in: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

pub const BRAND_COLS: &str = "id, company_id, name, tagline, palette, logos, fonts, default_theme_id, \
     EXISTS (SELECT 1 FROM companies c WHERE c.default_brand_id = brands.id) AS is_default, \
     (SELECT count(*) FROM brand_themes t WHERE t.brand_id = brands.id)::int AS theme_count, \
     (SELECT count(*) FROM frames f WHERE f.brand_id = brands.id AND f.deleted_at IS NULL)::int AS used_in, \
     created_at, updated_at";

impl Brand {
    /// What a theme needs from this brand to resolve its colours and fonts.
    pub fn core(&self) -> frames_core::Brand {
        frames_core::Brand {
            name: self.name.clone(),
            tagline: self.tagline.clone(),
            palette: self.palette.0.clone(),
            logos: self.logos.0.clone(),
            fonts: self.fonts.0.clone(),
        }
    }
}

/// A theme row, as stored.
#[derive(Serialize, FromRow)]
pub struct ThemeRow {
    pub id: Uuid,
    pub brand_id: Uuid,
    pub name: String,
    pub tokens: Json<ThemeDef>,
    /// Goes up whenever the theme, or a palette colour it uses, changes.
    pub version: i32,
    /// The brand's default theme.
    pub is_default: bool,
    pub used_in: i32,
    /// Frames on an older version of this theme.
    pub outdated_in: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

pub const THEME_COLS: &str = "id, brand_id, name, tokens, version, \
     EXISTS (SELECT 1 FROM brands b WHERE b.default_theme_id = brand_themes.id) AS is_default, \
     (SELECT count(*) FROM frames f WHERE f.theme_id = brand_themes.id AND f.deleted_at IS NULL)::int AS used_in, \
     (SELECT count(*) FROM frames f WHERE f.theme_id = brand_themes.id AND f.deleted_at IS NULL \
        AND COALESCE(f.theme_version, 0) < brand_themes.version)::int AS outdated_in, \
     created_at, updated_at";

/// A theme with every colour filled in, which is what the renderer uses.
#[derive(Serialize)]
pub struct ThemeOut {
    #[serde(flatten)]
    pub row: ThemeRow,
    pub resolved: ResolvedTheme,
}

impl ThemeOut {
    pub fn new(row: ThemeRow, brand: &Brand) -> Self {
        let mut resolved = row.tokens.resolve(&brand.core());
        resolved.brand_name = brand.name.clone();
        Self { row, resolved }
    }
}

macro_rules! summary_fields {
    () => {
        "id, name, slug, kind, main_type, \
     (SELECT b.company_id FROM brands b WHERE b.id = frames.brand_id) AS company_id, brand_id, theme_id, \
     (SELECT b.name FROM brands b WHERE b.id = frames.brand_id) AS brand_name, \
     (SELECT t.name FROM brand_themes t WHERE t.id = frames.theme_id) AS theme_name, \
     width, height, interaction, thumbnail_media_id, \
     (theme_id IS NOT NULL AND COALESCE(theme_version, 0) < \
        COALESCE((SELECT t.version FROM brand_themes t WHERE t.id = frames.theme_id), 0)) AS theme_outdated, \
     created_at, updated_at"
    };
}

#[derive(Serialize, FromRow)]
pub struct FrameSummary {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub kind: String,
    pub main_type: Option<String>,
    /// Derived from the frame's brand; none when the frame has no brand.
    pub company_id: Option<Uuid>,
    pub brand_id: Option<Uuid>,
    pub theme_id: Option<Uuid>,
    pub brand_name: Option<String>,
    pub theme_name: Option<String>,
    pub width: i32,
    pub height: i32,
    pub interaction: String,
    pub thumbnail_media_id: Option<Uuid>,
    /// The frame's theme has changed since the frame's look was copied from it.
    pub theme_outdated: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
pub struct Frame {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub summary: FrameSummary,
    pub content: serde_json::Value,
    pub schema_version: i32,
}

/// A frame as the gallery lists it: the summary plus a light preview of its content.
#[derive(Serialize, FromRow)]
pub struct FrameListItem {
    #[sqlx(flatten)]
    #[serde(flatten)]
    pub summary: FrameSummary,
    pub preview: serde_json::Value,
}

pub const SUMMARY_COLS: &str = summary_fields!();
pub const FRAME_COLS: &str = concat!(summary_fields!(), ", content, schema_version");

#[derive(Serialize, FromRow)]
pub struct Template {
    pub id: Uuid,
    /// Every template has a brand and theme; empty only when that theme was deleted, or there is
    /// no template brand for a built-in.
    pub brand_id: Option<Uuid>,
    pub theme_id: Option<Uuid>,
    pub name: String,
    pub kind: String,
    pub main_type: Option<String>,
    pub content: serde_json::Value,
    pub preview_media_id: Option<Uuid>,
    pub source_frame_id: Option<Uuid>,
    /// Built-in templates are read-only.
    pub builtin: bool,
    /// An empty built-in to start from.
    #[sqlx(default)]
    pub plain: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

pub const TEMPLATE_COLS: &str = "id, brand_id, theme_id, name, kind, main_type, content, \
     preview_media_id, source_frame_id, builtin, created_at";

#[derive(Serialize, FromRow)]
pub struct MediaMeta {
    pub id: Uuid,
    pub filename: String,
    pub mime: String,
    pub size_bytes: i64,
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub duration_ms: Option<i32>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// Came in with an imported template.
    pub template_asset: bool,
}

pub const MEDIA_COLS: &str =
    "id, filename, mime, size_bytes, width, height, duration_ms, created_at, template_asset";

#[derive(Serialize, Deserialize, Clone)]
pub struct FrameRef {
    pub id: Uuid,
    pub slug: String,
    pub player_url: String,
}
