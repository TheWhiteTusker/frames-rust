use super::AppState;
use crate::{
    error::{AppError, Result},
    models::{Frame, FrameListItem, Template, FRAME_COLS, SUMMARY_COLS},
    routes::brands::{choose_look, load as load_brand},
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use frames_core::{
    DesignFrame, Extras, FrameKind, Interaction, InteractiveFrame, MainType, MAX_SIDE, MIN_SIDE,
};
use serde::Deserialize;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CreateFrame {
    #[serde(default)]
    pub name: String,
    pub kind: FrameKind,
    /// Required for interactive frames.
    pub main_type: Option<MainType>,
    /// Defaults to the default brand of the first company (unless `no_brand`).
    pub brand_id: Option<Uuid>,
    /// Defaults to the brand's default theme.
    pub theme_id: Option<Uuid>,
    /// Make a frame with no brand: the plain default look.
    #[serde(default)]
    pub no_brand: bool,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub interaction: Interaction,
    pub template_id: Option<Uuid>,
    /// Interactive only: one empty slide, no template ("Design it yourself").
    #[serde(default)]
    pub blank: bool,
    /// Attachment kinds items can carry (interactive frames only).
    #[serde(default)]
    pub extras: Extras,
}

#[derive(Deserialize)]
pub struct UpdateFrame {
    pub name: Option<String>,
    pub content: Option<serde_json::Value>,
    /// Switch to another theme (of any brand); the frame takes its look.
    pub theme_id: Option<Uuid>,
}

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
    let base = if slug.is_empty() { "frame" } else { slug };
    let suffix = &Uuid::new_v4().simple().to_string()[..6];
    format!("{base}-{suffix}")
}

#[derive(Deserialize)]
pub struct ListQuery {
    /// `interactive` or `design`.
    pub kind: Option<String>,
    /// `landscape`, `portrait` or `square`.
    pub shape: Option<String>,
    /// Case-insensitive match on the name.
    pub q: Option<String>,
}

/// The gallery list: every frame with a light preview (see migration 0004), never full content.
pub async fn list(
    State(s): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<FrameListItem>>> {
    let kind = q.kind.filter(|k| !k.is_empty());
    if let Some(k) = &kind {
        if !["interactive", "design"].contains(&k.as_str()) {
            return Err(AppError::bad_request("kind must be interactive or design"));
        }
    }
    let shape = q.shape.filter(|k| !k.is_empty());
    if let Some(sh) = &shape {
        if !["landscape", "portrait", "square"].contains(&sh.as_str()) {
            return Err(AppError::bad_request(
                "shape must be landscape, portrait or square",
            ));
        }
    }
    let name = q.q.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());

    // strpos (not LIKE) so a search for "50%" or "a_b" is taken literally.
    let rows = sqlx::query_as(&format!(
        "SELECT {SUMMARY_COLS}, frame_preview(content) AS preview FROM frames \
         WHERE deleted_at IS NULL \
           AND ($1::text IS NULL OR kind = $1) \
           AND ($2::text IS NULL \
                OR ($2 = 'landscape' AND width > height) \
                OR ($2 = 'portrait' AND height > width) \
                OR ($2 = 'square' AND width = height)) \
           AND ($3::text IS NULL OR strpos(lower(name), lower($3)) > 0) \
         ORDER BY updated_at DESC"
    ))
    .bind(kind)
    .bind(shape)
    .bind(name)
    .fetch_all(&s.pool)
    .await?;
    Ok(Json(rows))
}

/// A copy of a frame under a new name and slug.
pub async fn duplicate(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<(StatusCode, Json<Frame>)> {
    let name: String =
        sqlx::query_scalar("SELECT name FROM frames WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_one(&s.pool)
            .await?;
    let new_name = if name.is_empty() {
        name
    } else {
        format!("{name} copy")
    };
    let row = sqlx::query_as(&format!(
        "INSERT INTO frames (name, slug, kind, main_type, brand_id, theme_id, theme_version, \
                             theme_snapshot, width, height, interaction, content, schema_version, \
                             thumbnail_media_id) \
         SELECT $2, $3, kind, main_type, brand_id, theme_id, theme_version, \
                theme_snapshot, width, height, interaction, content, schema_version, \
                thumbnail_media_id \
         FROM frames WHERE id = $1 AND deleted_at IS NULL RETURNING {FRAME_COLS}"
    ))
    .bind(id)
    .bind(&new_name)
    .bind(slugify(&new_name))
    .fetch_one(&s.pool)
    .await?;
    Ok((StatusCode::CREATED, Json(row)))
}

pub async fn get(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<Json<Frame>> {
    let row = sqlx::query_as(&format!(
        "SELECT {FRAME_COLS} FROM frames WHERE id = $1 AND deleted_at IS NULL"
    ))
    .bind(id)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(row))
}

/// What the player loads: a frame by its public slug.
pub async fn by_slug(State(s): State<AppState>, Path(slug): Path<String>) -> Result<Json<Frame>> {
    let row = sqlx::query_as(&format!(
        "SELECT {FRAME_COLS} FROM frames WHERE slug = $1 AND deleted_at IS NULL"
    ))
    .bind(slug)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(row))
}

pub async fn create(
    State(s): State<AppState>,
    Json(req): Json<CreateFrame>,
) -> Result<(StatusCode, Json<Frame>)> {
    let sides = MIN_SIDE..=MAX_SIDE;
    if !sides.contains(&req.width) || !sides.contains(&req.height) {
        return Err(AppError::bad_request(format!(
            "width and height must be {MIN_SIDE} to {MAX_SIDE}"
        )));
    }

    // A template is copied, never shared: the new frame gets its own content.
    let mut template: Option<Template> = match req.template_id {
        Some(template_id) => Some(
            super::templates::find(&s.pool, template_id)
                .await
                .map_err(|_| AppError::bad_request("template not found"))?,
        ),
        None => None,
    };

    // The look is a snapshot of the theme, so editing a theme never changes a frame later. With no
    // brand the frame gets the plain default look. From a template with no brand chosen, the frame
    // takes the template's brand and theme.
    let look = if req.no_brand {
        None
    } else {
        match &template {
            Some(t) if req.brand_id.is_none() && req.theme_id.is_none() => match t.brand_id {
                Some(brand) => Some(choose_look(&s.pool, Some(brand), t.theme_id).await?),
                None => None,
            },
            _ => Some(choose_look(&s.pool, req.brand_id, req.theme_id).await?),
        }
    };
    let theme = look
        .as_ref()
        .map_or_else(frames_core::Theme::default, |l| l.theme.resolved.clone());

    // A built-in is built in the chosen look, so colours it takes from the theme match.
    if let Some(t) = template.as_mut().filter(|t| t.builtin) {
        if let Some(built) = super::templates::builtins_in(&s.pool, &theme)
            .await?
            .into_iter()
            .find(|b| b.id == t.id)
        {
            t.content = serde_json::to_value(&built.content)?;
        }
    }

    let (content, main_type) = match req.kind {
        FrameKind::Interactive => {
            let main_type = req.main_type.ok_or_else(|| {
                AppError::bad_request("main_type is required for interactive frames")
            })?;
            let mut frame = match template {
                Some(template) => serde_json::from_value::<InteractiveFrame>(template.content)?,
                None => InteractiveFrame::new(main_type, req.width, req.height, theme.clone()),
            };
            if frame.main_type() != main_type {
                return Err(AppError::bad_request("template does not match main_type"));
            }
            frame.width = req.width;
            frame.height = req.height;
            frame.interaction = req.interaction;
            frame.extras = req.extras;
            frame.theme = theme;
            frame.validate();
            if req.blank && req.template_id.is_none() {
                frame.deck = Some(Box::new(frames_core::Deck::blank(
                    req.width,
                    req.height,
                    frame.theme.clone(),
                )));
            }
            (serde_json::to_value(&frame)?, Some(main_type))
        }
        FrameKind::Design => {
            let mut frame = match template {
                Some(template) => serde_json::from_value::<DesignFrame>(template.content)?,
                None => DesignFrame::new(req.width, req.height, theme.clone()),
            };
            frame.width = req.width;
            frame.height = req.height;
            frame.theme = theme;
            frame.interaction = req.interaction;
            frame.validate();
            (serde_json::to_value(&frame)?, None)
        }
    };

    let snapshot = match &look {
        Some(l) => Some(serde_json::to_value(&l.theme.resolved)?),
        None => None,
    };
    // No name given: "Untitled", then "Untitled 2", "Untitled 3" (the lowest number not in use).
    let name = if req.name.trim().is_empty() {
        let used: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM frames WHERE deleted_at IS NULL AND name ~ '^Untitled( [0-9]+)?$'",
        )
        .fetch_all(&s.pool)
        .await?;
        let taken = |n: u32| {
            let wanted = if n == 1 {
                "Untitled".to_string()
            } else {
                format!("Untitled {n}")
            };
            used.contains(&wanted)
        };
        let n = (1..).find(|&n| !taken(n)).unwrap_or(1);
        if n == 1 {
            "Untitled".to_string()
        } else {
            format!("Untitled {n}")
        }
    } else {
        req.name.trim().to_string()
    };
    let row = sqlx::query_as(&format!(
        "INSERT INTO frames (name, slug, kind, main_type, brand_id, theme_id, theme_version, \
                             theme_snapshot, width, height, interaction, content) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12) RETURNING {FRAME_COLS}"
    ))
    .bind(&name)
    .bind(slugify(&name))
    .bind(req.kind.as_str())
    .bind(main_type.map(MainType::as_str))
    .bind(look.as_ref().map(|l| l.brand.id))
    .bind(look.as_ref().map(|l| l.theme.row.id))
    .bind(look.as_ref().map(|l| l.theme.row.version))
    .bind(snapshot)
    .bind(req.width as i32)
    .bind(req.height as i32)
    .bind(req.interaction.as_str())
    .bind(content)
    .fetch_one(&s.pool)
    .await?;
    // Built-in templates are not rows, so this notes only saved ones.
    if let Some(template) = req.template_id {
        sqlx::query("UPDATE templates SET used_at = now() WHERE id = $1")
            .bind(template)
            .execute(&s.pool)
            .await?;
    }
    Ok((StatusCode::CREATED, Json(row)))
}

/// Autosave target: the editor sends the whole content each time.
pub async fn update(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateFrame>,
) -> Result<Json<Frame>> {
    let kind: String =
        sqlx::query_scalar("SELECT kind FROM frames WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_one(&s.pool)
            .await?;

    let (mut content, mut width, mut height, mut interaction) = (None, None, None, None);
    if let Some(value) = req.content {
        if kind == FrameKind::Interactive.as_str() {
            let mut frame: InteractiveFrame = serde_json::from_value(value)?;
            frame.validate();
            width = Some(frame.width as i32);
            height = Some(frame.height as i32);
            interaction = Some(frame.interaction.as_str());
            content = Some(serde_json::to_value(&frame)?);
        } else {
            let mut frame: DesignFrame = serde_json::from_value(value)?;
            frame.validate();
            width = Some(frame.width as i32);
            height = Some(frame.height as i32);
            interaction = Some(frame.interaction.as_str());
            content = Some(serde_json::to_value(&frame)?);
        }
    }

    // Switching theme: the frame takes the theme's look (and its brand).
    let frame_theme: Option<Uuid> = sqlx::query_scalar("SELECT theme_id FROM frames WHERE id = $1")
        .bind(id)
        .fetch_one(&s.pool)
        .await?;
    let mut switch = None;
    if let Some(theme_id) = req.theme_id {
        let theme = crate::routes::themes::load(&s.pool, theme_id).await?;
        let brand = load_brand(&s.pool, theme.row.brand_id).await?;
        switch = Some((brand.id, theme));
    }

    // Saving a look identical to the theme's current one means the frame is up to date with it
    // (this is how "Apply" in the editor's Look panel clears "Theme updated").
    let mut synced = None;
    if switch.is_none() {
        if let (Some(saved), Some(theme_id)) = (&content, frame_theme) {
            if let Ok(theme) = crate::routes::themes::load(&s.pool, theme_id).await {
                if saved.get("theme") == Some(&serde_json::to_value(&theme.resolved)?) {
                    synced = Some(theme);
                }
            }
        }
    }
    let (brand_id, theme_id, version, snapshot, resolved) = match (&switch, &synced) {
        (Some((brand, t)), _) => (
            Some(*brand),
            Some(t.row.id),
            Some(t.row.version),
            Some(serde_json::to_value(&t.resolved)?),
            Some(serde_json::to_value(&t.resolved)?),
        ),
        (None, Some(t)) => (
            None,
            None,
            Some(t.row.version),
            Some(serde_json::to_value(&t.resolved)?),
            None,
        ),
        _ => (None, None, None, None, None),
    };

    let row = sqlx::query_as(&format!(
        "UPDATE frames SET name = COALESCE($2, name), \
         content = CASE WHEN $10::jsonb IS NULL THEN COALESCE($3, content) \
                        ELSE jsonb_set(COALESCE($3, content), '{{theme}}', $10) END, \
         width = COALESCE($4, width), height = COALESCE($5, height), \
         interaction = COALESCE($6, interaction), \
         brand_id = COALESCE($7, brand_id), theme_id = COALESCE($8, theme_id), \
         theme_version = COALESCE($9, theme_version), theme_snapshot = COALESCE($11, theme_snapshot), \
         updated_at = now() WHERE id = $1 AND deleted_at IS NULL RETURNING {FRAME_COLS}"
    ))
    .bind(id)
    .bind(req.name.as_deref().map(str::trim))
    .bind(content)
    .bind(width)
    .bind(height)
    .bind(interaction)
    .bind(brand_id)
    .bind(theme_id)
    .bind(version)
    .bind(resolved)
    .bind(snapshot)
    .fetch_one(&s.pool)
    .await?;
    Ok(Json(row))
}

/// Soft delete, so a frame on a screen can't vanish.
pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let done =
        sqlx::query("UPDATE frames SET deleted_at = now() WHERE id = $1 AND deleted_at IS NULL")
            .bind(id)
            .execute(&s.pool)
            .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found("frame not found"));
    }
    Ok(StatusCode::NO_CONTENT)
}
