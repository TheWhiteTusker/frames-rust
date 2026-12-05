use super::AppState;
use crate::{
    error::{AppError, Result},
    media_refs,
    models::{MediaMeta, MEDIA_COLS},
};
use axum::{
    body::Body,
    extract::{Multipart, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::Response,
    Json,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Open-ended ranges (`bytes=N-`) are answered in slices of this size.
const RANGE_CHUNK: u64 = 8 * 1024 * 1024;

/// A file in the library, with what the Media page needs to know about its use.
#[derive(Serialize)]
pub struct Listed {
    #[serde(flatten)]
    meta: MediaMeta,
    only_deleted_frames: bool,
}

#[derive(Deserialize)]
pub struct ListQuery {
    /// `false` leaves out how files are used (`only_deleted_frames` is then false). Working that
    /// out reads the content of everything stored, and thumbnails only need each file's type.
    usage: Option<bool>,
}

pub async fn list(
    State(s): State<AppState>,
    Query(q): Query<ListQuery>,
) -> Result<Json<Vec<Listed>>> {
    let rows: Vec<MediaMeta> = sqlx::query_as(&format!(
        "SELECT {MEDIA_COLS} FROM media ORDER BY created_at DESC"
    ))
    .fetch_all(&s.pool)
    .await?;
    let refs = if q.usage.unwrap_or(true) {
        media_refs::referenced(&s.pool).await?
    } else {
        Vec::new()
    };
    Ok(Json(
        rows.into_iter()
            .map(|meta| {
                let mut uses = refs.iter().filter(|r| r.media_id == meta.id).peekable();
                let only_deleted_frames = uses.peek().is_some() && uses.all(|r| r.deleted);
                Listed {
                    meta,
                    only_deleted_frames,
                }
            })
            .collect(),
    ))
}

/// The type to store a file as. Browsers disagree about what audio files are (and some send
/// nothing), so those are told by their name.
fn mime_of(filename: &str, sent: Option<&str>) -> String {
    let ending = filename
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase());
    match ending.as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a") => "audio/mp4",
        Some("wav") => "audio/wav",
        Some("aac") => "audio/aac",
        _ => sent.unwrap_or("application/octet-stream"),
    }
    .to_string()
}

/// Accepts one or more files in a multipart form. The same file uploaded twice is stored once.
pub async fn upload(
    State(s): State<AppState>,
    mut form: Multipart,
) -> Result<(StatusCode, Json<Vec<MediaMeta>>)> {
    let mut stored = Vec::new();
    while let Some(field) = form.next_field().await? {
        let filename = field.file_name().unwrap_or("upload").to_string();
        let mime = mime_of(&filename, field.content_type());
        // PDFs and other documents are not offered as item media (TV browsers can't show them).
        if !["image/", "video/", "audio/"]
            .iter()
            .any(|p| mime.starts_with(p))
        {
            return Err(AppError::new(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                format!("{filename}: only images, video and audio are accepted"),
            ));
        }
        let bytes = field.bytes().await?;
        if bytes.is_empty() {
            return Err(AppError::bad_request(format!("{filename} is empty")));
        }
        let sha = hex::encode(Sha256::digest(&bytes));
        let (width, height) = if mime.starts_with("image/") {
            imagesize::blob_size(&bytes)
                .map(|d| (Some(d.width as i32), Some(d.height as i32)))
                .unwrap_or((None, None))
        } else {
            (None, None)
        };

        // DO UPDATE so RETURNING also yields the row for a duplicate. Uploading a file again makes
        // it new, so the clean-up of unused files leaves it alone for another day.
        let row: MediaMeta = sqlx::query_as(&format!(
            "INSERT INTO media (filename, mime, size_bytes, width, height, sha256, data) \
             VALUES ($1,$2,$3,$4,$5,$6,$7) \
             ON CONFLICT (sha256) DO UPDATE SET created_at = now(), template_asset = false, \
             filename = CASE WHEN media.template_asset THEN EXCLUDED.filename ELSE media.filename END \
             RETURNING {MEDIA_COLS}"
        ))
        .bind(&filename)
        .bind(&mime)
        .bind(bytes.len() as i64)
        .bind(width)
        .bind(height)
        .bind(&sha)
        .bind(bytes.as_ref())
        .fetch_one(&s.pool)
        .await?;
        stored.push(row);
    }
    if stored.is_empty() {
        return Err(AppError::bad_request("no files in upload"));
    }
    Ok((StatusCode::CREATED, Json(stored)))
}

#[derive(Debug, PartialEq)]
enum ByteRange {
    Full,
    Partial { start: u64, end: u64 },
    Unsatisfiable,
}

/// Single-range `Range` headers only; anything else is served as a full response.
fn parse_range(header: Option<&str>, size: u64) -> ByteRange {
    let Some(spec) = header.and_then(|h| h.strip_prefix("bytes=")) else {
        return ByteRange::Full;
    };
    if spec.contains(',') || size == 0 {
        return ByteRange::Full;
    }
    let Some((a, b)) = spec.split_once('-') else {
        return ByteRange::Full;
    };
    let (start, end) = match (a.trim(), b.trim()) {
        ("", "") => return ByteRange::Full,
        // Suffix range: the last N bytes.
        ("", n) => match n.parse::<u64>() {
            Ok(n) if n > 0 => (size.saturating_sub(n), size - 1),
            _ => return ByteRange::Unsatisfiable,
        },
        (a, "") => match a.parse::<u64>() {
            Ok(a) => (a, (a.saturating_add(RANGE_CHUNK) - 1).min(size - 1)),
            Err(_) => return ByteRange::Full,
        },
        (a, b) => match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => (a, b.min(size - 1)),
            _ => return ByteRange::Full,
        },
    };
    if start >= size || start > end {
        return ByteRange::Unsatisfiable;
    }
    ByteRange::Partial { start, end }
}

/// `GET /media/{id}` with HTTP Range support, so video seeks and starts reliably.
pub async fn serve(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<Response> {
    let (mime, size, sha): (String, i64, String) =
        sqlx::query_as("SELECT mime, size_bytes, sha256 FROM media WHERE id = $1")
            .bind(id)
            .fetch_one(&s.pool)
            .await?;
    let size = size as u64;
    let etag = format!("\"{sha}\"");

    let builder = Response::builder()
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::ETAG, &etag)
        // Content is addressed by id and never changes.
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable");

    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    if range_header.is_none()
        && headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok())
            == Some(etag.as_str())
    {
        return builder
            .status(StatusCode::NOT_MODIFIED)
            .body(Body::empty())
            .map_err(internal);
    }

    match parse_range(range_header, size) {
        ByteRange::Full => {
            let data: Vec<u8> = sqlx::query_scalar("SELECT data FROM media WHERE id = $1")
                .bind(id)
                .fetch_one(&s.pool)
                .await?;
            builder
                .header(header::CONTENT_LENGTH, size)
                .body(Body::from(data))
                .map_err(internal)
        }
        ByteRange::Partial { start, end } => {
            // Postgres substring() is 1-indexed.
            let data: Vec<u8> = sqlx::query_scalar(
                "SELECT substring(data from $2::int for $3::int) FROM media WHERE id = $1",
            )
            .bind(id)
            .bind(start as i32 + 1)
            .bind((end - start + 1) as i32)
            .fetch_one(&s.pool)
            .await?;
            builder
                .status(StatusCode::PARTIAL_CONTENT)
                .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"))
                .header(header::CONTENT_LENGTH, data.len())
                .body(Body::from(data))
                .map_err(internal)
        }
        ByteRange::Unsatisfiable => builder
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{size}"))
            .body(Body::empty())
            .map_err(internal),
    }
}

fn internal(e: axum::http::Error) -> AppError {
    tracing::error!("response build error: {e}");
    AppError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal error")
}

/// Deletes a file from the library, unless a brand, frame or template still uses it. Soft-deleted
/// frames don't hold on to their files.
pub async fn delete(State(s): State<AppState>, Path(id): Path<Uuid>) -> Result<StatusCode> {
    let refs: Vec<_> = media_refs::referenced(&s.pool)
        .await?
        .into_iter()
        .filter(|r| r.media_id == id && !r.deleted)
        .collect();
    let count = |prefixes: &[&str]| {
        let mut owners: Vec<_> = refs
            .iter()
            .filter(|r| prefixes.iter().any(|p| r.source.starts_with(p)))
            .map(|r| r.owner)
            .collect();
        owners.sort();
        owners.dedup();
        owners.len()
    };
    let brands = count(&["brands.", "brand_themes.", "companies."]);
    let frames = count(&["frames."]);
    let templates = count(&["templates."]);
    if brands + frames + templates > 0 {
        return Err(AppError::new(
            StatusCode::CONFLICT,
            format!(
                "Still in use by {brands} brand(s), {frames} frame(s) and {templates} template(s). \
                 Remove it from them first."
            ),
        ));
    }
    let mut tx = s.pool.begin().await?;
    // The one reference the database itself enforces.
    sqlx::query(
        "UPDATE frames SET thumbnail_media_id = NULL \
         WHERE thumbnail_media_id = $1 AND deleted_at IS NOT NULL",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let done = sqlx::query("DELETE FROM media WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::not_found("media not found"));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_files_are_known_by_their_name() {
        assert_eq!(mime_of("a.M4A", Some("video/mp4")), "audio/mp4");
        assert_eq!(
            mime_of("voice.aac", Some("application/octet-stream")),
            "audio/aac"
        );
        assert_eq!(mime_of("v.wav", None), "audio/wav");
        assert_eq!(mime_of("p.png", Some("image/png")), "image/png");
    }

    #[test]
    fn range_parsing() {
        assert_eq!(parse_range(None, 100), ByteRange::Full);
        assert_eq!(
            parse_range(Some("bytes=0-9"), 100),
            ByteRange::Partial { start: 0, end: 9 }
        );
        assert_eq!(
            parse_range(Some("bytes=90-999"), 100),
            ByteRange::Partial { start: 90, end: 99 }
        );
        assert_eq!(
            parse_range(Some("bytes=-10"), 100),
            ByteRange::Partial { start: 90, end: 99 }
        );
        assert_eq!(
            parse_range(Some("bytes=50-"), 100),
            ByteRange::Partial { start: 50, end: 99 }
        );
        assert_eq!(
            parse_range(Some("bytes=100-"), 100),
            ByteRange::Unsatisfiable
        );
        assert_eq!(parse_range(Some("bytes=0-1,5-6"), 100), ByteRange::Full);
        assert_eq!(parse_range(Some("items=0-1"), 100), ByteRange::Full);
    }
}
