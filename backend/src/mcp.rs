//! The blog for a language model, at `/mcp`: the same posts, rules and version
//! check as the editor. `oauth::require_token` has put the [`User`] in the request.

use std::sync::Arc;

use axum::http::request::Parts;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, ServerCapabilities, ServerConfig};
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, ServerHandler, schemars, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::AppState;
use crate::error::{AppError, AppResult};
use crate::images::{LINK_MINUTES, MAX_BYTES, upload_link};
use crate::posts::{self, Post, Update};
use crate::session::User;
use crate::themes;

pub fn service(state: &AppState) -> StreamableHttpService<BlogMcp, NeverSessionManager> {
    let mut hosts = vec!["localhost".to_owned(), "127.0.0.1".into(), "::1".into()];
    if let Ok(origin) = Url::parse(&state.cfg.origin) {
        hosts.extend(origin.host_str().map(str::to_owned));
    }
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_allowed_hosts(hosts);
    let state = state.clone();
    StreamableHttpService::new(
        move || Ok(BlogMcp::new(state.clone())),
        Arc::new(NeverSessionManager::default()),
        config,
    )
}

#[derive(Clone)]
pub struct BlogMcp {
    state: AppState,
    tool_router: ToolRouter<Self>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ListPosts {
    /// Also list other members' published posts. Default: only the person's own.
    #[serde(default)]
    everyone: bool,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ReadPost {
    /// The post's id, or the last part of its address
    post: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct CreateDraft {
    title: String,
    /// The text in Markdown, without the title
    #[serde(default)]
    body: String,
    /// Colour theme id; the server's instructions list them
    theme: Option<String>,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct Replace {
    /// Text that occurs exactly once in the post
    old: String,
    new: String,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct EditPost {
    /// The post's id, or the last part of its address
    post: String,
    /// The version from your last read or edit of this post
    version: i32,
    title: Option<String>,
    /// Colour theme id; the server's instructions list them
    theme: Option<String>,
    /// Passages to change, applied in order. Prefer this to `body`.
    #[serde(default)]
    replace: Vec<Replace>,
    /// The whole new text, instead of `replace`
    body: Option<String>,
}

#[derive(Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Audience {
    /// A draft only the author sees
    Author,
    /// Anyone who can sign in to the blog
    Members,
    /// Anyone on the internet
    Everyone,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct SetAudience {
    /// The post's id, or the last part of its address
    post: String,
    /// The version from your last read or edit of this post
    version: i32,
    audience: Audience,
}

#[derive(Deserialize, schemars::JsonSchema)]
struct ImageLink {
    /// The post the images are for: its id, or the last part of its address
    post: String,
}

type ToolResult = Result<CallToolResult, ErrorData>;

#[tool_router]
impl BlogMcp {
    fn new(state: AppState) -> Self {
        Self {
            state,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "List posts, drafts first: id, title, audience, address and version.",
        annotations(title = "List posts", read_only_hint = true)
    )]
    async fn list_posts(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<ListPosts>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        let posts = posts::all_readable(&self.state, Some(&user.id))
            .await
            .map(|posts| {
                let shown = posts
                    .iter()
                    .filter(|post| asked.everyone || post.author_id == user.id);
                Value::from_iter(shown.map(|post| self.about(post)))
            });
        Ok(answer(posts.map(|list| vec![list.to_string()])))
    }

    #[tool(
        description = "Read one post: its details, then its text in Markdown.",
        annotations(title = "Read a post", read_only_hint = true)
    )]
    async fn read_post(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<ReadPost>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        let post = posts::find(&self.state, &user.id, &asked.post).await;
        Ok(answer(post.map(|post| {
            vec![self.about(&post).to_string(), post.body]
        })))
    }

    #[tool(
        description = "Start a draft that only its author sees. Returns its id, version and a \
                       link to the editor, where the person can read and publish it.",
        annotations(title = "Create a draft", destructive_hint = false)
    )]
    async fn create_draft(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<CreateDraft>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        Ok(self.saved(self.draft(&user.id, asked).await))
    }

    #[tool(
        description = "Change a post's text, title or colours. Readers of a published post see \
                       the change at once, so agree on it with the person first. Returns the new \
                       version. If the version is refused, the post changed meanwhile: read it \
                       again.",
        annotations(title = "Edit a post", destructive_hint = true)
    )]
    async fn edit_post(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<EditPost>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        Ok(self.saved(self.edit(&user.id, asked).await))
    }

    #[tool(
        description = "Publish a post, change who can read it, or take it back to a draft. Only \
                       when the person has asked for exactly that audience.",
        annotations(title = "Set who can read a post", destructive_hint = true)
    )]
    async fn set_audience(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<SetAudience>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        let done = async {
            let post = posts::find_own(&self.state, &user.id, &asked.post).await?;
            let update = Update {
                published: !matches!(asked.audience, Audience::Author),
                public: matches!(asked.audience, Audience::Everyone),
                ..unchanged(&post, asked.version)
            };
            posts::save(&self.state, &user.id, post.id, &update).await
        };
        Ok(self.saved(done.await))
    }

    #[tool(
        description = "Get a link for uploading images to a post with a shell command. Each \
                       upload answers with the address to use in the Markdown.",
        annotations(title = "Get an image upload link", destructive_hint = false)
    )]
    async fn image_upload_link(
        &self,
        Extension(parts): Extension<Parts>,
        Parameters(asked): Parameters<ImageLink>,
    ) -> ToolResult {
        let user = caller(&parts)?;
        let post = posts::find_own(&self.state, &user.id, &asked.post).await;
        Ok(answer(post.map(|post| {
            let cfg = &self.state.cfg;
            let link = format!("{}{}", cfg.origin, upload_link(&cfg.session_key, post.id));
            vec![format!(
                "curl --fail-with-body --data-binary @picture.png '{link}'\n\n\
                 Works for {LINK_MINUTES} minutes and for several images: PNG, JPEG, GIF or \
                 WebP, {} MB each. The answer is {{\"url\": \"/api/images/…\"}}; write it as \
                 ![what the picture shows](/api/images/…).",
                MAX_BYTES / 1024 / 1024
            )]
        })))
    }
}

impl BlogMcp {
    async fn draft(&self, author: &str, asked: CreateDraft) -> AppResult<Post> {
        let theme = asked.theme.unwrap_or_else(|| "halo".into());
        if themes::find(&theme).is_none() {
            return Err(AppError::Invalid("no such theme"));
        }
        let draft = posts::open_draft(&self.state, author).await?;
        let update = Update {
            title: asked.title,
            body: asked.body,
            theme,
            ..unchanged(&draft, draft.version)
        };
        posts::save(&self.state, author, draft.id, &update).await
    }

    async fn edit(&self, author: &str, asked: EditPost) -> AppResult<Post> {
        let post = posts::find_own(&self.state, author, &asked.post).await?;
        let mut update = unchanged(&post, asked.version);
        if asked.version != post.version {
            return Err(AppError::Conflict(
                "the post has changed since that version; read it again",
            ));
        }
        match (asked.body, asked.replace.is_empty()) {
            (Some(_), false) => {
                return Err(AppError::Invalid("give either `body` or `replace`"));
            }
            (Some(body), true) => update.body = body,
            (None, _) => update.body = replaced(update.body, &asked.replace)?,
        }
        if let Some(title) = asked.title {
            update.title = title;
        }
        if let Some(theme) = asked.theme {
            update.theme = theme;
        }
        posts::save(&self.state, author, post.id, &update).await
    }

    fn saved(&self, result: AppResult<Post>) -> CallToolResult {
        answer(result.map(|post| vec![self.about(&post).to_string()]))
    }

    fn about(&self, post: &Post) -> Value {
        let origin = &self.state.cfg.origin;
        let audience = match (&post.published_at, post.public) {
            (None, _) => "author",
            (Some(_), false) => "members",
            (Some(_), true) => "everyone",
        };
        json!({
            "id": post.id,
            "title": post.title,
            "author": post.author,
            "audience": audience,
            "version": post.version,
            "theme": post.theme,
            "updated_at": post.updated_at,
            "address": post.published_at.and(post.slug.as_ref())
                .map(|slug| format!("{origin}/posts/{slug}")),
            "editor": format!("{origin}/edit/{}", post.id),
        })
    }
}

fn unchanged(post: &Post, version: i32) -> Update {
    Update {
        title: post.title.clone(),
        body: post.body.clone(),
        theme: post.theme.clone(),
        public: post.public,
        published: post.published_at.is_some(),
        version,
    }
}

fn replaced(mut body: String, changes: &[Replace]) -> AppResult<String> {
    for Replace { old, new } in changes {
        match body.matches(old.as_str()).take(2).count() {
            1 if !old.is_empty() => body = body.replacen(old.as_str(), new, 1),
            0 => return Err(AppError::Invalid("an `old` text is not in the post")),
            _ => {
                return Err(AppError::Invalid(
                    "an `old` text occurs more than once; include more around it",
                ));
            }
        }
    }
    Ok(body)
}

fn caller(parts: &Parts) -> Result<&User, ErrorData> {
    parts
        .extensions
        .get()
        .ok_or_else(|| ErrorData::internal_error("no signed-in user", None))
}

/// What went wrong is for the model to read and act on, so it is a tool's answer
/// and not a protocol error.
fn answer(result: AppResult<Vec<String>>) -> CallToolResult {
    match result {
        Ok(texts) => CallToolResult::success(texts.into_iter().map(ContentBlock::text).collect()),
        Err(err) => CallToolResult::error(vec![ContentBlock::text(err.public_message())]),
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for BlogMcp {
    fn get_info(&self) -> ServerConfig {
        let themes: Vec<String> = themes::all()
            .iter()
            .map(|theme| format!("{} ({})", theme.id, theme.name))
            .collect();
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(
            format!(
                "captain's blog: a blog written in Markdown (tables, footnotes, \
                 task lists, code blocks and > [!NOTE] alerts work; raw HTML does not).\n\
                 - You act as the signed-in person and can change only their own posts.\n\
                 - Every read and change returns a version, and every change must quote the latest.\n\
                 - A new post is a draft. Leave publishing to the person, or do it when they ask.\n\
                 - Deleting is done in the editor.\n\
                 Colour themes: {}.",
                themes.join(", ")
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(old: &str, new: &str) -> Replace {
        Replace {
            old: old.into(),
            new: new.into(),
        }
    }

    #[test]
    fn a_passage_is_replaced_only_where_it_is_unique() {
        let body = || "one two two".to_owned();
        let changes = [change("one", "three"), change("three two", "four")];
        assert_eq!(replaced(body(), &changes).unwrap(), "four two");
        assert!(replaced(body(), &[change("two", "x")]).is_err());
        assert!(replaced(body(), &[change("five", "x")]).is_err());
        assert!(replaced(body(), &[change("", "x")]).is_err());
    }
}
