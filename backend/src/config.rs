use std::env;
use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context, bail, ensure};
use axum_extra::extract::cookie::Key;
use sha2::{Digest, Sha512};

use crate::provider::Provider;

/// Signs local sessions so they survive a backend reload. Public, hence worthless
/// anywhere `DEV_AUTH` isn't already letting everyone in.
const DEV_SESSION_KEY: &[u8; 64] =
    b"local development only, signs nothing that has to stay a secret!";

/// How people sign in.
pub enum SignIn {
    /// Under any name they type.
    AnyName,
    Provider(Box<Provider>),
}

pub struct Config {
    pub bind: SocketAddr,
    pub database_url: String,
    pub static_dir: PathBuf,
    pub session_key: Key,
    pub sign_in: SignIn,
    /// How people reach the blog, without a trailing slash: links given to chat
    /// apps and MCP clients start with it.
    pub origin: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let bind = env::var("BLOG_BIND").unwrap_or_else(|_| "127.0.0.1:3010".into());
        let bind: SocketAddr = bind.parse().context("BLOG_BIND is not host:port")?;
        let origin = env::var("BLOG_ORIGIN")
            .unwrap_or_else(|_| format!("http://{bind}"))
            .trim_end_matches('/')
            .to_owned();

        let (sign_in, session_key) = if env::var("DEV_AUTH").as_deref() == Ok("1") {
            check_dev_bind(bind)?;
            (SignIn::AnyName, Key::from(DEV_SESSION_KEY))
        } else {
            check_origin(&origin)?;
            let key = required("SESSION_KEY")?;
            ensure!(
                key.len() >= 64,
                "SESSION_KEY is shorter than 64 characters; `openssl rand -hex 64` makes one"
            );
            let provider = Provider::new(
                required("OIDC_ISSUER")?,
                required("OIDC_CLIENT_ID")?,
                required("OIDC_CLIENT_SECRET")?,
                &origin,
            )?;
            (
                SignIn::Provider(Box::new(provider)),
                Key::from(&Sha512::digest(key)),
            )
        };

        Ok(Self {
            bind,
            database_url: required("DATABASE_URL")?,
            static_dir: env::var("STATIC_DIR")
                .unwrap_or_else(|_| "./dist".into())
                .into(),
            session_key,
            sign_in,
            origin,
        })
    }

    /// Cookies are kept off plain HTTP wherever the blog is served over HTTPS.
    pub fn secure_cookies(&self) -> bool {
        self.origin.starts_with("https://")
    }
}

fn required(name: &str) -> anyhow::Result<String> {
    env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .with_context(|| {
            format!("{name} is not set (see .env.example; DEV_AUTH=1 runs the local version)")
        })
}

/// `DEV_AUTH=1` takes any name, so it runs only where nobody else can reach it.
fn check_dev_bind(bind: SocketAddr) -> anyhow::Result<()> {
    if !bind.ip().is_loopback() {
        bail!("DEV_AUTH=1 lets anyone in, so it only runs on a loopback address, not {bind}");
    }
    Ok(())
}

/// Sessions and sign-in codes pass through the origin, so it is HTTPS unless it
/// never leaves this machine.
fn check_origin(origin: &str) -> anyhow::Result<()> {
    let url = url::Url::parse(origin).context("BLOG_ORIGIN is not a URL")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1"));
    ensure!(
        url.scheme() == "https" || local,
        "BLOG_ORIGIN must start with https://, not {origin}"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signing_in_under_any_name_is_loopback_only() {
        assert!(check_dev_bind("127.0.0.1:3010".parse().unwrap()).is_ok());
        assert!(check_dev_bind("0.0.0.0:3010".parse().unwrap()).is_err());
    }

    #[test]
    fn a_served_blog_needs_https() {
        assert!(check_origin("https://blog.example.org").is_ok());
        assert!(check_origin("http://localhost:3010").is_ok());
        assert!(check_origin("http://blog.example.org").is_err());
        assert!(check_origin("blog.example.org").is_err());
    }
}
