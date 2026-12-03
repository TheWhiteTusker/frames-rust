use super::AppState;
use crate::{
    error::{AppError, Result},
    models::FrameRef,
    services::Screen,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct PushRequest {
    pub screen_id: String,
}

#[derive(Serialize)]
pub struct PushResponse {
    pub player_url: String,
}

/// Screens from the provider, with what each is showing taken from our own publications log.
pub async fn list(State(s): State<AppState>) -> Result<Json<Vec<Screen>>> {
    let mut screens = s.screens.list_screens().await?;
    let showing: Vec<(String, Uuid)> = sqlx::query_as(
        "SELECT p.screen_ref, p.frame_id FROM publications p \
         JOIN frames f ON f.id = p.frame_id \
         WHERE p.removed_at IS NULL AND f.deleted_at IS NULL",
    )
    .fetch_all(&s.pool)
    .await?;
    for screen in &mut screens {
        screen.now_showing = showing
            .iter()
            .find(|(screen_ref, _)| *screen_ref == screen.id)
            .map(|(_, frame_id)| *frame_id);
    }
    Ok(Json(screens))
}

pub async fn push(
    State(s): State<AppState>,
    Path(frame_id): Path<Uuid>,
    Json(req): Json<PushRequest>,
) -> Result<Json<PushResponse>> {
    if !s
        .screens
        .list_screens()
        .await?
        .iter()
        .any(|x| x.id == req.screen_id)
    {
        return Err(AppError::bad_request("unknown screen"));
    }
    let slug: String =
        sqlx::query_scalar("SELECT slug FROM frames WHERE id = $1 AND deleted_at IS NULL")
            .bind(frame_id)
            .fetch_one(&s.pool)
            .await?;
    let frame = FrameRef {
        id: frame_id,
        player_url: format!("/play/{slug}"),
        slug,
    };
    let player_url = s.publisher.push(&req.screen_id, &frame).await?;
    Ok(Json(PushResponse { player_url }))
}

pub async fn remove(
    State(s): State<AppState>,
    Path(screen_id): Path<String>,
) -> Result<StatusCode> {
    s.publisher.remove(&screen_id).await?;
    Ok(StatusCode::NO_CONTENT)
}
