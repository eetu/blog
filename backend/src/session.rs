//! Who is asking. The signed cookie holds a random token, and the session it stands
//! for is in the database, so signing out ends it for every copy of the cookie.

use axum::Json;
use axum::extract::{FromRequestParts, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, SameSite, SignedCookieJar};
use serde::{Deserialize, Serialize};
use time::Duration;

use crate::AppState;
use crate::config::SignIn;
use crate::error::{AppError, AppResult};
use crate::oauth::{hash, secret};
use crate::slug::slugify;

const COOKIE: &str = "blog_session";
/// After this the provider is asked again, so someone it no longer knows is out.
pub const DAYS: i32 = 7;

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub name: String,
}

/// The signed-in user, if any. Handlers open to the public take this one.
pub struct Viewer(pub Option<User>);

impl Viewer {
    pub fn id(&self) -> Option<&str> {
        self.0.as_ref().map(|user| user.id.as_str())
    }
}

/// A signed-in user, or 401.
pub struct Auth(pub User);

impl FromRequestParts<AppState> for Viewer {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> AppResult<Self> {
        let Ok(jar) =
            SignedCookieJar::<axum_extra::extract::cookie::Key>::from_request_parts(parts, state)
                .await;
        let Some(cookie) = jar.get(COOKIE) else {
            return Ok(Self(None));
        };
        let user = sqlx::query_as(
            "SELECT u.id, u.name FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = $1 AND s.expires_at > now()",
        )
        .bind(hash(cookie.value()))
        .fetch_optional(&state.db)
        .await?;
        Ok(Self(user))
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> AppResult<Self> {
        let viewer = Viewer::from_request_parts(parts, state).await?;
        viewer.0.map(Self).ok_or(AppError::Unauthorized)
    }
}

/// `any_name` is the local version's sign-in form; otherwise the provider has it.
#[derive(Serialize)]
pub struct Me {
    user: Option<User>,
    any_name: bool,
}

impl Me {
    fn new(state: &AppState, user: Option<User>) -> Json<Self> {
        Json(Self {
            user,
            any_name: matches!(state.cfg.sign_in, SignIn::AnyName),
        })
    }
}

pub async fn me(State(state): State<AppState>, viewer: Viewer) -> Json<Me> {
    Me::new(&state, viewer.0)
}

#[derive(Deserialize)]
pub struct DevSignIn {
    name: String,
}

/// The local stand-in for an identity provider: signs in as whatever name it is given.
pub async fn dev_sign_in(
    State(state): State<AppState>,
    jar: SignedCookieJar,
    Json(form): Json<DevSignIn>,
) -> AppResult<(SignedCookieJar, Json<Me>)> {
    if !matches!(state.cfg.sign_in, SignIn::AnyName) {
        return Err(AppError::NotFound);
    }
    let name = form.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::Invalid("a name is 1 to 80 characters"));
    }
    let id = format!("dev:{}", slugify(name));
    let (jar, user) = begin(&state, jar, &id, name).await?;
    Ok((jar, Me::new(&state, Some(user))))
}

/// Starts a session, and brings the person's name up to date.
pub async fn begin(
    state: &AppState,
    jar: SignedCookieJar,
    id: &str,
    name: &str,
) -> AppResult<(SignedCookieJar, User)> {
    let user: User = sqlx::query_as(
        "INSERT INTO users (id, name) VALUES ($1, $2)
         ON CONFLICT (id) DO UPDATE SET name = excluded.name
         RETURNING id, name",
    )
    .bind(id)
    .bind(name)
    .fetch_one(&state.db)
    .await?;

    sqlx::query("DELETE FROM sessions WHERE expires_at < now()")
        .execute(&state.db)
        .await?;
    let token = secret();
    sqlx::query(
        "INSERT INTO sessions (token_hash, user_id, expires_at)
         VALUES ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(hash(&token))
    .bind(&user.id)
    .bind(DAYS)
    .execute(&state.db)
    .await?;
    let cookie = Cookie::build((COOKIE, token))
        .path("/")
        .http_only(true)
        .secure(state.cfg.secure_cookies())
        .same_site(SameSite::Lax)
        .max_age(Duration::days(DAYS.into()));
    Ok((jar.add(cookie), user))
}

pub async fn sign_out(
    State(state): State<AppState>,
    jar: SignedCookieJar,
) -> AppResult<(SignedCookieJar, StatusCode)> {
    if let Some(cookie) = jar.get(COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash(cookie.value()))
            .execute(&state.db)
            .await?;
    }
    let gone = Cookie::build(COOKIE).path("/");
    Ok((jar.remove(gone), StatusCode::NO_CONTENT))
}
