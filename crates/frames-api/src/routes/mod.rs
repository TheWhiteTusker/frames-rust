use crate::{
    geo::{Geocoder, TileSource},
    services::{Publisher, ScreenProvider},
};
use axum::extract::State;
use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post},
    Json, Router,
};
use sqlx::PgPool;
use std::sync::Arc;

pub mod brands;
pub mod companies;
pub mod frames;
pub mod maps;
pub mod media;
pub mod screens;
pub mod templates;
pub mod themes;

/// Largest upload accepted while media lives in Postgres (an open question in the plan).
pub const MAX_UPLOAD_BYTES: usize = 500 * 1024 * 1024;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub screens: Arc<dyn ScreenProvider>,
    pub publisher: Arc<dyn Publisher>,
    pub geocoder: Arc<dyn Geocoder>,
    pub tiles: Arc<TileSource>,
}

/// Also names the database, so test scripts can refuse to run against the dev one.
async fn health(State(s): State<AppState>) -> crate::error::Result<Json<serde_json::Value>> {
    let database: String = sqlx::query_scalar("SELECT current_database()::text")
        .fetch_one(&s.pool)
        .await?;
    Ok(Json(
        serde_json::json!({ "ok": true, "database": database }),
    ))
}

pub fn api(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/map/source", get(maps::source))
        .route("/api/geocode", get(maps::geocode))
        .route("/api/frames", get(frames::list).post(frames::create))
        .route(
            "/api/frames/{id}",
            get(frames::get).put(frames::update).delete(frames::delete),
        )
        .route("/api/frames/{id}/push", post(screens::push))
        .route("/api/frames/{id}/duplicate", post(frames::duplicate))
        .route("/api/play/{slug}", get(frames::by_slug))
        .route(
            "/api/companies",
            get(companies::list).post(companies::create),
        )
        .route(
            "/api/companies/{id}",
            get(companies::get)
                .put(companies::update)
                .delete(companies::delete),
        )
        .route("/api/brands", get(brands::list).post(brands::create))
        .route(
            "/api/brands/{id}",
            get(brands::get).put(brands::update).delete(brands::delete),
        )
        .route("/api/brands/{id}/move", post(brands::move_to_company))
        .route("/api/brands/{id}/default", post(brands::set_default))
        .route("/api/brands/{id}/duplicate", post(brands::duplicate))
        .route("/api/brands/{id}/frames", get(brands::frames))
        .route(
            "/api/brands/{id}/themes",
            get(themes::list).post(themes::create),
        )
        .route(
            "/api/themes/{id}",
            get(themes::get).put(themes::update).delete(themes::delete),
        )
        .route("/api/templates/look", get(templates::look))
        .route("/api/themes", get(themes::all))
        .route("/api/themes/{id}/default", post(themes::set_default))
        .route("/api/themes/{id}/duplicate", post(themes::duplicate))
        .route("/api/themes/{id}/frames", get(themes::frames))
        .route("/api/themes/{id}/apply", post(themes::apply))
        .route(
            "/api/templates",
            get(templates::list).post(templates::create),
        )
        .route(
            "/api/templates/{id}",
            get(templates::get)
                .put(templates::update)
                .delete(templates::delete),
        )
        .route("/api/screens", get(screens::list))
        .route(
            "/api/screens/{id}/push",
            axum::routing::delete(screens::remove),
        )
        .route("/api/media", get(media::list).post(media::upload))
        .route("/api/media/{id}", axum::routing::delete(media::delete))
        .route("/media/{id}", get(media::serve))
        // Unknown API paths answer with JSON, not the editor's index.html fallback.
        .route(
            "/api/{*rest}",
            axum::routing::any(|| async { crate::error::AppError::not_found("no such endpoint") }),
        )
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
        .with_state(state)
}

#[cfg(test)]
mod tests;
