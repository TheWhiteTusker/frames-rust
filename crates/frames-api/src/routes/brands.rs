//! Brands: the identity (palette, logos, fonts) shared by a company's themes.

use super::AppState;
use crate::{
    error::{AppError, Result},
    models::{Brand, FrameListItem, ThemeOut, ThemeRow, BRAND_COLS, SUMMARY_COLS, THEME_COLS},
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use frames_core::{BrandFonts, Logo, PaletteColor, ThemeDef, BUNDLED_FONTS};
use serde::Deserialize;
use sqlx::{types::Json as Js, PgConnection, PgPool};
use uuid::Uuid;

pub async fn load(pool: &PgPool, id: Uuid) -> Result<Brand> {
    sqlx::query_as(&format!("SELECT {BRAND_COLS} FROM brands WHERE id = $1"))
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|_| AppError::not_found("brand not found"))
}

/// Create a brand with one default theme, in the caller's transaction. The company's first brand
/// becomes its default.
pub async fn create_brand(
    conn: &mut PgConnection,
    company: Uuid,
    name: &str,
    tagline: &str,
    palette: Option<Vec<PaletteColor>>,
    fonts: Option<BrandFonts>,
) -> Result<Uuid> {
    let palette = palette.unwrap_or_else(frames_core::Brand::starter_palette);
    let fonts = fonts.unwrap_or_default();
    let core = frames_core::Brand {
        palette: palette.clone(),
        fonts: fonts.clone(),
        ..frames_core::Brand::default()
    };
    let brand: Uuid = sqlx::query_scalar(
        "INSERT INTO brands (company_id, name, tagline, palette, fonts) \
         VALUES ($1,$2,$3,$4,$5) RETURNING id",
    )
    .bind(company)
    .bind(name.trim())
    .bind(tagline)
    .bind(Js(&palette))
    .bind(Js(&fonts))
    .fetch_one(&mut *conn)
    .await?;
    let theme: Uuid = sqlx::query_scalar(
        "INSERT INTO brand_themes (brand_id, name, tokens) VALUES ($1, 'Default', $2) RETURNING id",
    )
    .bind(brand)
    .bind(Js(ThemeDef::from_palette(&core)))
    .fetch_one(&mut *conn)
    .await?;
    sqlx::query("UPDATE brands SET default_theme_id = $2 WHERE id = $1")
        .bind(brand)
        .bind(theme)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "UPDATE companies SET default_brand_id = $2 WHERE id = $1 AND default_brand_id IS NULL",
    )
    .bind(company)
    .bind(brand)
    .execute(&mut *conn)
    .await?;
    Ok(brand)
}

/// The brand and theme a new frame gets. Anything left out is the default one (the first
/// company's default brand, then that brand's default theme), and a theme must belong to its brand.
pub struct Look {
    pub brand: Brand,
    pub theme: ThemeOut,
}

pub async fn choose_look(pool: &PgPool, brand: Option<Uuid>, theme: Option<Uuid>) -> Result<Look> {
    let brand_id = match brand {
        Some(id) => id,
        None => sqlx::query_scalar(
            "SELECT default_brand_id FROM companies WHERE default_brand_id IS NOT NULL \
             ORDER BY name LIMIT 1",
        )
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::bad_request("there is no brand yet"))?,
    };
    let brand = load(pool, brand_id)
        .await
        .map_err(|_| AppError::bad_request("brand not found"))?;
    let theme_id = theme
        .or(brand.default_theme_id)
        .ok_or_else(|| AppError::bad_request("the brand has no theme"))?;
    let row: ThemeRow = sqlx::query_as(&format!(
        "SELECT {THEME_COLS} FROM brand_themes WHERE id = $1"
    ))
    .bind(theme_id)
    .fetch_one(pool)
    .await
    .map_err(|_| AppError::bad_request("theme not found"))?;
    if row.brand_id != brand.id {
        return Err(AppError::bad_request(
            "that theme belongs to a different brand",
        ));
    }
    Ok(Look {
        theme: ThemeOut::new(row, &brand),
        brand,
    })
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub company: Option<Uuid>,
}

/// Brands grouped by company (alphabetical), each company's default first; `?company=` limits it.
pub async fn list(
    State(s): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Brand>>> {
    let rows = sqlx::query_as(&format!(
        "SELECT {BRAND_COLS} FROM brands WHERE ($1::uuid IS NULL OR company_id = $1) \
         ORDER BY (SELECT c.name FROM companies c WHERE c.id = brands.company_id), is_default DESC, name"
    ))
    .bind(q.company)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

pub async fn get(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Brand>> {
    Ok(Json(load(&s.pool, id).await?))
}

#[derive(Deserialize)]
pub struct CreateBrand {
    pub company_id: Uuid,
    pub name: String,
    #[serde(default)]
    pub tagline: String,
    pub palette: Option<Vec<PaletteColor>>,
    pub fonts: Option<BrandFonts>,
}

fn check_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(AppError::bad_request("brand name is required"));
    }
    Ok(())
}

fn check_fonts(fonts: &BrandFonts) -> Result<()> {
    for f in [&fonts.heading, &fonts.body] {
        if !BUNDLED_FONTS.contains(&f.as_str()) {
            return Err(AppError::bad_request(format!("{f} is not a bundled font")));
        }
    }
    Ok(())
}

pub async fn create(
    State(s): State<AppState>,
    Json(input): Json<CreateBrand>,
) -> Result<(StatusCode, Json<Brand>)> {
    check_name(&input.name)?;
    if let Some(f) = &input.fonts {
        check_fonts(f)?;
    }
    let mut tx = s.pool.begin().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM companies WHERE id = $1)")
        .bind(input.company_id)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(AppError::bad_request("company not found"));
    }
    let id = create_brand(
        &mut tx,
        input.company_id,
        &input.name,
        &input.tagline,
        input.palette,
        input.fonts,
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(load(&s.pool, id).await?)))
}

#[derive(Deserialize)]
pub struct UpdateBrand {
    pub name: Option<String>,
    pub tagline: Option<String>,
    pub palette: Option<Vec<PaletteColor>>,
    pub logos: Option<Vec<Logo>>,
    pub fonts: Option<BrandFonts>,
}

/// Saving the identity bumps the version of every theme it changes: a palette colour whose hex
/// changed bumps the themes using it, and new fonts or logos bump all of the brand's themes.
pub async fn update(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<UpdateBrand>,
) -> Result<Json<Brand>> {
    if let Some(n) = &input.name {
        check_name(n)?;
    }
    if let Some(f) = &input.fonts {
        check_fonts(f)?;
    }
    let old = load(&s.pool, id).await?;
    let mut tx = s.pool.begin().await?;

    let mut bump_all = false;
    let mut bump_ids: Vec<Uuid> = Vec::new();
    if let Some(palette) = &input.palette {
        let mut seen = std::collections::HashSet::new();
        if !palette.iter().all(|c| seen.insert(c.id)) {
            return Err(AppError::bad_request("palette colours need unique ids"));
        }
        // A colour that a theme still uses can't be deleted.
        let themes: Vec<(String, Js<ThemeDef>)> =
            sqlx::query_as("SELECT name, tokens FROM brand_themes WHERE brand_id = $1")
                .bind(id)
                .fetch_all(&mut *tx)
                .await?;
        for gone in old
            .palette
            .iter()
            .filter(|c| !palette.iter().any(|n| n.id == c.id))
        {
            let users: Vec<&str> = themes
                .iter()
                .filter(|(_, t)| t.palette_ids().contains(&gone.id))
                .map(|(n, _)| n.as_str())
                .collect();
            if !users.is_empty() {
                return Err(AppError::conflict(format!(
                    "{} is used by the theme{}: {}",
                    gone.name,
                    if users.len() == 1 { "" } else { "s" },
                    users.join(", ")
                )));
            }
        }
        for new in palette {
            if old
                .palette
                .iter()
                .any(|o| o.id == new.id && o.hex != new.hex)
            {
                bump_ids.push(new.id);
            }
        }
    }
    if input.fonts.as_ref().is_some_and(|f| *f != old.fonts.0)
        || input.logos.as_ref().is_some_and(|l| *l != old.logos.0)
    {
        bump_all = true;
    }

    sqlx::query(
        "UPDATE brands SET name = COALESCE($2, name), tagline = COALESCE($3, tagline), \
         palette = COALESCE($4, palette), logos = COALESCE($5, logos), fonts = COALESCE($6, fonts), \
         updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(input.name.as_deref().map(str::trim))
    .bind(input.tagline)
    .bind(input.palette.map(Js))
    .bind(input.logos.map(Js))
    .bind(input.fonts.map(Js))
    .execute(&mut *tx)
    .await?;

    if bump_all {
        sqlx::query(
            "UPDATE brand_themes SET version = version + 1, updated_at = now() WHERE brand_id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    } else {
        for colour in bump_ids {
            sqlx::query(
                "UPDATE brand_themes SET version = version + 1, updated_at = now() \
                 WHERE brand_id = $1 AND strpos(tokens::text, $2) > 0",
            )
            .bind(id)
            .bind(colour.to_string())
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(Json(load(&s.pool, id).await?))
}

/// Frames keep their own snapshot of the look, so they are detached (no brand or theme), not
/// blocked. The brand's own templates go with it. The last brand of a company stays, and so does
/// its default brand until another one is made the default.
pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let brand = load(&s.pool, id).await?;
    let mut tx = s.pool.begin().await?;
    let others: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM brands WHERE company_id = $1 AND id <> $2 ORDER BY created_at",
    )
    .bind(brand.company_id)
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    if others.is_empty() {
        return Err(AppError::conflict(
            "the last brand of a company can't be deleted",
        ));
    }
    if brand.is_default {
        return Err(AppError::conflict(
            "this is the company's default brand: choose another default brand first",
        ));
    }
    sqlx::query("UPDATE frames SET brand_id = NULL, theme_id = NULL WHERE brand_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM templates WHERE brand_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE brands SET default_theme_id = NULL WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM brands WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Exactly one brand per company is the default; the wizard preselects it.
pub async fn set_default(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Brand>> {
    let brand = load(&s.pool, id).await?;
    sqlx::query("UPDATE companies SET default_brand_id = $2, updated_at = now() WHERE id = $1")
        .bind(brand.company_id)
        .bind(id)
        .execute(&s.pool)
        .await?;
    Ok(Json(load(&s.pool, id).await?))
}

/// A copy of a brand with all its themes, under a new name (never the default).
pub async fn duplicate(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Brand>)> {
    let old = load(&s.pool, id).await?;
    let mut tx = s.pool.begin().await?;
    let new: Uuid = sqlx::query_scalar(
        "INSERT INTO brands (company_id, name, tagline, palette, logos, fonts) \
         SELECT company_id, name || ' copy', tagline, palette, logos, fonts FROM brands \
         WHERE id = $1 RETURNING id",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let themes: Vec<(Uuid, String, Js<ThemeDef>)> = sqlx::query_as(
        "SELECT id, name, tokens FROM brand_themes WHERE brand_id = $1 ORDER BY created_at",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    for (theme_id, name, tokens) in themes {
        let copy: Uuid = sqlx::query_scalar(
            "INSERT INTO brand_themes (brand_id, name, tokens) VALUES ($1,$2,$3) RETURNING id",
        )
        .bind(new)
        .bind(name)
        .bind(tokens)
        .fetch_one(&mut *tx)
        .await?;
        if Some(theme_id) == old.default_theme_id {
            sqlx::query("UPDATE brands SET default_theme_id = $2 WHERE id = $1")
                .bind(new)
                .bind(copy)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(load(&s.pool, new).await?)))
}

/// The frames made with this brand (any of its themes), outdated ones first.
pub async fn frames(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<FrameListItem>>> {
    let rows = sqlx::query_as(&format!(
        "SELECT {SUMMARY_COLS}, frame_preview(content) AS preview FROM frames WHERE brand_id = $1 AND deleted_at IS NULL \
         ORDER BY theme_outdated DESC, updated_at DESC"
    ))
    .bind(id)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

#[derive(Deserialize)]
pub struct MoveBrand {
    pub company_id: Uuid,
    /// Required when the brand is its company's default and the company has other brands: the one
    /// that takes over as default there.
    pub new_default_brand_id: Option<Uuid>,
}

/// Move a brand to another company. Its themes and frames come along. A company never ends up
/// without a brand or without a default.
pub async fn move_to_company(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(input): Json<MoveBrand>,
) -> Result<Json<Brand>> {
    let brand = load(&s.pool, id).await?;
    if brand.company_id == input.company_id {
        return Ok(Json(brand));
    }
    let mut tx = s.pool.begin().await?;
    let target: Option<Option<Uuid>> =
        sqlx::query_scalar("SELECT default_brand_id FROM companies WHERE id = $1")
            .bind(input.company_id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(target_default) = target else {
        return Err(AppError::bad_request("company not found"));
    };
    let siblings: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM brands WHERE company_id = $1 AND id <> $2")
            .bind(brand.company_id)
            .bind(id)
            .fetch_all(&mut *tx)
            .await?;
    if siblings.is_empty() {
        return Err(AppError::conflict(
            "a company's only brand can't be moved away; add another brand first",
        ));
    }
    if brand.is_default {
        let Some(next) = input.new_default_brand_id else {
            return Err(AppError::bad_request(
                "this is the company's default brand: say which brand becomes its default",
            ));
        };
        if !siblings.contains(&next) {
            return Err(AppError::bad_request(
                "the new default must be another brand of the old company",
            ));
        }
        sqlx::query("UPDATE companies SET default_brand_id = $2, updated_at = now() WHERE id = $1")
            .bind(brand.company_id)
            .bind(next)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE brands SET company_id = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(input.company_id)
        .execute(&mut *tx)
        .await?;
    if target_default.is_none() {
        sqlx::query("UPDATE companies SET default_brand_id = $2 WHERE id = $1")
            .bind(input.company_id)
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(load(&s.pool, id).await?))
}
