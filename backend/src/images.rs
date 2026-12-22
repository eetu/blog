//! Images live beside their post in Postgres and are readable by whoever may read
//! that post.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum_extra::extract::cookie::Key;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use hmac::{Hmac, KeyInit, Mac};
use serde::Serialize;
use sha2::Sha256;
use uuid::Uuid;

use crate::AppState;
use crate::error::{AppError, AppResult};
use crate::posts::{own_post, readable};
use crate::session::{Auth, Viewer};

pub const MAX_BYTES: usize = 10 * 1024 * 1024;
pub const LINK_MINUTES: i64 = 10;

#[derive(Serialize)]
pub struct Uploaded {
    url: String,
}

pub async fn upload(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(post_id): Path<Uuid>,
    bytes: Bytes,
) -> AppResult<Json<Uploaded>> {
    own_post(&state, post_id, &user.id).await?;
    store(&state, post_id, &bytes).await.map(Json)
}

/// Uploads with a link from [`upload_link`] instead of a session.
pub async fn upload_by_link(
    State(state): State<AppState>,
    Path(token): Path<String>,
    bytes: Bytes,
) -> AppResult<Json<Uploaded>> {
    let post_id = linked_post(&state.cfg.session_key, &token, Utc::now().timestamp())
        .ok_or(AppError::NotFound)?;
    store(&state, post_id, &bytes).await.map(Json)
}

async fn store(state: &AppState, post_id: Uuid, bytes: &[u8]) -> AppResult<Uploaded> {
    let mime = sniff(bytes).ok_or(AppError::Invalid("images are png, jpeg, gif or webp"))?;
    let id = Uuid::new_v4();
    let done = sqlx::query(
        "INSERT INTO images (id, post_id, mime, bytes)
         SELECT $1, p.id, $3, $4 FROM posts p WHERE p.id = $2",
    )
    .bind(id)
    .bind(post_id)
    .bind(mime)
    .bind(bytes)
    .execute(&state.db)
    .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Uploaded {
        url: format!("/api/images/{id}"),
    })
}

/// The path of a link that uploads images to one post for a few minutes. Whoever
/// asks for it must have been checked to be the post's author.
pub fn upload_link(key: &Key, post_id: Uuid) -> String {
    let expiry = Utc::now().timestamp() + LINK_MINUTES * 60;
    format!("/api/uploads/{}", link_token(key, post_id, expiry))
}

fn link_token(key: &Key, post_id: Uuid, expiry: i64) -> String {
    let mac = URL_SAFE_NO_PAD.encode(link_mac(key, post_id, expiry).finalize().into_bytes());
    format!("{}.{expiry}.{mac}", post_id.simple())
}

fn link_mac(key: &Key, post_id: Uuid, expiry: i64) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.signing()).expect("any key length");
    mac.update(format!("upload|{post_id}|{expiry}").as_bytes());
    mac
}

fn linked_post(key: &Key, token: &str, now: i64) -> Option<Uuid> {
    let mut parts = token.splitn(3, '.');
    let post_id = Uuid::parse_str(parts.next()?).ok()?;
    let expiry: i64 = parts.next()?.parse().ok()?;
    let mac = URL_SAFE_NO_PAD.decode(parts.next()?).ok()?;
    link_mac(key, post_id, expiry).verify_slice(&mac).ok()?;
    (expiry > now).then_some(post_id)
}

pub async fn serve(
    State(state): State<AppState>,
    viewer: Viewer,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let (mime, bytes): (String, Vec<u8>) = sqlx::query_as(concat!(
        "SELECT i.mime, i.bytes FROM images i JOIN posts p ON p.id = i.post_id
         WHERE i.id = $2 AND ",
        readable!()
    ))
    .bind(viewer.id())
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)?;
    let headers = [
        (header::CONTENT_TYPE, mime),
        (header::CACHE_CONTROL, "private, max-age=3600".into()),
    ];
    Ok((headers, bytes))
}

/// The type by content, since a browser's declared type is only a claim. SVG is
/// left out: it can carry scripts.
fn sniff(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_link_is_for_one_post_and_ends() {
        let key = Key::from(&[7; 64]);
        let post = Uuid::new_v4();
        let token = link_token(&key, post, 100);
        assert_eq!(linked_post(&key, &token, 99), Some(post));
        assert_eq!(linked_post(&key, &token, 100), None);
        assert_eq!(
            linked_post(&key, &token.replace(".100.", ".900."), 99),
            None
        );
        assert_eq!(linked_post(&Key::from(&[8; 64]), &token, 99), None);
        assert_eq!(linked_post(&key, "", 0), None);
    }

    #[test]
    fn the_content_decides_the_type() {
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n"), Some("image/png"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(sniff(b""), None);
    }
}
