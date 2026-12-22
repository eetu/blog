use blog_integration::{PNG, Stack};
use reqwest::{Method, StatusCode};
use serde_json::json;

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn a_post_opens_up_one_step_at_a_time() {
    let stack = Stack::start().await.unwrap();
    let author = stack.signed_in("Aino").await;
    let member = stack.signed_in("Reino").await;
    let outsider = stack.visitor();

    let post = author
        .saved(&author.draft().await, json!({ "title": "Hello" }))
        .await;
    let (_, image) = author.upload(&post, PNG).await;
    let image = image["url"].as_str().unwrap();
    assert_eq!(author.titles().await, ["Hello"]);
    assert_eq!(author.status(image).await, StatusCode::OK);
    for other in [&member, &outsider] {
        assert!(other.titles().await.is_empty());
        assert_eq!(other.status(image).await, StatusCode::NOT_FOUND);
    }

    let post = author.saved(&post, json!({ "published": true })).await;
    assert_eq!(member.titles().await, ["Hello"]);
    assert_eq!(member.status("/api/read/hello").await, StatusCode::OK);
    assert_eq!(member.status(image).await, StatusCode::OK);
    assert!(outsider.titles().await.is_empty());
    assert_eq!(
        outsider.status("/api/read/hello").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(outsider.status(image).await, StatusCode::NOT_FOUND);
    assert!(!outsider.get("/posts/hello").await.1.contains("Hello"));

    let post = author.saved(&post, json!({ "public": true })).await;
    assert_eq!(outsider.titles().await, ["Hello"]);
    assert_eq!(outsider.status("/api/read/hello").await, StatusCode::OK);
    assert_eq!(outsider.status(image).await, StatusCode::OK);
    assert!(
        outsider
            .get("/posts/hello")
            .await
            .1
            .contains("og:title\" content=\"Hello\"")
    );

    author.saved(&post, json!({ "published": false })).await;
    assert!(outsider.titles().await.is_empty());
    assert_eq!(
        member.status("/api/read/hello").await,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn only_the_author_changes_a_post() {
    let stack = Stack::start().await.unwrap();
    let author = stack.signed_in("Aino").await;
    let member = stack.signed_in("Reino").await;
    let outsider = stack.visitor();
    let changes = json!({ "title": "Mine", "published": true, "public": true });
    let post = author.saved(&author.draft().await, changes).await;
    let path = format!("/api/posts/{}", post["id"].as_str().unwrap());

    for (visitor, refusal) in [
        (&member, StatusCode::NOT_FOUND),
        (&outsider, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(visitor.status(&path).await, refusal);
        assert_eq!(
            visitor.save(&post, json!({ "title": "Theirs" })).await.0,
            refusal
        );
        assert_eq!(visitor.upload(&post, PNG).await.0, refusal);
        assert_eq!(
            visitor.send(Method::DELETE, &path, json!({})).await.0,
            refusal
        );
    }
    assert_eq!(
        outsider.send(Method::POST, "/api/posts", json!({})).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(author.titles().await, ["Mine"]);

    assert_eq!(
        author.send(Method::DELETE, &path, json!({})).await.0,
        StatusCode::NO_CONTENT
    );
    assert!(author.titles().await.is_empty());
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn saves_keep_the_address_and_refuse_stale_or_invalid_edits() {
    let stack = Stack::start().await.unwrap();
    let author = stack.signed_in("Aino").await;
    let draft = author.draft().await;
    assert_eq!(
        author.draft().await["id"],
        draft["id"],
        "an untouched draft is reused"
    );

    let first = author
        .saved(&draft, json!({ "title": "Same", "published": true }))
        .await;
    let renamed = author.saved(&first, json!({ "title": "Renamed" })).await;
    let version = format!("/api/posts/{}/version", first["id"].as_str().unwrap());
    assert_eq!(
        author.send(Method::GET, &version, json!({})).await.1,
        json!({ "version": renamed["version"] })
    );
    assert_eq!(
        stack
            .signed_in("Bo")
            .await
            .send(Method::GET, &version, json!({}))
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(renamed["slug"], "same");
    let second = author
        .saved(
            &author.draft().await,
            json!({ "title": "Same", "published": true }),
        )
        .await;
    assert_eq!(second["slug"], "same-2");

    assert_eq!(
        author.save(&first, json!({ "title": "Late" })).await.0,
        StatusCode::CONFLICT
    );
    for bad in [
        json!({ "theme": "999" }),
        json!({ "title": " " }),
        json!({ "title": "x".repeat(201) }),
    ] {
        assert_eq!(
            author.save(&renamed, bad).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    assert_eq!(
        author.upload(&renamed, b"<svg></svg>").await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[tokio::test]
#[ignore = "spawns the backend; needs `just db`"]
async fn signing_out_ends_the_session() {
    let stack = Stack::start().await.unwrap();
    let (author, cookie) = stack.signed_in_with_cookie("Aino").await;
    assert!(author.get("/api/me").await.1.contains("Aino"));
    let thief = stack.visitor();
    assert!(thief.get_as(&cookie, "/api/me").await.contains("Aino"));
    assert_eq!(
        author.send(Method::POST, "/auth/logout", json!({})).await.0,
        StatusCode::NO_CONTENT
    );
    assert!(
        thief
            .get_as(&cookie, "/api/me")
            .await
            .contains("\"user\":null")
    );
    assert!(author.get("/api/me").await.1.contains("\"user\":null"));
}
