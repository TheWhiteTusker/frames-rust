//! Themes: one complete look of a brand. Frames keep a snapshot of the resolved theme, so a theme
//! changing never alters a screen until someone applies the new version.

use super::{brands, AppState};
use crate::{
    error::{AppError, Result},
    models::{FrameListItem, ThemeOut, ThemeRow, SUMMARY_COLS, THEME_COLS},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use frames_core::ThemeDef;
use serde::Deserialize;
use sqlx::{types::Json as Js, PgPool};
use uuid::Uuid;

pub async fn load(pool: &PgPool, id: Uuid) -> Result<ThemeOut> {
    let row: ThemeRow = sqlx::query_as(&format!(
        "SELECT {THEME_COLS} FROM brand_themes WHERE id = $1"
    ))
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|_| AppError::not_found("theme not found"))?;
    let brand = brands::load(pool, row.brand_id).await?;
    Ok(ThemeOut::new(row, &brand))
}

pub async fn list(
    State(s): State<AppState>,
    Path(brand): Path<Uuid>,
) -> Result<Json<Vec<ThemeOut>>> {
    let brand = brands::load(&s.pool, brand).await?;
    let rows: Vec<ThemeRow> = sqlx::query_as(&format!(
        "SELECT {THEME_COLS} FROM brand_themes WHERE brand_id = $1 ORDER BY is_default DESC, created_at"
    ))
    .bind(brand.id)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(
        rows.into_iter().map(|r| ThemeOut::new(r, &brand)).collect(),
    ))
}

/// Every theme of every brand, default first within a brand (the Brands tab draws previews).
pub async fn all(State(s): State<AppState>) -> Result<Json<Vec<ThemeOut>>> {
    let brands: Vec<crate::models::Brand> =
        sqlx::query_as(&format!("SELECT {} FROM brands", crate::models::BRAND_COLS))
            .fetch_all(&s.pool)
            .await?;
    let rows: Vec<ThemeRow> = sqlx::query_as(&format!(
        "SELECT {THEME_COLS} FROM brand_themes ORDER BY is_default DESC, created_at"
    ))
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(
        rows.into_iter()
            .filter_map(|r| {
                let brand = brands.iter().find(|b| b.id == r.brand_id)?;
                Some(ThemeOut::new(r, brand))
            })
            .collect(),
    ))
}

pub async fn get(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<ThemeOut>> {
    Ok(Json(load(&s.pool, id).await?))
}

#[derive(Deserialize)]
pub struct CreateTheme {
    pub name: String,
    /// Copy this theme; by default, the brand's default theme.
    pub from: Option<Uuid>,
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(AppError::bad_request("theme name is required"));
    }
    Ok(())
}

pub async fn create(
    State(s): State<AppState>,
    Path(brand): Path<Uuid>,
    Json(input): Json<CreateTheme>,
) -> Result<(StatusCode, Json<ThemeOut>)> {
    check_name(&input.name)?;
    let brand = brands::load(&s.pool, brand).await?;
    let source = input.from.or(brand.default_theme_id);
    let tokens: Js<ThemeDef> = match source {
        Some(id) => {
            sqlx::query_scalar("SELECT tokens FROM brand_themes WHERE id = $1 AND brand_id = $2")
                .bind(id)
                .bind(brand.id)
                .fetch_one(&s.pool)
                .await
                .map_err(|_| AppError::bad_request("that theme belongs to a different brand"))?
        }
        None => Js(ThemeDef::from_palette(&brand.core())),
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO brand_themes (brand_id, name, tokens) VALUES ($1,$2,$3) RETURNING id",
    )
    .bind(brand.id)
    .bind(input.name.trim())
    .bind(tokens)
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(load(&s.pool, id).await?)))
}

#[derive(Deserialize)]
pub struct UpdateTheme {
    pub name: Option<String>,
    pub tokens: Option<ThemeDef>,
}

/// Autosave target of the theme editor. A change to the tokens bumps the version.
pub async fn update(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateTheme>,
) -> Result<Json<ThemeOut>> {
    if let Some(n) = &input.name {
        check_name(n)?;
    }
    let old = load(&s.pool, id).await?;
    if let Some(tokens) = &input.tokens {
        // Palette colours must be the brand's own.
        let brand = brands::load(&s.pool, old.row.brand_id).await?;
        if let Some(bad) = tokens
            .palette_ids()
            .into_iter()
            .find(|c| brand.core().color(*c).is_none())
        {
            return Err(AppError::bad_request(format!(
                "palette colour {bad} does not belong to this brand"
            )));
        }
    }
    let changed = input
        .tokens
        .as_ref()
        .is_some_and(|t| *t != old.row.tokens.0);
    sqlx::query(
        "UPDATE brand_themes SET name = COALESCE($2, name), tokens = COALESCE($3, tokens), \
         version = version + $4, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(input.name.as_deref().map(str::trim))
    .bind(input.tokens.map(Js))
    .bind(i32::from(changed))
    .execute(&s.pool)
    .await?;
    Ok(Json(load(&s.pool, id).await?))
}

/// A brand always keeps at least one theme. Frames that used this one keep their snapshot.
pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let theme = load(&s.pool, id).await?;
    let mut tx = s.pool.begin().await?;
    let others: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM brand_themes WHERE brand_id = $1 AND id <> $2 ORDER BY created_at",
    )
    .bind(theme.row.brand_id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let Some(next_default) = others.first() else {
        return Err(AppError::conflict(
            "the last theme of a brand can't be deleted",
        ));
    };
    sqlx::query("UPDATE brands SET default_theme_id = $2 WHERE id = $1 AND default_theme_id = $3")
        .bind(theme.row.brand_id)
        .bind(next_default)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM brand_themes WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn set_default(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<ThemeOut>> {
    let theme = load(&s.pool, id).await?;
    sqlx::query("UPDATE brands SET default_theme_id = $2, updated_at = now() WHERE id = $1")
        .bind(theme.row.brand_id)
        .bind(id)
        .execute(&s.pool)
        .await?;
    Ok(Json(load(&s.pool, id).await?))
}

pub async fn duplicate(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<ThemeOut>)> {
    let new: Uuid = sqlx::query_scalar(
        "INSERT INTO brand_themes (brand_id, name, tokens) \
         SELECT brand_id, name || ' copy', tokens FROM brand_themes WHERE id = $1 RETURNING id",
    )
    .bind(id)
    .fetch_one(&s.pool)
    .await
    .map_err(|_| AppError::not_found("theme not found"))?;
    Ok((StatusCode::CREATED, Json(load(&s.pool, new).await?)))
}

/// The frames using this theme, outdated ones first.
pub async fn frames(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<FrameListItem>>> {
    let rows = sqlx::query_as(&format!(
        "SELECT {SUMMARY_COLS}, frame_preview(content) AS preview FROM frames WHERE theme_id = $1 AND deleted_at IS NULL \
         ORDER BY theme_outdated DESC, updated_at DESC"
    ))
    .bind(id)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct Apply {
    pub frame_ids: Vec<Uuid>,
}

/// Copy the theme's current look into the chosen frames (its own frames only) and mark them up
/// to date. Returns how many were updated.
pub async fn apply(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<Apply>,
) -> Result<Json<serde_json::Value>> {
    let theme = load(&s.pool, id).await?;
    let resolved = serde_json::to_value(&theme.resolved)?;
    let done = sqlx::query(
        "UPDATE frames SET content = jsonb_set(content, '{theme}', $2::jsonb), theme_snapshot = $2, \
         theme_version = $3, updated_at = now() \
         WHERE theme_id = $1 AND id = ANY($4) AND deleted_at IS NULL",
    )
    .bind(id)
    .bind(resolved)
    .bind(theme.row.version)
    .bind(&req.frame_ids)
    .execute(&s.pool)
    .await?;
    Ok(Json(serde_json::json!({ "updated": done.rows_affected() })))
}
