//! The built SPA: a file under `static_dir`, or `index.html` with 200 so the
//! client router owns the route.

use std::path::Path;

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};
use base64::Engine as _;
use sha2::{Digest, Sha256};
use tower_http::set_header::SetResponseHeaderLayer;

use crate::AppState;
use crate::cards::{HEIGHT, WIDTH};
use crate::markdown::excerpt;
use crate::posts::{Post, find_readable};

pub async fn serve(State(state): State<AppState>, uri: Uri) -> Response {
    let base = &state.cfg.static_dir;
    let rel = uri.path().trim_start_matches('/');
    let is_spa = !["api/", "auth/", "oauth/", ".well-known/"]
        .iter()
        .any(|prefix| rel.starts_with(prefix));
    if !is_spa {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    if !rel.is_empty()
        && let (Ok(file), Ok(root)) = (base.join(rel).canonicalize(), base.canonicalize())
        && file.starts_with(&root)
        && file.is_file()
        && let Ok(bytes) = tokio::fs::read(&file).await
    {
        let mime = mime_guess::from_path(&file).first_or_octet_stream();
        let cache = if rel.starts_with("_app/immutable/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        let headers = [
            (header::CONTENT_TYPE, mime.as_ref()),
            (header::CACHE_CONTROL, cache),
        ];
        return (headers, bytes).into_response();
    }

    let Ok(html) = tokio::fs::read_to_string(base.join("index.html")).await else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let html = html.replacen("<title>blog</title>", &link_preview(&state, rel).await, 1);
    ([(header::CACHE_CONTROL, "no-cache")], Html(html)).into_response()
}

/// Title, description and picture for search engines and for chat apps that unfurl
/// links. They fetch without a session, so the lookup is a signed-out one: an
/// internal post looks like the front page.
async fn link_preview(state: &AppState, path: &str) -> String {
    let origin = &state.cfg.origin;
    let post = match path.strip_prefix("posts/") {
        Some(slug) => find_readable(state, None, slug)
            .await
            .unwrap_or_else(|err| {
                tracing::error!(?err, "link preview lookup failed");
                None
            }),
        None => None,
    };
    let (kind, title, description, url, picture) = match post {
        Some(Post {
            slug: Some(slug),
            title,
            body,
            version,
            ..
        }) => (
            "article",
            title,
            excerpt(&body),
            format!("{origin}/posts/{slug}"),
            // The version makes a new address when the title or the colours change.
            format!("{origin}/api/cards/{slug}.png?v={version}"),
        ),
        _ => (
            "website",
            "captain's blog".to_owned(),
            "Posts from the crew.".to_owned(),
            format!("{origin}/"),
            format!("{origin}/api/card.png"),
        ),
    };
    let [title, description, url, picture] = [title, description, url, picture].map(|s| escape(&s));
    format!(
        r#"<title>{title}</title>
<meta name="description" content="{description}">
<meta property="og:site_name" content="captain's blog">
<meta property="og:type" content="{kind}">
<meta property="og:title" content="{title}">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{url}">
<meta property="og:image" content="{picture}">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="{WIDTH}">
<meta property="og:image:height" content="{HEIGHT}">
<meta property="og:image:alt" content="{title}">
<meta name="twitter:card" content="summary_large_image">"#
    )
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Same-origin only. SvelteKit boots from an inline script with a per-build
/// identifier, so its hash is computed from the index.html being served.
pub fn csp_layer(static_dir: &Path) -> SetResponseHeaderLayer<HeaderValue> {
    let html = std::fs::read_to_string(static_dir.join("index.html")).unwrap_or_default();
    let hashes: String = inline_scripts(&html)
        .into_iter()
        .map(|body| {
            let digest = Sha256::digest(body.as_bytes());
            let hash = base64::engine::general_purpose::STANDARD.encode(digest);
            format!(" 'sha256-{hash}'")
        })
        .collect();
    let csp = format!(
        "default-src 'self'; script-src 'self'{hashes}; style-src 'self' 'unsafe-inline'; \
         font-src 'self' data:; img-src 'self' data: blob:; connect-src 'self'; \
         manifest-src 'self'; frame-ancestors 'none'; base-uri 'self'; object-src 'none'; \
         form-action 'self'"
    );
    let value = HeaderValue::from_str(&csp).expect("base64 hashes are valid header text");
    SetResponseHeaderLayer::if_not_present(header::CONTENT_SECURITY_POLICY, value)
}

/// Bodies of the `<script>` elements without a `src`.
fn inline_scripts(html: &str) -> Vec<&str> {
    let lower = html.to_ascii_lowercase();
    let mut scripts = Vec::new();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find("<script") {
        let open = cursor + found;
        let Some(tag_len) = lower[open..].find('>') else {
            break;
        };
        let start = open + tag_len + 1;
        let Some(body_len) = lower[start..].find("</script") else {
            break;
        };
        if !lower[open..start].contains(" src=") {
            scripts.push(&html[start..start + body_len]);
        }
        cursor = start + body_len;
    }
    scripts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_scripts_are_found_and_external_ones_skipped() {
        let html = "<script>boot()</script><script type=\"module\" src=\"/a.js\"></script>";
        assert_eq!(inline_scripts(html), ["boot()"]);
    }

    #[test]
    fn a_title_cannot_leave_its_attribute() {
        assert_eq!(escape("\"><script>"), "&quot;&gt;&lt;script&gt;");
    }
}
