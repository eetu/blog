//! Sign-in for MCP clients: OAuth 2.1 with PKCE, where the person signs in to the
//! blog as usual and allows the client on `/connect/allow`. The blog issues the
//! tokens itself because identity providers rarely register clients on demand.

use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::{Host, Url};
use uuid::Uuid;

use crate::AppState;
use crate::error::{AppError, AppResult};
use crate::session::{Auth, User};

const CODE_MINUTES: i32 = 5;
const ACCESS_SECONDS: i32 = 3600;
/// As long as a browser session: after that the person signs in again.
const CONNECTION_DAYS: i32 = 30;
const MAX_NAME_CHARS: usize = 60;

/// Callbacks outside the person's own computer. A code sent anywhere else would
/// hand their posts to whoever asked for it.
const HOSTED_CALLBACKS: [&str; 2] = [
    "https://claude.ai/api/mcp/auth_callback",
    "https://claude.com/api/mcp/auth_callback",
];

pub async fn resource_metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let origin = &state.cfg.origin;
    Json(serde_json::json!({
        "resource": format!("{origin}/mcp"),
        "resource_name": "captain's blog",
        "authorization_servers": [origin],
        "bearer_methods_supported": ["header"],
    }))
}

pub async fn server_metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let origin = &state.cfg.origin;
    Json(serde_json::json!({
        "issuer": origin,
        "authorization_endpoint": format!("{origin}/connect/allow"),
        "token_endpoint": format!("{origin}/oauth/token"),
        "registration_endpoint": format!("{origin}/oauth/register"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "authorization_response_iss_parameter_supported": true,
    }))
}

/// What a client says about itself. Its id is this very text, encoded: anyone may
/// register, so there is nothing to remember and nothing a signature would prove.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Client {
    name: String,
    redirect_uris: Vec<String>,
}

impl Client {
    fn new(name: &str, redirect_uris: Vec<String>) -> Option<Self> {
        let valid = (1..=5).contains(&redirect_uris.len())
            && redirect_uris.iter().all(|uri| is_allowed_callback(uri));
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME_CHARS)
            .collect();
        let name = match name.trim() {
            "" => "an unnamed app".to_owned(),
            name => name.to_owned(),
        };
        valid.then_some(Self {
            name,
            redirect_uris,
        })
    }

    fn id(&self) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(self).expect("strings serialize"))
    }

    fn from_id(id: &str) -> Option<Self> {
        let told: Self = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(id).ok()?).ok()?;
        Self::new(&told.name, told.redirect_uris)
    }

    fn may_return_to(&self, uri: &str) -> bool {
        is_allowed_callback(uri)
            && self
                .redirect_uris
                .iter()
                .any(|known| known == uri || same_but_port(known, uri))
    }
}

fn is_loopback(url: &Url) -> bool {
    url.scheme() == "http"
        && match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
}

fn is_allowed_callback(uri: &str) -> bool {
    HOSTED_CALLBACKS.contains(&uri)
        || Url::parse(uri).is_ok_and(|url| {
            is_loopback(&url)
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none()
        })
}

/// A client on the person's computer listens on whatever port is free (RFC 8252).
fn same_but_port(known: &str, uri: &str) -> bool {
    let (Ok(mut known), Ok(mut uri)) = (Url::parse(known), Url::parse(uri)) else {
        return false;
    };
    is_loopback(&known)
        && is_loopback(&uri)
        && known.set_port(None).is_ok()
        && uri.set_port(None).is_ok()
        && known == uri
}

#[derive(Deserialize)]
pub struct Registration {
    #[serde(default)]
    client_name: String,
    redirect_uris: Vec<String>,
}

pub async fn register(Json(asked): Json<Registration>) -> Result<Response, OAuthError> {
    let client = Client::new(&asked.client_name, asked.redirect_uris)
        .ok_or(OAuthError("invalid_redirect_uri"))?;
    let body = serde_json::json!({
        "client_id": client.id(),
        "client_name": client.name,
        "redirect_uris": client.redirect_uris,
        "token_endpoint_auth_method": "none",
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
    });
    Ok((StatusCode::CREATED, no_store(), Json(body)).into_response())
}

/// The query a client opens `/connect/allow` with.
#[derive(Deserialize)]
pub struct Ask {
    response_type: String,
    client_id: String,
    redirect_uri: String,
    code_challenge: String,
    code_challenge_method: String,
    state: Option<String>,
    resource: Option<String>,
}

impl Ask {
    fn client(&self, origin: &str) -> AppResult<Client> {
        let client = Client::from_id(&self.client_id)
            .filter(|client| client.may_return_to(&self.redirect_uri))
            .ok_or(AppError::Invalid("the blog doesn't know this app"))?;
        let resource_is_ours = self.resource.as_deref().is_none_or(|resource| {
            let resource = resource.trim_end_matches('/');
            resource == origin || resource == format!("{origin}/mcp")
        });
        if self.response_type != "code"
            || self.code_challenge_method != "S256"
            || self.code_challenge.len() != 43
            || !resource_is_ours
        {
            return Err(AppError::Invalid("the app asked in a way that isn't safe"));
        }
        Ok(client)
    }

    /// Back to the client, with who is answering (RFC 9207).
    fn answer(&self, origin: &str, key: &str, value: &str) -> AppResult<Json<Answer>> {
        let mut url = Url::parse(&self.redirect_uri)
            .map_err(|_| AppError::Invalid("the blog doesn't know this app"))?;
        url.query_pairs_mut()
            .append_pair(key, value)
            .append_pair("iss", origin);
        if let Some(state) = &self.state {
            url.query_pairs_mut().append_pair("state", state);
        }
        Ok(Json(Answer {
            redirect: url.into(),
        }))
    }
}

#[derive(Serialize)]
pub struct Asking {
    name: String,
    /// Where the answer goes, when that is not this computer.
    host: Option<String>,
}

#[derive(Serialize)]
pub struct Answer {
    redirect: String,
}

/// Who is asking, for the page that asks the person.
pub async fn asking(
    State(state): State<AppState>,
    Auth(_): Auth,
    Query(ask): Query<Ask>,
) -> AppResult<Json<Asking>> {
    let client = ask.client(&state.cfg.origin)?;
    let host = Url::parse(&ask.redirect_uri)
        .ok()
        .filter(|url| !is_loopback(url))
        .and_then(|url| url.host_str().map(str::to_owned));
    Ok(Json(Asking {
        name: client.name,
        host,
    }))
}

pub async fn allow(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(ask): Json<Ask>,
) -> AppResult<Json<Answer>> {
    let client = ask.client(&state.cfg.origin)?;
    let code = secret();
    sqlx::query("DELETE FROM connection_codes WHERE expires_at < now()")
        .execute(&state.db)
        .await?;
    sqlx::query(
        "INSERT INTO connection_codes
             (code_hash, user_id, client_id, client_name, redirect_uri, challenge, expires_at)
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(mins => $7))",
    )
    .bind(hash(&code))
    .bind(&user.id)
    .bind(&ask.client_id)
    .bind(&client.name)
    .bind(&ask.redirect_uri)
    .bind(&ask.code_challenge)
    .bind(CODE_MINUTES)
    .execute(&state.db)
    .await?;
    ask.answer(&state.cfg.origin, "code", &code)
}

pub async fn refuse(
    State(state): State<AppState>,
    Auth(_): Auth,
    Json(ask): Json<Ask>,
) -> AppResult<Json<Answer>> {
    ask.client(&state.cfg.origin)?;
    ask.answer(&state.cfg.origin, "error", "access_denied")
}

/// An error in the form OAuth clients read.
pub struct OAuthError(&'static str);

impl From<sqlx::Error> for OAuthError {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!(?err, "database error");
        Self("server_error")
    }
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let body = Json(serde_json::json!({ "error": self.0 }));
        (StatusCode::BAD_REQUEST, no_store(), body).into_response()
    }
}

fn no_store() -> [(header::HeaderName, &'static str); 1] {
    [(header::CACHE_CONTROL, "no-store")]
}

#[derive(Deserialize)]
#[serde(tag = "grant_type", rename_all = "snake_case")]
pub enum TokenRequest {
    AuthorizationCode {
        code: String,
        client_id: String,
        code_verifier: String,
        redirect_uri: Option<String>,
    },
    RefreshToken {
        refresh_token: String,
        client_id: String,
    },
}

#[derive(sqlx::FromRow)]
struct Code {
    user_id: String,
    client_id: String,
    client_name: String,
    redirect_uri: String,
    challenge: String,
}

pub async fn token(
    State(state): State<AppState>,
    Form(request): Form<TokenRequest>,
) -> Result<Response, OAuthError> {
    let (access, refresh) = (secret(), secret());
    match request {
        TokenRequest::AuthorizationCode {
            code,
            client_id,
            code_verifier,
            redirect_uri,
        } => {
            // Deleted before it is checked: a code gets one try.
            let code: Code = sqlx::query_as(
                "DELETE FROM connection_codes WHERE code_hash = $1 AND expires_at > now()
                 RETURNING user_id, client_id, client_name, redirect_uri, challenge",
            )
            .bind(hash(&code))
            .fetch_optional(&state.db)
            .await?
            .ok_or(OAuthError("invalid_grant"))?;
            if code.client_id != client_id
                || redirect_uri.is_some_and(|uri| uri != code.redirect_uri)
                || code.challenge != URL_SAFE_NO_PAD.encode(hash(&code_verifier))
            {
                return Err(OAuthError("invalid_grant"));
            }
            sqlx::query("DELETE FROM connections WHERE expires_at < now()")
                .execute(&state.db)
                .await?;
            sqlx::query(
                "INSERT INTO connections
                     (id, user_id, client_id, client_name, access_hash, refresh_hash,
                      access_expires_at, expires_at)
                 VALUES ($1, $2, $3, $4, $5, $6,
                         now() + make_interval(secs => $7), now() + make_interval(days => $8))",
            )
            .bind(Uuid::new_v4())
            .bind(&code.user_id)
            .bind(&code.client_id)
            .bind(&code.client_name)
            .bind(hash(&access))
            .bind(hash(&refresh))
            .bind(f64::from(ACCESS_SECONDS))
            .bind(CONNECTION_DAYS)
            .execute(&state.db)
            .await?;
        }
        TokenRequest::RefreshToken {
            refresh_token,
            client_id,
        } => {
            let done = sqlx::query(
                "UPDATE connections
                 SET access_hash = $3, refresh_hash = $4, spent_refresh_hash = $1,
                     access_expires_at = least(now() + make_interval(secs => $5), expires_at),
                     refreshed_at = now()
                 WHERE refresh_hash = $1 AND client_id = $2 AND expires_at > now()",
            )
            .bind(hash(&refresh_token))
            .bind(&client_id)
            .bind(hash(&access))
            .bind(hash(&refresh))
            .bind(f64::from(ACCESS_SECONDS))
            .execute(&state.db)
            .await?;
            if done.rows_affected() == 0 {
                // A spent token coming back means two holders, so both lose it. Within a
                // minute it is more likely one client refreshing twice at once.
                sqlx::query(
                    "DELETE FROM connections
                     WHERE spent_refresh_hash = $1 AND refreshed_at < now() - interval '1 minute'",
                )
                .bind(hash(&refresh_token))
                .execute(&state.db)
                .await?;
                return Err(OAuthError("invalid_grant"));
            }
        }
    }
    let body = serde_json::json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": ACCESS_SECONDS,
        "refresh_token": refresh,
    });
    Ok((no_store(), Json(body)).into_response())
}

/// Lets a request through to `/mcp` with the [`User`] its token stands for. The
/// session cookie is not looked at: any page open in the browser could send it.
pub async fn require_token(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Response {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, token)| token.trim());
    let user = match token {
        Some(token) => match token_user(&state, token).await {
            Ok(user) => user,
            Err(err) => return AppError::from(err).into_response(),
        },
        None => None,
    };
    let Some(user) = user else {
        let error = token.map_or("", |_| r#", error="invalid_token""#);
        let challenge = format!(
            r#"Bearer resource_metadata="{}/.well-known/oauth-protected-resource/mcp"{error}"#,
            state.cfg.origin
        );
        return (
            [(header::WWW_AUTHENTICATE, challenge)],
            AppError::Unauthorized,
        )
            .into_response();
    };
    request.extensions_mut().insert(user);
    next.run(request).await
}

async fn token_user(state: &AppState, token: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as(
        "UPDATE connections c SET last_used_at = now() FROM users u
         WHERE u.id = c.user_id AND c.access_hash = $1 AND c.access_expires_at > now()
         RETURNING u.id, u.name",
    )
    .bind(hash(token))
    .fetch_optional(&state.db)
    .await
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Connection {
    id: Uuid,
    client_name: String,
    created_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    expires_at: DateTime<Utc>,
}

pub async fn connections(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> AppResult<Json<Vec<Connection>>> {
    let rows = sqlx::query_as(
        "SELECT id, client_name, created_at, last_used_at, expires_at FROM connections
         WHERE user_id = $1 AND expires_at > now() ORDER BY created_at DESC",
    )
    .bind(&user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows))
}

pub async fn disconnect(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM connections WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(&user.id)
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// 244 random bits from the operating system.
fn secret() -> String {
    let mut bytes = [0; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

fn hash(secret: &str) -> Vec<u8> {
    Sha256::digest(secret.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_go_only_to_this_computer_or_claude() {
        for uri in [
            "http://localhost:4312/callback",
            "http://127.0.0.1:19876/mcp/oauth/callback",
            "http://[::1]/callback",
            "https://claude.ai/api/mcp/auth_callback",
        ] {
            assert!(is_allowed_callback(uri), "{uri}");
        }
        for uri in [
            "https://localhost.evil.example/callback",
            "http://evil.example/callback",
            "http://localhost@evil.example/callback",
            "http://user@localhost/callback",
            "https://claude.ai/elsewhere",
            "javascript:alert(1)",
            "http://localhost/callback#x",
        ] {
            assert!(!is_allowed_callback(uri), "{uri}");
        }
    }

    #[test]
    fn a_client_id_is_the_registration_and_only_the_port_may_differ() {
        let client = Client::new(
            "Claude\u{7} Code",
            vec!["http://localhost:4312/callback".into()],
        )
        .unwrap();
        assert_eq!(client.name, "Claude Code");
        assert_eq!(Client::from_id(&client.id()).as_ref(), Some(&client));
        assert!(client.may_return_to("http://localhost:9/callback"));
        assert!(!client.may_return_to("http://localhost:4312/other"));
        assert!(!client.may_return_to("http://127.0.0.1:4312/callback"));

        let forged = Client {
            name: "x".into(),
            redirect_uris: vec!["https://evil.example/".into()],
        };
        assert_eq!(Client::from_id(&forged.id()), None);
    }
}
