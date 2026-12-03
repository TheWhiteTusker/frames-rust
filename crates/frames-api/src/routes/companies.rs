use super::{brands, AppState};
use crate::{
    error::{AppError, Result},
    models::{Company, COMPANY_COLS},
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    if slug.is_empty() {
        "company".into()
    } else {
        slug.to_string()
    }
}

pub async fn load(pool: &sqlx::PgPool, id: Uuid) -> Result<Company> {
    sqlx::query_as(&format!(
        "SELECT {COMPANY_COLS} FROM companies WHERE id = $1"
    ))
    .bind(id)
    .fetch_one(pool)
    .await
    .map_err(|_| AppError::not_found("company not found"))
}

pub async fn list(State(s): State<AppState>) -> Result<Json<Vec<Company>>> {
    let rows = sqlx::query_as(&format!(
        "SELECT {COMPANY_COLS} FROM companies ORDER BY name"
    ))
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn get(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Company>> {
    Ok(Json(load(&s.pool, id).await?))
}

#[derive(Deserialize)]
pub struct CreateCompany {
    pub name: String,
    pub logo_media_id: Option<Uuid>,
    /// The first brand's name; the company's name by default. It becomes the default brand.
    pub brand_name: Option<String>,
}

/// A new company starts with one brand that has one default theme.
pub async fn create(
    State(s): State<AppState>,
    Json(input): Json<CreateCompany>,
) -> Result<(StatusCode, Json<Company>)> {
    if input.name.trim().is_empty() {
        return Err(AppError::bad_request("company name is required"));
    }
    let base = slugify(&input.name);
    let mut tx = s.pool.begin().await?;
    let taken: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM companies WHERE slug = $1 OR slug LIKE $1 || '-%'",
    )
    .bind(&base)
    .fetch_one(&mut *tx)
    .await?;
    let slug = if taken == 0 {
        base
    } else {
        format!("{base}-{}", taken + 1)
    };
    let id: Uuid = sqlx::query_scalar(
        "INSERT INTO companies (name, slug, logo_media_id) VALUES ($1,$2,$3) RETURNING id",
    )
    .bind(input.name.trim())
    .bind(slug)
    .bind(input.logo_media_id)
    .fetch_one(&mut *tx)
    .await?;
    let brand_name = input
        .brand_name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| input.name.trim());
    brands::create_brand(&mut tx, id, brand_name, "", None, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(load(&s.pool, id).await?)))
}

#[derive(Deserialize)]
pub struct UpdateCompany {
    pub name: Option<String>,
    /// `Some(None)` is not expressible in JSON here; send `clear_logo` to remove it.
    pub logo_media_id: Option<Uuid>,
    #[serde(default)]
    pub clear_logo: bool,
    pub default_brand_id: Option<Uuid>,
}

pub async fn update(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateCompany>,
) -> Result<Json<Company>> {
    if input.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
        return Err(AppError::bad_request("company name is required"));
    }
    if let Some(brand) = input.default_brand_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM brands WHERE id = $1 AND company_id = $2)",
        )
        .bind(brand)
        .bind(id)
        .fetch_one(&s.pool)
        .await?;
        if !ok {
            return Err(AppError::bad_request(
                "that brand belongs to a different company",
            ));
        }
    }
    sqlx::query(
        "UPDATE companies SET name = COALESCE($2, name), \
         logo_media_id = CASE WHEN $5 THEN NULL ELSE COALESCE($3, logo_media_id) END, \
         default_brand_id = COALESCE($4, default_brand_id), updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(input.name.as_deref().map(str::trim))
    .bind(input.logo_media_id)
    .bind(input.default_brand_id)
    .bind(input.clear_logo)
    .execute(&s.pool)
    .await?;
    Ok(Json(load(&s.pool, id).await?))
}

/// A company can go only when it has a single brand and no frame uses it; the brand and its
/// themes and templates go with it.
pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let company = load(&s.pool, id).await?;
    if company.brand_count > 1 {
        return Err(AppError::conflict(format!(
            "{} still has {} brands. Move or delete them first",
            company.name, company.brand_count
        )));
    }
    if company.frame_count > 0 {
        return Err(AppError::conflict(format!(
            "its brand is used in {} frame{}",
            company.frame_count,
            if company.frame_count == 1 { "" } else { "s" }
        )));
    }
    let mut tx = s.pool.begin().await?;
    sqlx::query("UPDATE companies SET default_brand_id = NULL, logo_media_id = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    // Soft-deleted frames may still point at the brand.
    sqlx::query("UPDATE frames SET brand_id = NULL, theme_id = NULL WHERE brand_id IN (SELECT id FROM brands WHERE company_id = $1)")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "DELETE FROM templates WHERE brand_id IN (SELECT id FROM brands WHERE company_id = $1)",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE brands SET default_theme_id = NULL WHERE company_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM brands WHERE company_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM companies WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
