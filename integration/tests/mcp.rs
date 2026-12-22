//! A model editing posts: from an unknown client to a disconnected one.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use blog_integration::{PNG, Stack, Visitor};
use reqwest::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const VERIFIER: &str = "a-verifier-that-is-long-enough-to-be-allowed-1234";
const CALLBACK: &str = "http://localhost:4312/callback";

async fn register(app: &Visitor) -> String {
    let asked = json!({ "client_name": "Claude Code", "redirect_uris": [CALLBACK] });
    let (status, client) = app.send(Method::POST, "/oauth/register", asked).await;
    assert_eq!(status, StatusCode::CREATED);
    client["client_id"].as_str().unwrap().to_owned()
}

fn ask(client_id: &str) -> Value {
    json!({
        "response_type": "code", "client_id": client_id, "redirect_uri": CALLBACK,
        "code_challenge": URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER)),
        "code_challenge_method": "S256", "state": "s 1",
    })
}

/// The code the person's click sends back to the client.
async fn allowed(person: &Visitor, client_id: &str) -> String {
    let (status, answer) = person
        .send(Method::POST, "/api/oauth/allow", ask(client_id))
        .await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let back = reqwest::Url::parse(answer["redirect"].as_str().unwrap()).unwrap();
    let part = |name: &str| {
        back.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    assert_eq!(part("state").as_deref(), Some("s 1"));
    assert_eq!(part("iss").as_deref(), Some(person.base()));
    part("code").unwrap()
}

async fn redeem(app: &Visitor, client_id: &str, code: &str, verifier: &str) -> (StatusCode, Value) {
    app.form(
        "/oauth/token",
        &[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("redirect_uri", CALLBACK),
            ("code", code),
            ("code_verifier", verifier),
        ],
    )
    .await
}

async fn connected(app: &Visitor, person: &Visitor) -> (String, Value) {
    let client_id = register(app).await;
    let code = allowed(person, &client_id).await;
    let (status, tokens) = redeem(app, &client_id, &code, VERIFIER).await;
    assert_eq!(status, StatusCode::OK, "{tokens}");
    (client_id, tokens)
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn a_model_writes_and_publishes_for_its_person() {
    let stack = Stack::start().await.unwrap();
    let (app, aino) = (stack.visitor(), stack.signed_in("Aino").await);
    let (_, tokens) = connected(&app, &aino).await;
    let token = tokens["access_token"].as_str().unwrap();

    let info = app
        .mcp(
            token,
            "initialize",
            json!({
                "protocolVersion": "2025-06-18", "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            }),
        )
        .await;
    assert!(
        info["result"]["instructions"]
            .as_str()
            .unwrap()
            .contains("vermilion & teal")
    );

    let draft = app
        .tool(
            token,
            "create_draft",
            json!({ "title": "At sea", "body": "Calm wind." }),
        )
        .await
        .unwrap();
    let draft: Value = serde_json::from_str(&draft[0]).unwrap();
    assert_eq!(draft["audience"], "author");
    assert!(stack.visitor().titles().await.is_empty());

    let edit = json!({
        "post": draft["id"], "version": draft["version"], "theme": "155",
        "replace": [{ "old": "Calm", "new": "Strong" }],
    });
    let edited = app.tool(token, "edit_post", edit.clone()).await.unwrap();
    let edited: Value = serde_json::from_str(&edited[0]).unwrap();
    let stale = app.tool(token, "edit_post", edit).await.unwrap_err();
    assert!(stale.contains("read it again"), "{stale}");

    let link = app
        .tool(token, "image_upload_link", json!({ "post": draft["id"] }))
        .await
        .unwrap();
    let link = link[0].split('\'').nth(1).unwrap().to_owned();
    let path = link.strip_prefix(app.base()).unwrap();
    let (status, uploaded) = app.post_bytes(path, PNG).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        aino.status(uploaded["url"].as_str().unwrap()).await,
        StatusCode::OK
    );

    let set = json!({ "post": draft["id"], "version": edited["version"], "audience": "everyone" });
    let live = app.tool(token, "set_audience", set).await.unwrap();
    let live: Value = serde_json::from_str(&live[0]).unwrap();
    assert_eq!(live["address"], format!("{}/posts/at-sea", app.base()));
    let read = app
        .tool(token, "read_post", json!({ "post": "at-sea" }))
        .await
        .unwrap();
    assert_eq!(read[1], "Strong wind.");

    // Someone else's model can read it now, and nothing more.
    let (_, other) = connected(&app, &stack.signed_in("Eino").await).await;
    let other = other["access_token"].as_str().unwrap();
    assert!(
        app.tool(other, "read_post", json!({ "post": "at-sea" }))
            .await
            .is_ok()
    );
    let edit = json!({ "post": "at-sea", "version": live["version"], "body": "Mine." });
    assert!(app.tool(other, "edit_post", edit).await.is_err());
    let own = app.tool(other, "list_posts", json!({})).await.unwrap();
    assert_eq!(own, ["[]"]);
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn only_a_live_token_opens_the_door() {
    let stack = Stack::start().await.unwrap();
    let (app, aino) = (stack.visitor(), stack.signed_in("Aino").await);

    // A session cookie is no token, and the refusal says where to get one.
    let (status, _) = aino.send(Method::POST, "/mcp", json!({})).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let metadata = app.get("/.well-known/oauth-protected-resource/mcp").await.1;
    assert!(metadata.contains(&format!("\"{}/mcp\"", app.base())));
    assert_eq!(
        app.status("/.well-known/openid-configuration").await,
        StatusCode::NOT_FOUND
    );

    let away = json!({ "client_name": "x", "redirect_uris": ["https://evil.example/"] });
    let (status, _) = app.send(Method::POST, "/oauth/register", away).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let client_id = register(&app).await;
    let (status, _) = app
        .send(Method::POST, "/api/oauth/allow", ask(&client_id))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A code gets one try, also when the verifier was wrong.
    let code = allowed(&aino, &client_id).await;
    assert_eq!(
        redeem(&app, &client_id, &code, "wrong").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        redeem(&app, &client_id, &code, VERIFIER).await.0,
        StatusCode::BAD_REQUEST
    );

    let (client_id, first) = connected(&app, &aino).await;
    let refresh = [
        ("grant_type", "refresh_token"),
        ("client_id", client_id.as_str()),
        ("refresh_token", first["refresh_token"].as_str().unwrap()),
    ];
    let (status, second) = app.form("/oauth/token", &refresh).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        app.form("/oauth/token", &refresh).await.0,
        StatusCode::BAD_REQUEST
    );
    let token = second["access_token"].as_str().unwrap();
    assert!(app.tool(token, "list_posts", json!({})).await.is_ok());
    assert_eq!(
        app.mcp_status(first["access_token"].as_str().unwrap())
            .await,
        StatusCode::UNAUTHORIZED
    );

    let connections: Value = serde_json::from_str(&aino.get("/api/connections").await.1).unwrap();
    assert_eq!(connections[0]["client_name"], "Claude Code");
    let path = format!(
        "/api/connections/{}",
        connections[0]["id"].as_str().unwrap()
    );
    let eino = stack.signed_in("Eino").await;
    assert_eq!(
        eino.send(Method::DELETE, &path, json!({})).await.0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        aino.send(Method::DELETE, &path, json!({})).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(app.mcp_status(token).await, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn only_a_public_post_has_a_preview() {
    let stack = Stack::start().await.unwrap();
    let (reader, aino) = (stack.visitor(), stack.signed_in("Aino").await);
    let draft = aino.draft().await;
    let changes = json!({ "title": "A \"quiet\" sea", "body": "Calm.", "published": true });
    let post = aino.saved(&draft, changes).await;
    let page = format!("/posts/{}", post["slug"].as_str().unwrap());
    let card = format!("/api/cards/{}.png", post["slug"].as_str().unwrap());

    let html = reader.get(&page).await.1;
    assert!(html.contains("<title>captain's blog</title>") && !html.contains("quiet"));
    assert_eq!(aino.status(&card).await, StatusCode::NOT_FOUND);

    aino.saved(&post, json!({ "public": true })).await;
    let html = reader.get(&page).await.1;
    assert!(html.contains(r#"property="og:title" content="A &quot;quiet&quot; sea""#));
    assert!(html.contains(r#"property="og:description" content="Calm.""#));
    assert!(html.contains(&format!(
        r#"property="og:image" content="{}{card}?v="#,
        reader.base()
    )));
    assert_eq!(reader.status(&card).await, StatusCode::OK);
    assert_eq!(reader.status("/api/card.png").await, StatusCode::OK);
}
