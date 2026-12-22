//! Sign-in with an OpenID Connect provider: anyone it lets in may read and write
//! here. The provider is named by its issuer address, which describes the rest.

use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use axum::extract::{Query, State};
use axum::response::Redirect;
use axum_extra::extract::cookie::{Cookie, SameSite, SignedCookieJar};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use openidconnect::core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, reqwest,
};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::sync::Mutex;

use crate::AppState;
use crate::config::SignIn;
use crate::error::{AppError, AppResult};
use crate::session;

const COOKIE: &str = "blog_sign_in";
/// How long someone may spend on the provider's pages.
const PATIENCE: time::Duration = time::Duration::minutes(10);
/// Providers replace their signing keys now and then, with an overlap of days.
const METADATA_AGE: Duration = Duration::from_secs(600);
const LONGEST_NAME: usize = 80;
/// A cookie holds 4 kB, and the address is in it.
const LONGEST_NEXT: usize = 2000;

pub struct Provider {
    issuer: IssuerUrl,
    client_id: ClientId,
    client_secret: ClientSecret,
    redirect: RedirectUrl,
    http: reqwest::Client,
    metadata: Mutex<Option<(Instant, CoreProviderMetadata)>>,
}

/// What is remembered while the person is at the provider.
#[derive(Serialize, Deserialize)]
struct Attempt {
    state: String,
    nonce: String,
    verifier: String,
    next: String,
    expires: i64,
}

struct Person {
    subject: String,
    name: String,
}

impl Provider {
    pub fn new(
        issuer: String,
        client_id: String,
        client_secret: String,
        origin: &str,
    ) -> anyhow::Result<Self> {
        Ok(Self {
            issuer: IssuerUrl::new(issuer).context("OIDC_ISSUER is not a URL")?,
            client_id: ClientId::new(client_id),
            client_secret: ClientSecret::new(client_secret),
            redirect: RedirectUrl::new(format!("{origin}/auth/callback"))?,
            // A redirect could send the client secret somewhere else.
            http: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(10))
                .build()?,
            metadata: Mutex::new(None),
        })
    }

    async fn metadata(&self) -> anyhow::Result<CoreProviderMetadata> {
        let mut kept = self.metadata.lock().await;
        if let Some((since, metadata)) = kept.as_ref()
            && since.elapsed() < METADATA_AGE
        {
            return Ok(metadata.clone());
        }
        let fresh = CoreProviderMetadata::discover_async(self.issuer.clone(), &self.http)
            .await
            .context("the provider did not describe itself")?;
        *kept = Some((Instant::now(), fresh.clone()));
        Ok(fresh)
    }

    /// The provider's sign-in page, and what to remember until the person is back.
    async fn begin(&self, next: String) -> anyhow::Result<(String, String)> {
        let client = CoreClient::from_provider_metadata(
            self.metadata().await?,
            self.client_id.clone(),
            Some(self.client_secret.clone()),
        )
        .set_redirect_uri(self.redirect.clone());
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, state, nonce) = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("profile".into()))
            .set_pkce_challenge(challenge)
            .url();
        let attempt = Attempt {
            state: state.into_secret(),
            nonce: nonce.secret().clone(),
            verifier: verifier.into_secret(),
            next,
            expires: (OffsetDateTime::now_utc() + PATIENCE).unix_timestamp(),
        };
        Ok((
            url.into(),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&attempt)?),
        ))
    }

    /// Trades the code for an ID token, and takes the person from it once its
    /// signature, issuer, audience, expiry and nonce hold.
    async fn finish(&self, code: String, attempt: Attempt) -> anyhow::Result<Person> {
        let client = CoreClient::from_provider_metadata(
            self.metadata().await?,
            self.client_id.clone(),
            Some(self.client_secret.clone()),
        )
        .set_redirect_uri(self.redirect.clone());
        let answer = client
            .exchange_code(AuthorizationCode::new(code))?
            .set_pkce_verifier(PkceCodeVerifier::new(attempt.verifier))
            .request_async(&self.http)
            .await
            .context("the provider refused the code")?;
        let token = answer.id_token().context("no ID token in the answer")?;
        let claims = token.claims(&client.id_token_verifier(), &Nonce::new(attempt.nonce))?;

        let full_name = claims.name().and_then(|names| names.get(None));
        let name = full_name
            .map(|name| name.as_str())
            .or_else(|| claims.preferred_username().map(|name| name.as_str()))
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .context("the ID token has no name")?;
        Ok(Person {
            subject: claims.subject().to_string(),
            name: name.chars().take(LONGEST_NAME).collect(),
        })
    }
}

fn provider(state: &AppState) -> AppResult<&Provider> {
    match &state.cfg.sign_in {
        SignIn::Provider(provider) => Ok(provider),
        SignIn::AnyName => Err(AppError::NotFound),
    }
}

/// Only a path on this site: `//host` would leave it.
fn local_path(next: Option<String>) -> String {
    next.filter(|path| {
        path.starts_with('/')
            && !path.starts_with("//")
            && path.len() <= LONGEST_NEXT
            && !path.contains(|c: char| c == '\\' || c.is_control())
    })
    .unwrap_or_else(|| "/".into())
}

#[derive(Deserialize)]
pub struct Start {
    next: Option<String>,
}

pub async fn start(
    State(state): State<AppState>,
    jar: SignedCookieJar,
    Query(query): Query<Start>,
) -> AppResult<(SignedCookieJar, Redirect)> {
    let provider = provider(&state)?;
    match provider.begin(local_path(query.next)).await {
        Ok((url, attempt)) => {
            let cookie = Cookie::build((COOKIE, attempt))
                .path("/auth")
                .http_only(true)
                .secure(state.cfg.secure_cookies())
                // Lax and not Strict: the provider's redirect back has to carry it.
                .same_site(SameSite::Lax)
                .max_age(PATIENCE);
            Ok((jar.add(cookie), Redirect::to(&url)))
        }
        Err(err) => Ok((jar, failed(&err))),
    }
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

pub async fn callback(
    State(state): State<AppState>,
    jar: SignedCookieJar,
    Query(query): Query<Callback>,
) -> AppResult<(SignedCookieJar, Redirect)> {
    let provider = provider(&state)?;
    let attempt = jar.get(COOKIE).and_then(|cookie| {
        let value = URL_SAFE_NO_PAD.decode(cookie.value()).ok()?;
        serde_json::from_slice::<Attempt>(&value).ok()
    });
    let jar = jar.remove(Cookie::build(COOKIE).path("/auth"));
    let next = attempt
        .as_ref()
        .map_or_else(|| "/".to_owned(), |attempt| attempt.next.clone());
    match arrive(provider, attempt, query).await {
        Ok(person) => {
            let id = format!("oidc:{}", person.subject);
            let (jar, _) = session::begin(&state, jar, &id, &person.name).await?;
            Ok((jar, Redirect::to(&next)))
        }
        Err(err) => Ok((jar, failed(&err))),
    }
}

async fn arrive(
    provider: &Provider,
    attempt: Option<Attempt>,
    query: Callback,
) -> anyhow::Result<Person> {
    if let Some(error) = query.error {
        bail!("the provider answered {error:?}");
    }
    let attempt = attempt.context("no sign-in was started in this browser")?;
    ensure!(
        attempt.expires > OffsetDateTime::now_utc().unix_timestamp(),
        "the sign-in took too long"
    );
    ensure!(
        query.state.as_deref() == Some(attempt.state.as_str()),
        "the answer belongs to another sign-in"
    );
    let code = query.code.context("the answer has no code")?;
    provider.finish(code, attempt).await
}

/// The reason goes to the log; the page offers another try.
fn failed(err: &anyhow::Error) -> Redirect {
    tracing::warn!(?err, "sign-in failed");
    Redirect::to("/sign-in?failed")
}

#[cfg(test)]
mod tests {
    use super::local_path;

    #[test]
    fn sign_in_returns_only_to_this_site() {
        let to = |next: &str| local_path(Some(next.into()));
        assert_eq!(to("/connect/allow?a=b&c=d"), "/connect/allow?a=b&c=d");
        assert_eq!(to("//elsewhere.example"), "/");
        assert_eq!(to("/\\elsewhere.example"), "/");
        assert_eq!(to("https://elsewhere.example"), "/");
        assert_eq!(to("/a\r\nset-cookie: x"), "/");
        assert_eq!(local_path(None), "/");
    }
}
