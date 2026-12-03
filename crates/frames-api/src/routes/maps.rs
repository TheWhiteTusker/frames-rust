use crate::{
    error::{AppError, Result},
    geo::{normalise, Place, TileSource},
    routes::AppState,
};
use axum::{
    extract::{Query, State},
    Json,
};
use serde::Deserialize;
use sqlx::types::Json as Db;

pub async fn source(State(s): State<AppState>) -> Json<TileSource> {
    Json(s.tiles.as_ref().clone())
}

#[derive(Deserialize)]
pub struct Search {
    q: String,
}

/// Address search. Every answer is kept, so the same words are only asked of the geocoder once.
pub async fn geocode(
    State(s): State<AppState>,
    Query(search): Query<Search>,
) -> Result<Json<Vec<Place>>> {
    let query = normalise(&search.q);
    if query.is_empty() || query.len() > 300 {
        return Err(AppError::bad_request("Type an address or place name."));
    }
    let kept: Option<Db<Vec<Place>>> =
        sqlx::query_scalar("SELECT results FROM geocode_cache WHERE query = $1")
            .bind(&query)
            .fetch_optional(&s.pool)
            .await?;
    if let Some(Db(places)) = kept {
        return Ok(Json(mark_installed(&s, places)));
    }
    let places = s.geocoder.search(&query).await?;
    sqlx::query(
        "INSERT INTO geocode_cache (query, results) VALUES ($1, $2) ON CONFLICT (query) DO NOTHING",
    )
    .bind(&query)
    .bind(Db(&places))
    .execute(&s.pool)
    .await?;
    Ok(Json(mark_installed(&s, places)))
}

fn mark_installed(s: &AppState, mut places: Vec<Place>) -> Vec<Place> {
    for p in &mut places {
        p.installed = s.tiles.covers(p.lat, p.lon);
    }
    places
}
