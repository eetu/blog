//! Runs the real backend binary against a database of its own, dropped afterwards.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, StatusCode};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use tempfile::TempDir;

const SERVER: &str = "postgres://blog@127.0.0.1:5439";
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\n not much of a picture";

pub struct Stack {
    child: Child,
    base: String,
    database: String,
    _dist: TempDir,
}

/// One browser: its own cookies, signed in or not.
pub struct Visitor {
    client: Client,
    base: String,
}

impl Stack {
    /// The local version, where any name signs in.
    pub async fn start() -> anyhow::Result<Self> {
        Self::with(&[("DEV_AUTH", "1")]).await
    }

    pub async fn with(env: &[(&str, &str)]) -> anyhow::Result<Self> {
        let database = format!("test_{}", uuid::Uuid::new_v4().simple());
        let mut admin = PgConnection::connect(&format!("{SERVER}/postgres"))
            .await
            .context("no database; run `just db`")?;
        sqlx::query(AssertSqlSafe(format!("CREATE DATABASE {database}")))
            .execute(&mut admin)
            .await?;

        let dist = tempfile::tempdir()?;
        std::fs::write(
            dist.path().join("index.html"),
            "<html><head><title>blog</title></head><body>shell</body></html>",
        )?;
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let child = Command::new(binary())
            .envs(env.iter().copied())
            .env("BLOG_BIND", format!("127.0.0.1:{port}"))
            .env("DATABASE_URL", format!("{SERVER}/{database}"))
            .env("STATIC_DIR", dist.path())
            .env("RUST_LOG", "error")
            .spawn()
            .context("no backend binary; run `cargo build` first")?;
        let stack = Self {
            child,
            base: format!("http://127.0.0.1:{port}"),
            database,
            _dist: dist,
        };

        let probe = stack.visitor();
        for _ in 0..200 {
            if probe
                .client
                .get(format!("{}/status", stack.base))
                .send()
                .await
                .is_ok()
            {
                return Ok(stack);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        bail!("the backend did not answer within 10 s")
    }

    pub fn visitor(&self) -> Visitor {
        Visitor {
            client: Client::builder()
                .cookie_store(true)
                .redirect(Policy::none())
                .build()
                .expect("client"),
            base: self.base.clone(),
        }
    }

    pub async fn signed_in(&self, name: &str) -> Visitor {
        self.signed_in_with_cookie(name).await.0
    }

    /// The visitor, and the session cookie as `name=value`.
    pub async fn signed_in_with_cookie(&self, name: &str) -> (Visitor, String) {
        let visitor = self.visitor();
        let request = visitor
            .client
            .post(format!("{}/auth/dev", self.base))
            .json(&json!({ "name": name }));
        let response = request.send().await.expect("request");
        assert_eq!(response.status(), StatusCode::OK);
        let cookie = response.headers()["set-cookie"].to_str().expect("text");
        let cookie = cookie.split(';').next().unwrap_or_default().to_owned();
        (visitor, cookie)
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let sql = format!("DROP DATABASE IF EXISTS {} WITH (FORCE)", self.database);
        // Drop can't await, and the test's own runtime is busy running it.
        let _ = std::thread::spawn(move || {
            tokio::runtime::Runtime::new()?.block_on(async {
                let mut admin = PgConnection::connect(&format!("{SERVER}/postgres")).await?;
                sqlx::query(AssertSqlSafe(sql)).execute(&mut admin).await?;
                anyhow::Ok(())
            })
        })
        .join();
    }
}

impl Visitor {
    /// Reads a page with this cookie alone.
    pub async fn get_as(&self, cookie: &str, path: &str) -> String {
        let request = self.client.get(format!("{}{path}", self.base));
        let response = request.header("cookie", cookie).send().await;
        response.expect("request").text().await.expect("text")
    }

    /// Sends JSON and returns the status and the JSON answer (null when there is none).
    pub async fn send(&self, method: Method, path: &str, body: Value) -> (StatusCode, Value) {
        let request = self
            .client
            .request(method, format!("{}{path}", self.base))
            .json(&body);
        let response = request.send().await.expect("request");
        (
            response.status(),
            response.json().await.unwrap_or(Value::Null),
        )
    }

    pub async fn get(&self, path: &str) -> (StatusCode, String) {
        let response = self
            .client
            .get(format!("{}{path}", self.base))
            .send()
            .await
            .expect("request");
        (response.status(), response.text().await.expect("text"))
    }

    /// Where this address sends the browser.
    pub async fn redirect(&self, path: &str) -> String {
        let request = self.client.get(format!("{}{path}", self.base));
        let response = request.send().await.expect("request");
        assert!(response.status().is_redirection(), "{}", response.status());
        let to = response.headers()["location"].to_str().expect("text");
        to.to_owned()
    }

    pub async fn me(&self) -> Value {
        self.send(Method::GET, "/api/me", Value::Null).await.1
    }

    pub async fn status(&self, path: &str) -> StatusCode {
        self.get(path).await.0
    }

    /// Titles on this visitor's front page.
    pub async fn titles(&self) -> Vec<String> {
        let posts: Vec<Value> =
            serde_json::from_str(&self.get("/api/posts").await.1).expect("json");
        posts
            .iter()
            .map(|post| post["title"].as_str().unwrap_or_default().to_owned())
            .collect()
    }

    pub async fn upload(&self, post: &Value, bytes: &'static [u8]) -> (StatusCode, Value) {
        let url = format!(
            "{}/api/posts/{}/images",
            self.base,
            post["id"].as_str().expect("id")
        );
        let response = self
            .client
            .post(url)
            .body(bytes)
            .send()
            .await
            .expect("request");
        (
            response.status(),
            response.json().await.unwrap_or(Value::Null),
        )
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    pub async fn post_bytes(&self, path: &str, bytes: &'static [u8]) -> (StatusCode, Value) {
        let request = self.client.post(format!("{}{path}", self.base)).body(bytes);
        answer(request).await
    }

    pub async fn form(&self, path: &str, fields: &[(&str, &str)]) -> (StatusCode, Value) {
        let request = self
            .client
            .post(format!("{}{path}", self.base))
            .form(fields);
        answer(request).await
    }

    fn mcp_request(&self, token: &str, method: &str, params: &Value) -> RequestBuilder {
        self.client
            .post(format!("{}/mcp", self.base))
            .bearer_auth(token)
            .header("accept", "application/json, text/event-stream")
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
    }

    pub async fn mcp(&self, token: &str, method: &str, params: Value) -> Value {
        let (status, body) = answer(self.mcp_request(token, method, &params)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    pub async fn mcp_status(&self, token: &str) -> StatusCode {
        answer(self.mcp_request(token, "tools/list", &json!({})))
            .await
            .0
    }

    /// Calls a tool: its texts, or what it says went wrong.
    pub async fn tool(&self, token: &str, name: &str, args: Value) -> Result<Vec<String>, String> {
        let params = json!({ "name": name, "arguments": args });
        let result = self.mcp(token, "tools/call", params).await["result"].take();
        let texts: Vec<String> = result["content"]
            .as_array()
            .unwrap_or_else(|| panic!("no content: {result}"))
            .iter()
            .map(|block| block["text"].as_str().unwrap_or_default().to_owned())
            .collect();
        if result["isError"] == true {
            Err(texts.concat())
        } else {
            Ok(texts)
        }
    }

    pub async fn draft(&self) -> Value {
        let (status, post) = self.send(Method::POST, "/api/posts", json!({})).await;
        assert_eq!(status, StatusCode::OK);
        post
    }

    /// Saves `changes` over the post as it stands.
    pub async fn save(&self, post: &Value, changes: Value) -> (StatusCode, Value) {
        let mut update = json!({
            "title": post["title"], "body": post["body"], "theme": post["theme"],
            "public": post["public"], "version": post["version"],
            "published": !post["published_at"].is_null(),
        });
        for (key, value) in changes.as_object().expect("object") {
            update[key] = value.clone();
        }
        self.send(
            Method::PUT,
            &format!("/api/posts/{}", post["id"].as_str().expect("id")),
            update,
        )
        .await
    }

    pub async fn saved(&self, post: &Value, changes: Value) -> Value {
        let (status, post) = self.save(post, changes).await;
        assert_eq!(status, StatusCode::OK, "{post}");
        post
    }
}

async fn answer(request: RequestBuilder) -> (StatusCode, Value) {
    let response = request.send().await.expect("request");
    (
        response.status(),
        response.json().await.unwrap_or(Value::Null),
    )
}

/// The backend beside this test program's build folder, wherever cargo puts that.
fn binary() -> PathBuf {
    let test = std::env::current_exe().unwrap_or_default();
    test.ancestors()
        .map(|folder| folder.join("blog-backend"))
        .find(|file| file.is_file())
        .unwrap_or_else(|| "blog-backend".into())
}
