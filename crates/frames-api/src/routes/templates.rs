use super::{brands::choose_look, AppState};
use crate::{
    error::{AppError, Result},
    media_import,
    models::{Template, TEMPLATE_COLS},
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use frames_core::{
    builtin_templates, BuiltinTemplate, DesignFrame, FrameKind, InteractiveFrame, Theme,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct ListQuery {
    pub brand_id: Option<Uuid>,
    pub kind: Option<String>,
    pub main_type: Option<String>,
    /// `all` lists every template whatever its brand (the Templates tab); otherwise the built-ins
    /// and the brand's own saved ones (the creation wizard).
    pub scope: Option<String>,
}

#[derive(Deserialize)]
pub struct CreateTemplate {
    pub frame_id: Uuid,
    pub name: String,
    pub brand_id: Option<Uuid>,
    /// Defaults to the brand's default theme.
    pub theme_id: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct UpdateTemplate {
    pub name: Option<String>,
    pub content: Option<serde_json::Value>,
}

/// The built-ins in a given theme, with the pictures imported so far.
pub async fn builtins_in(pool: &PgPool, theme: &Theme) -> Result<Vec<BuiltinTemplate>> {
    let media = media_import::imported(pool).await?;
    Ok(builtin_templates(theme, &|url| media.get(url).copied()))
}

fn is_builtin(id: Uuid) -> bool {
    builtin_templates(&Theme::default(), &|_| None)
        .iter()
        .any(|t| t.id == id)
}

/// Every built-in in the shape of a stored template, belonging to the template brand.
async fn builtin_rows(pool: &PgPool) -> Result<Vec<Template>> {
    let look = builtin_look(pool).await?;
    let theme = look.as_ref().map(|l| l.theme.clone()).unwrap_or_default();
    builtins_in(pool, &theme)
        .await?
        .into_iter()
        .map(|t| {
            Ok(Template {
                id: t.id,
                brand_id: look.as_ref().map(|l| l.brand_id),
                theme_id: look.as_ref().map(|l| l.theme_id),
                name: t.name,
                kind: FrameKind::Interactive.as_str().to_string(),
                main_type: Some(t.main_type.as_str().to_string()),
                content: serde_json::to_value(&t.content)?,
                preview_media_id: None,
                source_frame_id: None,
                builtin: true,
                plain: t.plain,
                created_at: time::OffsetDateTime::UNIX_EPOCH,
            })
        })
        .collect()
}

/// One template, whether built in or saved.
pub async fn find(pool: &PgPool, id: Uuid) -> Result<Template> {
    if is_builtin(id) {
        if let Some(t) = builtin_rows(pool).await?.into_iter().find(|t| t.id == id) {
            return Ok(t);
        }
    }
    Ok(sqlx::query_as(&format!(
        "SELECT {TEMPLATE_COLS} FROM templates WHERE id = $1"
    ))
    .bind(id)
    .fetch_one(pool)
    .await?)
}

/// Built-ins first, then the saved ones, the most recently used first.
pub async fn list(
    State(s): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Template>>> {
    let all = q.scope.as_deref() == Some("all");
    let wanted_kind = q
        .kind
        .as_deref()
        .is_none_or(|k| k == FrameKind::Interactive.as_str());
    let mut all_rows = Vec::new();
    if wanted_kind {
        all_rows = builtin_rows(&s.pool).await?;
        all_rows.retain(|t| {
            q.main_type
                .as_deref()
                .is_none_or(|m| t.main_type.as_deref() == Some(m))
        });
    }
    let rows: Vec<Template> = sqlx::query_as(&format!(
        "SELECT {TEMPLATE_COLS} FROM templates \
         WHERE ($4 OR brand_id = $1) \
           AND ($2::text IS NULL OR kind = $2) \
           AND ($3::text IS NULL OR main_type = $3) \
         ORDER BY used_at DESC NULLS LAST, created_at DESC"
    ))
    .bind(q.brand_id)
    .bind(q.kind)
    .bind(q.main_type)
    .bind(all)
    .fetch_all(&s.pool)
    .await?;
    all_rows.extend(rows);
    Ok(Json(all_rows))
}

pub async fn get(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Template>> {
    Ok(Json(find(&s.pool, id).await?))
}

/// "Save as template": copies an existing frame's content, under a brand and one of its themes.
pub async fn create(
    State(s): State<AppState>,
    Json(req): Json<CreateTemplate>,
) -> Result<(StatusCode, Json<Template>)> {
    if req.name.trim().is_empty() {
        return Err(AppError::bad_request("template name is required"));
    }
    let brand = req
        .brand_id
        .ok_or_else(|| AppError::bad_request("choose a brand for the template"))?;
    let look = choose_look(&s.pool, Some(brand), req.theme_id).await?;
    let row = sqlx::query_as(&format!(
        "INSERT INTO templates (brand_id, theme_id, name, kind, main_type, content, source_frame_id) \
         SELECT $2, $3, $4, kind, main_type, content, id FROM frames \
         WHERE id = $1 AND deleted_at IS NULL RETURNING {TEMPLATE_COLS}"
    ))
    .bind(req.frame_id)
    .bind(look.brand.id)
    .bind(look.theme.row.id)
    .bind(req.name.trim())
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

/// Rename a template or save edits to its content. Built-in templates are read-only.
pub async fn update(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateTemplate>,
) -> Result<Json<Template>> {
    if is_builtin(id) {
        return Err(AppError::bad_request("built-in templates are read-only"));
    }
    let kind: String = sqlx::query_scalar("SELECT kind FROM templates WHERE id = $1")
        .bind(id)
        .fetch_one(&s.pool)
        .await?;
    if req.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err(AppError::bad_request("template name is required"));
    }
    let content = match req.content {
        Some(value) if kind == FrameKind::Design.as_str() => {
            let mut frame: DesignFrame = serde_json::from_value(value)?;
            frame.validate();
            Some(serde_json::to_value(&frame)?)
        }
        Some(value) => {
            let mut frame: InteractiveFrame = serde_json::from_value(value)?;
            frame.validate();
            Some(serde_json::to_value(&frame)?)
        }
        None => None,
    };
    let row = sqlx::query_as(&format!(
        "UPDATE templates SET name = COALESCE($2, name), content = COALESCE($3, content), \
         updated_at = now() WHERE id = $1 RETURNING {TEMPLATE_COLS}"
    ))
    .bind(id)
    .bind(req.name.as_deref().map(str::trim))
    .bind(content)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(row))
}

pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let done = sqlx::query("DELETE FROM templates WHERE id = $1")
        .bind(id)
        .execute(&s.pool)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found(
            "template not found, or built in and read-only",
        ));
    }
    Ok(StatusCode::NO_CONTENT)
}

const TEMPLATE_BRAND: &str = "builtin_template_brand_id";

/// The brand built-in templates belong to, if it is set and still exists.
pub async fn template_brand(pool: &PgPool) -> sqlx::Result<Option<Uuid>> {
    let value: Option<String> = sqlx::query_scalar("SELECT value FROM app_settings WHERE key = $1")
        .bind(TEMPLATE_BRAND)
        .fetch_optional(pool)
        .await?;
    let Some(id) = value.and_then(|v| Uuid::parse_str(&v).ok()) else {
        return Ok(None);
    };
    sqlx::query_scalar("SELECT id FROM brands WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}

/// The look built-in templates have, read from the brand as it is now.
#[derive(Serialize)]
pub struct TemplateLook {
    pub brand_id: Uuid,
    pub theme_id: Uuid,
    pub theme: Theme,
}

/// The template brand's default theme. `None` (with a warning) if the setting or the brand is
/// missing; callers then use the neutral theme.
pub async fn builtin_look(pool: &PgPool) -> Result<Option<TemplateLook>> {
    let Some(brand) = template_brand(pool).await? else {
        tracing::warn!("{TEMPLATE_BRAND} names no brand; templates use the neutral theme");
        return Ok(None);
    };
    match choose_look(pool, Some(brand), None).await {
        Ok(look) => Ok(Some(TemplateLook {
            brand_id: brand,
            theme_id: look.theme.row.id,
            theme: look.theme.resolved,
        })),
        Err(e) => {
            tracing::warn!(
                "template brand {brand} cannot be used ({}); templates use the neutral theme",
                e.message
            );
            Ok(None)
        }
    }
}

/// `GET /api/templates/look`: null when there is no template brand.
pub async fn look(State(s): State<AppState>) -> Result<Json<Option<TemplateLook>>> {
    Ok(Json(builtin_look(&s.pool).await?))
}
