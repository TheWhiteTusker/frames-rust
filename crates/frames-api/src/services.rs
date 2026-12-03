//! The two interfaces Nex will implement later. Everything else is unaware of Nex.

use crate::{error::Result, models::FrameRef};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::path::Path;
use uuid::Uuid;

#[derive(Serialize, Deserialize, Clone)]
pub struct Screen {
    /// Nex's screen id; opaque to Frames.
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// Suggests Touch vs Auto-play in the wizard.
    pub touch: bool,
    #[serde(default)]
    pub now_showing: Option<Uuid>,
}

#[async_trait]
pub trait ScreenProvider: Send + Sync {
    async fn list_screens(&self) -> Result<Vec<Screen>>;
}

#[async_trait]
pub trait Publisher: Send + Sync {
    /// Returns the player URL, which can be opened on any screen by hand.
    async fn push(&self, screen_id: &str, frame: &FrameRef) -> Result<String>;
    async fn remove(&self, screen_id: &str) -> Result<()>;
}

pub struct MockScreenProvider {
    screens: Vec<Screen>,
}

#[derive(Deserialize)]
struct ScreensFile {
    #[serde(default)]
    screen: Vec<Screen>,
}

impl MockScreenProvider {
    pub fn from_file(path: impl AsRef<Path>) -> Self {
        let screens = std::fs::read_to_string(path.as_ref())
            .map_err(|e| tracing::warn!("no screens file at {}: {e}", path.as_ref().display()))
            .ok()
            .and_then(|text| {
                toml::from_str::<ScreensFile>(&text)
                    .map_err(|e| tracing::warn!("bad screens file: {e}"))
                    .ok()
            })
            .map(|f| f.screen)
            .unwrap_or_default();
        Self { screens }
    }
}

#[async_trait]
impl ScreenProvider for MockScreenProvider {
    async fn list_screens(&self) -> Result<Vec<Screen>> {
        Ok(self.screens.clone())
    }
}

/// Records pushes in the `publications` table; the player URL is `/play/{slug}`.
pub struct LogPublisher {
    pub pool: PgPool,
}

#[async_trait]
impl Publisher for LogPublisher {
    async fn push(&self, screen_id: &str, frame: &FrameRef) -> Result<String> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("UPDATE publications SET removed_at = now() WHERE screen_ref = $1 AND removed_at IS NULL")
            .bind(screen_id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("INSERT INTO publications (frame_id, screen_ref) VALUES ($1, $2)")
            .bind(frame.id)
            .bind(screen_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        tracing::info!(
            "push frame {} to screen {screen_id}: {}",
            frame.id,
            frame.player_url
        );
        Ok(frame.player_url.clone())
    }

    async fn remove(&self, screen_id: &str) -> Result<()> {
        sqlx::query("UPDATE publications SET removed_at = now() WHERE screen_ref = $1 AND removed_at IS NULL")
            .bind(screen_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
