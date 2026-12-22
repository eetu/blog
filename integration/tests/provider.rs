//! Signing in with an OpenID Connect provider, against one made up here.

use blog_integration::{Stack, Visitor};
use chrono::{Duration, Utc};
use openidconnect::core::{
    CoreGenderClaim, CoreJsonWebKeySet, CoreJwsSigningAlgorithm, CoreRsaPrivateSigningKey,
};
use openidconnect::{
    Audience, EmptyAdditionalClaims, EndUserName, IdToken, IdTokenClaims, IssuerUrl, JsonWebKeyId,
    LocalizedClaim, Nonce, PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use reqwest::{StatusCode, Url};
use rsa::RsaPrivateKey;
use rsa::pkcs1::{EncodeRsaPrivateKey, LineEnding};
use serde_json::json;
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT: &str = "blog";

struct Provider {
    server: MockServer,
    key: CoreRsaPrivateSigningKey,
}

impl Provider {
    async fn start() -> Self {
        let server = MockServer::start().await;
        let private = RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048).unwrap();
        let pem = private.to_pkcs1_pem(LineEnding::LF).unwrap();
        let key =
            CoreRsaPrivateSigningKey::from_pem(&pem, Some(JsonWebKeyId::new("k".into()))).unwrap();
        let at = server.uri();
        let about = json!({
            "issuer": at,
            "authorization_endpoint": format!("{at}/authorize"),
            "token_endpoint": format!("{at}/token"),
            "jwks_uri": format!("{at}/keys"),
            "response_types_supported": ["code"],
            "subject_types_supported": ["pairwise"],
            "id_token_signing_alg_values_supported": ["RS256"],
        });
        let keys = CoreJsonWebKeySet::new(vec![key.as_verification_key()]);
        for (address, body) in [
            ("/.well-known/openid-configuration", about),
            ("/keys", serde_json::to_value(keys).unwrap()),
        ] {
            Mock::given(method("GET"))
                .and(path(address))
                .respond_with(ResponseTemplate::new(200).set_body_json(body))
                .mount(&server)
                .await;
        }
        Self { server, key }
    }

    async fn blog(&self) -> Stack {
        Stack::with(&[
            ("SESSION_KEY", &"k".repeat(64)),
            ("OIDC_ISSUER", &self.server.uri()),
            ("OIDC_CLIENT_ID", CLIENT),
            ("OIDC_CLIENT_SECRET", "secret"),
        ])
        .await
        .unwrap()
    }

    /// The next code is worth a token for this audience and nonce.
    async fn answers(&self, name: &str, audience: &str, nonce: &str) {
        let claims = IdTokenClaims::<EmptyAdditionalClaims, CoreGenderClaim>::new(
            IssuerUrl::new(self.server.uri()).unwrap(),
            vec![Audience::new(audience.into())],
            Utc::now() + Duration::minutes(5),
            Utc::now(),
            StandardClaims::new(SubjectIdentifier::new("s-1".into()))
                .set_name(Some(LocalizedClaim::from(EndUserName::new(name.into())))),
            EmptyAdditionalClaims {},
        )
        .set_nonce(Some(Nonce::new(nonce.into())));
        let token: IdToken<_, _, openidconnect::core::CoreJweContentEncryptionAlgorithm, _> =
            IdToken::new(
                claims,
                &self.key,
                CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
                None,
                None,
            )
            .unwrap();
        Mock::given(method("POST"))
            .and(path("/token"))
            .and(body_string_contains("code_verifier="))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "access_token": "unused",
                "token_type": "Bearer",
                "id_token": token.to_string(),
            })))
            .up_to_n_times(1)
            .mount(&self.server)
            .await;
    }
}

/// Goes to the provider; returns the state and the nonce the blog sent along.
async fn depart(visitor: &Visitor, next: &str) -> (String, String) {
    let to = visitor.redirect(&format!("/auth/start?next={next}")).await;
    let query = |name: &str| {
        let url = Url::parse(&to).unwrap();
        let value = url.query_pairs().find(|(key, _)| key == name);
        value.unwrap().1.into_owned()
    };
    assert_eq!(query("client_id"), CLIENT);
    assert_eq!(query("code_challenge_method"), "S256");
    (query("state"), query("nonce"))
}

#[tokio::test]
#[ignore = "needs the database of `just db`"]
async fn someone_the_provider_knows_signs_in() {
    let provider = Provider::start().await;
    let blog = provider.blog().await;
    let visitor = blog.visitor();

    let (state, nonce) = depart(&visitor, "/connect").await;
    provider.answers("Aino Author", CLIENT, &nonce).await;
    let back = visitor
        .redirect(&format!("/auth/callback?code=c&state={state}"))
        .await;
    assert_eq!(back, "/connect");
    let me = visitor.me().await;
    assert_eq!(me["user"]["name"], "Aino Author");
    assert_eq!(me["any_name"], false);

    // Back later under a new name: the same person.
    let again = blog.visitor();
    let (state, nonce) = depart(&again, "/").await;
    provider.answers("Aino Writer", CLIENT, &nonce).await;
    again
        .redirect(&format!("/auth/callback?code=c&state={state}"))
        .await;
    let (then, now) = (me, again.me().await);
    assert_eq!(then["user"]["id"], now["user"]["id"]);
    assert_eq!(now["user"]["name"], "Aino Writer");
}

#[tokio::test]
#[ignore = "needs the database of `just db`"]
async fn an_answer_that_does_not_fit_signs_nobody_in() {
    let provider = Provider::start().await;
    let blog = provider.blog().await;
    let visitor = blog.visitor();

    let (state, _) = depart(&visitor, "/").await;
    provider.answers("Mallory", CLIENT, "another nonce").await;
    let replayed = format!("/auth/callback?code=c&state={state}");
    assert_eq!(visitor.redirect(&replayed).await, "/sign-in?failed");

    let (state, nonce) = depart(&visitor, "/").await;
    provider.answers("Mallory", "another-app", &nonce).await;
    let misdirected = format!("/auth/callback?code=c&state={state}");
    assert_eq!(visitor.redirect(&misdirected).await, "/sign-in?failed");

    depart(&visitor, "/").await;
    for answer in ["code=c&state=guessed", "error=access_denied", "code=c"] {
        let to = visitor.redirect(&format!("/auth/callback?{answer}")).await;
        assert_eq!(to, "/sign-in?failed", "{answer}");
    }
    assert!(visitor.me().await["user"].is_null());

    let any_name = json!({ "name": "Mallory" });
    let (status, _) = visitor
        .send(reqwest::Method::POST, "/auth/dev", any_name)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
