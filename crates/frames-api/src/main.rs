mod demo;
mod design_import;
mod error;
mod geo;
mod media_import;
mod media_refs;
mod models;
mod routes;
mod seed;
mod services;
#[cfg(test)]
mod test_db;

use routes::AppState;
use services::{LogPublisher, MockScreenProvider};
use sqlx::postgres::PgPoolOptions;
use std::{path::PathBuf, sync::Arc, time::Duration};
use tower_http::{
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env().add_directive("info".parse()?),
        )
        .init();

    let db_url = std::env::var("DATABASE_URL")?;
    // On Vercel (which sets VERCEL) the server only runs while requests come in.
    let on_vercel = std::env::var_os("VERCEL").is_some();
    // For the logs; the address itself holds the password and is never printed.
    tracing::info!(
        "database address: {}; region: {}",
        if db_url.contains("-pooler.") {
            "pooled"
        } else {
            "direct"
        },
        std::env::var("VERCEL_REGION").unwrap_or_else(|_| "local".into())
    );
    // Few connections per instance (Neon's pooler shares them out), none held while idle, and
    // idle ones dropped well before Neon suspends and closes them itself.
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(0)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(60))
        .max_lifetime(Duration::from_secs(30 * 60))
        .connect(&db_url)
        .await?;
    // Migrations hold a session lock, which a pooled address (Neon's DATABASE_URL) can't keep:
    // run them over the direct address when there is one (Neon's DATABASE_URL_UNPOOLED).
    match std::env::var("DATABASE_URL_UNPOOLED") {
        Ok(direct) => {
            let direct = PgPoolOptions::new()
                .max_connections(1)
                .connect(&direct)
                .await?;
            sqlx::migrate!("../../migrations").run(&direct).await?;
            direct.close().await;
        }
        Err(_) => sqlx::migrate!("../../migrations").run(&pool).await?,
    }
    // A migration or delete that removed media still in use shows up here at once. It reads all
    // stored content, so it is left out on Vercel, where it would slow every cold start.
    if !on_vercel {
        for r in media_refs::missing(&pool).await? {
            tracing::warn!(
                "{} {} refers to missing media {}",
                r.source,
                r.owner,
                r.media_id
            );
        }
    }
    // Development data (companies and brands to try the UI with); FRAMES_SEED=0 turns it off.
    let seed_dev = std::env::var("FRAMES_SEED").map_or(cfg!(debug_assertions), |v| v != "0");
    if seed_dev {
        seed::dev_data(&pool).await?;
    }

    let screens_file = std::env::var("SCREENS_FILE").unwrap_or_else(|_| "screens.toml".into());
    // Map files for the editor; screens never ask for them.
    let map_dir: PathBuf = std::env::var("MAP_DATA_DIR")
        .unwrap_or_else(|_| "data/maps".into())
        .into();
    let state = AppState {
        pool: pool.clone(),
        screens: Arc::new(MockScreenProvider::from_file(screens_file)),
        publisher: Arc::new(LogPublisher { pool: pool.clone() }),
        geocoder: Arc::new(geo::Nominatim::new()?),
        tiles: Arc::new(geo::TileSource::from_env(&map_dir)?),
    };

    // One-off commands: `seed-media` and `seed-demo` do their job and stop.
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => {}
        Some("seed-media") => {
            let fixture = args.iter().any(|a| a == "--fixture");
            let report = media_import::run(&pool, fixture)
                .await
                .map_err(|e| e.to_string())?;
            tracing::info!(
                "pictures: {} imported, {} already there, {} failed",
                report.fetched,
                report.already_there,
                report.failed
            );
            return Ok(());
        }
        Some("seed-demo") => {
            match demo::run(&state).await.map_err(|e| e.to_string())? {
                Some(n) => tracing::info!("made {n} demo frames"),
                None => tracing::info!("the demo frames were made before; nothing to do"),
            }
            return Ok(());
        }
        Some("import-design") => {
            let after = |flag: &str| args.iter().skip_while(|a| *a != flag).nth(1);
            let (Some(folder), Some(brand), Some(name)) =
                (args.get(1), after("--brand"), after("--name"))
            else {
                return Err("usage: import-design <folder> --brand <name> --name <name>".into());
            };
            design_import::run(&pool, folder.as_ref(), brand, name)
                .await
                .map_err(|e| e.to_string())?;
            return Ok(());
        }
        Some(other) => return Err(format!("unknown command {other}").into()),
    }

    // Unused media is removed now and then every hour (not on Vercel).
    let sweep_pool = pool.clone();
    if !on_vercel {
        tokio::spawn(async move {
            let mut hourly = tokio::time::interval(std::time::Duration::from_secs(60 * 60));
            loop {
                hourly.tick().await;
                match media_refs::sweep(&sweep_pool).await {
                    Ok(gone) => {
                        for (id, name) in gone {
                            tracing::info!("removed unused media {id} ({name})");
                        }
                    }
                    Err(e) => tracing::warn!("could not remove unused media: {e}"),
                }
            }
        });
    }

    // /play/{slug} serves the player app for any slug; the app fetches /api/play/{slug} itself.
    let player_dist: PathBuf = std::env::var("PLAYER_DIST")
        .unwrap_or_else(|_| "crates/frames-player/dist".into())
        .into();
    let player =
        ServeDir::new(&player_dist).fallback(ServeFile::new(player_dist.join("index.html")));

    // Everything else is the editor app (gallery, brands, wizard...), which routes in the browser.
    let editor_dist: PathBuf = std::env::var("EDITOR_DIST")
        .unwrap_or_else(|_| "crates/frames-editor/dist".into())
        .into();
    let editor =
        ServeDir::new(&editor_dist).fallback(ServeFile::new(editor_dist.join("index.html")));

    let app = routes::api(state)
        .nest_service("/play", player)
        // Answers Range requests, so only the parts of a large map file that are shown are read.
        .nest_service("/maps/data", ServeDir::new(map_dir))
        .fallback_service(editor)
        .layer(TraceLayer::new_for_http());

    // BIND_ADDR (from .env) locally; hosts such as Vercel instead give the port to listen on in PORT.
    let addr = std::env::var("BIND_ADDR")
        .ok()
        .or_else(|| std::env::var("PORT").ok().map(|p| format!("0.0.0.0:{p}")))
        .unwrap_or_else(|| "127.0.0.1:3000".into());
    tracing::info!("listening on http://{addr}");
    axum::serve(tokio::net::TcpListener::bind(&addr).await?, app).await?;
    Ok(())
}
