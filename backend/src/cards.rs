//! The picture a chat app shows for a link: the title on the post's own colours.

use std::collections::HashMap;
use std::sync::LazyLock;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use resvg::{tiny_skia, usvg};
use tokio::sync::Mutex;
use ttf_parser::Face;

use crate::AppState;
use crate::error::{AppError, AppResult};
use crate::posts::find_readable;
use crate::spa::escape;
use crate::themes::{self, Theme};

pub const WIDTH: u32 = 1200;
pub const HEIGHT: u32 = 630;

const FONT: &[u8] = include_bytes!("../assets/SpaceGrotesk-Bold.ttf");
/// The colours take the right side, the title what is left of it.
const TEXT_WIDTH: f32 = 730.0;
/// Title sizes with the lines each has room for, biggest first.
const SIZES: [(f32, usize); 4] = [(84.0, 3), (68.0, 4), (56.0, 5), (46.0, 6)];

static FACE: LazyLock<Face<'static>> =
    LazyLock::new(|| Face::parse(FONT, 0).expect("the bundled font parses"));

/// Theme, title and byline: all a card shows.
type Shows = (&'static str, String, String);

/// Cards already drawn. The lock is held while drawing, so requests can't pile up work.
static DRAWN: LazyLock<Mutex<HashMap<Shows, Bytes>>> = LazyLock::new(Mutex::default);
const MAX_DRAWN: usize = 200;

/// The one bundled font, for all text.
struct OneFont;

impl usvg::FontResolver for OneFont {
    fn select_font(&self, _: &usvg::Font) -> Option<usvg::FontKey> {
        Some(usvg::FontKey(0))
    }

    fn select_fallback(
        &self,
        _: char,
        _: &usvg::Font,
        _: &[usvg::FontKey],
    ) -> Option<usvg::FontKey> {
        None
    }

    fn load(&self, _: usvg::FontKey) -> Option<usvg::FontData> {
        Some(usvg::FontData::new(FONT, 0))
    }
}

pub async fn front_page(State(state): State<AppState>) -> AppResult<Response> {
    let halo = themes::find("halo").ok_or(AppError::NotFound)?;
    let address = &state.cfg.origin;
    let address = address.split_once("://").map_or("", |(_, rest)| rest);
    respond(halo, "posts from the crew".into(), address.into()).await
}

/// Chat apps fetch without a session, so only public posts have a card.
pub async fn post(State(state): State<AppState>, Path(slug): Path<String>) -> AppResult<Response> {
    let slug = slug.strip_suffix(".png").ok_or(AppError::NotFound)?;
    let post = find_readable(&state, None, slug)
        .await?
        .ok_or(AppError::NotFound)?;
    let theme = themes::find(&post.theme).ok_or(AppError::NotFound)?;
    respond(theme, post.title, post.author).await
}

async fn respond(theme: &'static Theme, title: String, byline: String) -> AppResult<Response> {
    let shows = (theme.id.as_str(), title, byline);
    let mut drawn = DRAWN.lock().await;
    let png = if let Some(png) = drawn.get(&shows) {
        png.clone()
    } else {
        let (_, title, byline) = shows.clone();
        let png: Bytes = tokio::task::spawn_blocking(move || draw(theme, &title, &byline))
            .await
            .ok()
            .flatten()
            .ok_or(AppError::NotFound)?
            .into();
        if drawn.len() >= MAX_DRAWN {
            drawn.clear();
        }
        drawn.insert(shows, png.clone());
        png
    };
    drop(drawn);
    let headers = [
        (header::CONTENT_TYPE, "image/png"),
        (header::CACHE_CONTROL, "public, max-age=86400"),
    ];
    Ok((headers, png).into_response())
}

fn draw(theme: &Theme, title: &str, byline: &str) -> Option<Vec<u8>> {
    let resolvers = usvg::Resolvers {
        font: &OneFont,
        ..Default::default()
    };
    let svg = svg(theme, title, byline);
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).ok()?;
    let mut picture = tiny_skia::Pixmap::new(WIDTH, HEIGHT)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut picture.as_mut(),
    );
    picture.encode_png().ok()
}

fn svg(theme: &Theme, title: &str, byline: &str) -> String {
    let (size, lines) = fit(title);
    let line_height = size * 1.12;
    // Centred between the wordmark above and the byline below.
    let first = 330.0 - line_height * (lines.len() as f32 - 1.0) / 2.0 + size * 0.34;
    let title: String = lines
        .iter()
        .zip(0u8..)
        .map(|(line, n)| {
            let y = first + line_height * f32::from(n);
            format!(
                r#"<text x="80" y="{y}" font-size="{size}">{}</text>"#,
                escape(line)
            )
        })
        .collect();
    let byline = escape(&clip(byline, 30.0));
    let swatches = plate(&theme.swatches);
    let (band, ink) = (&theme.band, &theme.on_band);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">
<rect width="{WIDTH}" height="{HEIGHT}" fill="{band}"/>{swatches}
<g fill="{ink}">
<g transform="translate(80 58) scale(.75)" fill="none" stroke="{ink}" stroke-linecap="round" stroke-width="3">
<circle cx="32" cy="32" r="15"/>
<path stroke-width="2.5" d="M32 8v15M32 41v15M8 32h15M41 32h15M15 15l10.6 10.6M38.4 38.4 49 49M49 15 38.4 25.6M25.6 38.4 15 49"/>
<circle cx="32" cy="32" r="5" fill="{ink}" stroke="none"/></g>
<text x="146" y="92" font-size="30">captain's blog</text>
{title}<text x="80" y="566" font-size="30">{byline}</text></g></svg>"#
    )
}

/// The colours the way the cards on the front page have them: the first leads.
fn plate(swatches: &[String]) -> String {
    let (left, width, height) = (880.0, WIDTH as f32 - 880.0, HEIGHT as f32);
    let total: f32 = swatches.len() as f32 + 2.0;
    let mut y = 0.0;
    let mut out = String::new();
    for (i, colour) in swatches.iter().enumerate() {
        let tall = height * if i == 0 { 3.0 } else { 1.0 } / total;
        out += &format!(
            r#"<rect x="{left}" y="{y}" width="{width}" height="{}" fill="{colour}"/>"#,
            tall + 1.0
        );
        y += tall;
    }
    out
}

/// The biggest size the whole title fits at; the smallest cuts it short.
fn fit(title: &str) -> (f32, Vec<String>) {
    for (size, room) in SIZES {
        let lines = wrap(title, size);
        if lines.len() <= room && lines.iter().all(|line| measure(line, size) <= TEXT_WIDTH) {
            return (size, lines);
        }
    }
    let (size, room) = SIZES[SIZES.len() - 1];
    let mut lines = wrap(title, size);
    if lines.len() > room {
        lines.truncate(room);
        if let Some(last) = lines.last_mut() {
            last.push('…');
        }
    }
    (size, lines.iter().map(|line| clip(line, size)).collect())
}

fn wrap(text: &str, size: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if measure(&format!("{line} {word}"), size) <= TEXT_WIDTH => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_owned()),
        }
    }
    lines
}

fn clip(line: &str, size: f32) -> String {
    if measure(line, size) <= TEXT_WIDTH {
        return line.to_owned();
    }
    let mut kept = line.trim_end_matches('…').to_owned();
    while measure(&format!("{kept}…"), size) > TEXT_WIDTH && kept.pop().is_some() {}
    format!("{}…", kept.trim_end())
}

fn measure(text: &str, size: f32) -> f32 {
    let units: u32 = text
        .chars()
        .map(|c| {
            FACE.glyph_index(c)
                .and_then(|glyph| FACE.glyph_hor_advance(glyph))
                .map_or(0, u32::from)
        })
        .sum();
    units as f32 / f32::from(FACE.units_per_em()) * size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_title_stays_on_the_card() {
        let long = "word ".repeat(40);
        let unbroken = "x".repeat(200);
        for title in ["Hi", "Run Qwen4 locally on a Mac", &long, &unbroken] {
            let (size, lines) = fit(title);
            assert!(lines.len() <= 6, "{title}");
            assert!(lines.iter().all(|line| measure(line, size) <= TEXT_WIDTH));
        }
        assert!(fit(&long).1.last().unwrap().ends_with('…'));
        assert_eq!(fit("Hi").0, SIZES[0].0);
    }

    #[test]
    fn a_card_is_drawn_in_every_theme_and_escapes_the_title() {
        for theme in themes::all() {
            let png = draw(theme, "<b> & \"friends\"", "Aino").unwrap();
            assert!(png.starts_with(b"\x89PNG"), "{}", theme.id);
        }
    }
}
