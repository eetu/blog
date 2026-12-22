use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::AppState;
use crate::error::{AppError, AppResult};
use crate::markdown::{excerpt, reading_minutes};
use crate::session::{Auth, Viewer};
use crate::slug::slugify;
use crate::themes;

const MAX_TITLE_CHARS: usize = 200;
const MAX_BODY_BYTES: usize = 512 * 1024;

/// Whether the viewer in `$1` (NULL when signed out) may read post `p`: their own
/// always, others' once published, and only the public ones without signing in.
macro_rules! readable {
    () => {
        "(p.author_id = $1::text
          OR (p.published_at IS NOT NULL AND (p.public OR $1::text IS NOT NULL)))"
    };
}
pub(crate) use readable;

macro_rules! select_post {
    () => {
        "SELECT p.id, p.slug, p.title, p.body, p.theme, p.public, p.version,
                p.published_at, p.updated_at, p.author_id, u.name AS author
         FROM posts p JOIN users u ON u.id = p.author_id "
    };
}

#[derive(sqlx::FromRow)]
pub struct Post {
    pub id: Uuid,
    pub slug: Option<String>,
    pub title: String,
    pub body: String,
    pub theme: String,
    pub public: bool,
    pub version: i32,
    pub published_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
    pub author_id: String,
    pub author: String,
}

#[derive(Serialize)]
pub struct Summary {
    id: Uuid,
    slug: Option<String>,
    title: String,
    excerpt: String,
    minutes: usize,
    theme: String,
    public: bool,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    author: String,
    mine: bool,
}

impl Summary {
    fn new(post: &Post, viewer: &Viewer) -> Self {
        Self {
            id: post.id,
            slug: post.slug.clone(),
            title: post.title.clone(),
            excerpt: excerpt(&post.body),
            minutes: reading_minutes(&post.body),
            theme: post.theme.clone(),
            public: post.public,
            published_at: post.published_at,
            updated_at: post.updated_at,
            author: post.author.clone(),
            mine: viewer.id() == Some(&post.author_id),
        }
    }
}

#[derive(Serialize)]
pub struct ReadPost {
    #[serde(flatten)]
    summary: Summary,
    html: String,
}

#[derive(Serialize)]
pub struct Source {
    id: Uuid,
    slug: Option<String>,
    title: String,
    body: String,
    theme: String,
    public: bool,
    version: i32,
    published_at: Option<DateTime<Utc>>,
}

impl From<Post> for Source {
    fn from(post: Post) -> Self {
        Self {
            id: post.id,
            slug: post.slug,
            title: post.title,
            body: post.body,
            theme: post.theme,
            public: post.public,
            version: post.version,
            published_at: post.published_at,
        }
    }
}

/// Everything the viewer may read, drafts of their own first, then newest first.
pub async fn all_readable(state: &AppState, viewer: Option<&str>) -> AppResult<Vec<Post>> {
    let posts = sqlx::query_as(concat!(
        select_post!(),
        "WHERE ",
        readable!(),
        " ORDER BY p.published_at DESC NULLS FIRST, p.updated_at DESC"
    ))
    .bind(viewer)
    .fetch_all(&state.db)
    .await?;
    Ok(posts)
}

pub async fn list(State(state): State<AppState>, viewer: Viewer) -> AppResult<Json<Vec<Summary>>> {
    Ok(Json(
        all_readable(&state, viewer.id())
            .await?
            .iter()
            .map(|post| Summary::new(post, &viewer))
            .collect(),
    ))
}

pub async fn read(
    State(state): State<AppState>,
    viewer: Viewer,
    Path(slug): Path<String>,
) -> AppResult<Json<ReadPost>> {
    let post = find_readable(&state, viewer.id(), &slug)
        .await?
        .ok_or(AppError::NotFound)?;
    Ok(Json(ReadPost {
        summary: Summary::new(&post, &viewer),
        html: state.renderer.html(&post.body),
    }))
}

pub async fn find_readable(
    state: &AppState,
    viewer: Option<&str>,
    slug: &str,
) -> AppResult<Option<Post>> {
    let post = sqlx::query_as(concat!(
        select_post!(),
        "WHERE p.slug = $2 AND ",
        readable!()
    ))
    .bind(viewer)
    .bind(slug)
    .fetch_optional(&state.db)
    .await?;
    Ok(post)
}

/// A post the user may read, by its id or its address.
pub async fn find(state: &AppState, user: &str, reference: &str) -> AppResult<Post> {
    sqlx::query_as(concat!(
        select_post!(),
        "WHERE (p.id = $2 OR p.slug = $3) AND ",
        readable!()
    ))
    .bind(user)
    .bind(Uuid::parse_str(reference).ok())
    .bind(reference)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn find_own(state: &AppState, user: &str, reference: &str) -> AppResult<Post> {
    let post = find(state, user, reference).await?;
    if post.author_id != user {
        return Err(AppError::Invalid("only its author can change a post"));
    }
    Ok(post)
}

/// The author's own post, for the editor. Someone else's is a 404.
pub async fn source(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Source>> {
    own_post(&state, id, &user.id)
        .await
        .map(|post| Json(post.into()))
}

#[derive(Serialize)]
pub struct Version {
    version: i32,
}

/// What an open editor asks every few seconds, to follow changes made elsewhere.
pub async fn version(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Version>> {
    own_post(&state, id, &user.id).await.map(|post| {
        Json(Version {
            version: post.version,
        })
    })
}

pub async fn own_post(state: &AppState, id: Uuid, author: &str) -> AppResult<Post> {
    sqlx::query_as(concat!(
        select_post!(),
        "WHERE p.id = $1 AND p.author_id = $2"
    ))
    .bind(id)
    .bind(author)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

pub async fn create(State(state): State<AppState>, Auth(user): Auth) -> AppResult<Json<Source>> {
    open_draft(&state, &user.id)
        .await
        .map(|post| Json(post.into()))
}

/// Opens a draft. An untouched one is handed back, so opening the editor and
/// leaving doesn't pile up empty drafts.
pub async fn open_draft(state: &AppState, author: &str) -> AppResult<Post> {
    let empty: Option<Uuid> = sqlx::query_scalar(
        "SELECT p.id FROM posts p
         WHERE p.author_id = $1 AND p.published_at IS NULL AND p.title = '' AND p.body = ''
           AND NOT EXISTS (SELECT 1 FROM images i WHERE i.post_id = p.id)
         LIMIT 1",
    )
    .bind(author)
    .fetch_optional(&state.db)
    .await?;

    let id = match empty {
        Some(id) => id,
        None => {
            sqlx::query_scalar("INSERT INTO posts (id, author_id) VALUES ($1, $2) RETURNING id")
                .bind(Uuid::new_v4())
                .bind(author)
                .fetch_one(&state.db)
                .await?
        }
    };
    own_post(state, id, author).await
}

#[derive(Deserialize)]
pub struct Update {
    pub title: String,
    pub body: String,
    pub theme: String,
    pub public: bool,
    pub published: bool,
    /// The version the edit started from.
    pub version: i32,
}

impl Update {
    fn check(&self) -> AppResult<()> {
        if themes::find(&self.theme).is_none() {
            return Err(AppError::Invalid("no such theme"));
        }
        if self.title.chars().count() > MAX_TITLE_CHARS {
            return Err(AppError::Invalid("the title is over 200 characters"));
        }
        if self.body.len() > MAX_BODY_BYTES {
            return Err(AppError::Invalid("the post is over 512 kB of text"));
        }
        if self.published && self.title.trim().is_empty() {
            return Err(AppError::Invalid(
                "a post needs a title before it is published",
            ));
        }
        Ok(())
    }
}

pub async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(update): Json<Update>,
) -> AppResult<Json<Source>> {
    save(&state, &user.id, id, &update)
        .await
        .map(|post| Json(post.into()))
}

pub async fn save(state: &AppState, author: &str, id: Uuid, update: &Update) -> AppResult<Post> {
    update.check()?;
    let post = own_post(state, id, author).await?;

    // The address is set at the first publish and stays, so shared links keep working.
    let slug = match post.slug {
        None if update.published => Some(free_slug(state, &update.title).await?),
        slug => slug,
    };

    let saved = sqlx::query(
        "UPDATE posts
         SET title = $4, body = $5, theme = $6, public = $7, slug = $8,
             published_at = CASE WHEN $9 THEN coalesce(published_at, now()) END,
             version = version + 1, updated_at = now()
         WHERE id = $1 AND author_id = $2 AND version = $3",
    )
    .bind(id)
    .bind(author)
    .bind(update.version)
    .bind(update.title.trim())
    .bind(&update.body)
    .bind(&update.theme)
    .bind(update.public)
    .bind(slug)
    .bind(update.published)
    .execute(&state.db)
    .await;

    match saved {
        Ok(done) if done.rows_affected() == 0 => Err(AppError::Conflict(
            "this post was changed somewhere else; reload to get that version",
        )),
        Ok(_) => own_post(state, id, author).await,
        Err(sqlx::Error::Database(err)) if err.is_unique_violation() => Err(AppError::Conflict(
            "another post just took this address; publish again",
        )),
        Err(err) => Err(err.into()),
    }
}

async fn free_slug(state: &AppState, title: &str) -> AppResult<String> {
    let base = slugify(title);
    let taken: Vec<String> =
        sqlx::query_scalar("SELECT slug FROM posts WHERE slug = $1 OR slug LIKE $1 || '-%'")
            .bind(&base)
            .fetch_all(&state.db)
            .await?;
    Ok(first_free(base, &taken))
}

fn first_free(base: String, taken: &[String]) -> String {
    if !taken.contains(&base) {
        return base;
    }
    (2..)
        .map(|n| format!("{base}-{n}"))
        .find(|slug| !taken.contains(slug))
        .unwrap_or(base)
}

pub async fn delete(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let done = sqlx::query("DELETE FROM posts WHERE id = $1 AND author_id = $2")
        .bind(id)
        .bind(&user.id)
        .execute(&state.db)
        .await?;
    if done.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct PreviewRequest {
    body: String,
}

#[derive(Serialize)]
pub struct Preview {
    html: String,
}

pub async fn preview(
    State(state): State<AppState>,
    Auth(_): Auth,
    Json(request): Json<PreviewRequest>,
) -> AppResult<Json<Preview>> {
    if request.body.len() > MAX_BODY_BYTES {
        return Err(AppError::Invalid("the post is over 512 kB of text"));
    }
    Ok(Json(Preview {
        html: state.renderer.html(&request.body),
    }))
}

#[cfg(test)]
mod tests {
    use super::first_free;

    #[test]
    fn a_taken_address_gets_the_next_number() {
        let taken = [
            "hello".to_owned(),
            "hello-2".to_owned(),
            "hello-world".to_owned(),
        ];
        assert_eq!(first_free("hello".into(), &taken), "hello-3");
        assert_eq!(first_free("hej".into(), &taken), "hej");
    }
}
