//! `cargo run -p frames-api -- seed-demo`: saves every White Tusker built-in as an ordinary frame in
//! "Your frames". It runs once; a flag keeps deleted demo frames from coming back.

use crate::{
    media_import,
    routes::{
        frames::{self, CreateFrame},
        templates, AppState,
    },
};
use axum::{extract::State, Json};
use frames_core::{FrameKind, Interaction};
use std::error::Error;

const FLAG: &str = "demo_frames_seeded";

/// How many frames were made; `None` if the demo frames were made before.
pub async fn run(state: &AppState) -> Result<Option<usize>, Box<dyn Error + Send + Sync>> {
    let done: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM app_settings WHERE key = $1)")
            .bind(FLAG)
            .fetch_one(&state.pool)
            .await?;
    if done {
        return Ok(None);
    }
    let brand = templates::template_brand(&state.pool)
        .await?
        .ok_or("there is no template brand (builtin_template_brand_id)")?;
    if media_import::imported(&state.pool).await?.is_empty() {
        return Err("no pictures yet: run `cargo run -p frames-api -- seed-media` first".into());
    }
    let built = templates::builtins_in(&state.pool, &Default::default())
        .await
        .map_err(|e| e.message)?;
    let wanted: Vec<_> = built.into_iter().filter(|t| !t.plain).collect();
    // Last first, so that "Your frames" (newest first) lists them in the templates' order.
    for t in wanted.iter().rev() {
        let request = CreateFrame {
            name: format!("White Tusker · {}", t.name),
            kind: FrameKind::Interactive,
            main_type: Some(t.main_type),
            brand_id: Some(brand),
            theme_id: None,
            no_brand: false,
            width: 1920,
            height: 1080,
            interaction: Interaction::Touch,
            template_id: Some(t.id),
            blank: false,
            extras: t.content.extras,
        };
        let _created = frames::create(State(state.clone()), Json(request))
            .await
            .map_err(|e| e.message)?;
    }
    sqlx::query("INSERT INTO app_settings (key, value) VALUES ($1, 'yes')")
        .bind(FLAG)
        .execute(&state.pool)
        .await?;
    Ok(Some(wanted.len()))
}
