//! The colour themes, from frontend/src/lib/themes.ts by way of `yarn themes`.

use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub swatches: Vec<String>,
    /// The title band and the text on it.
    pub band: String,
    pub on_band: String,
}

static THEMES: LazyLock<Vec<Theme>> =
    LazyLock::new(|| serde_json::from_str(include_str!("themes.json")).expect("generated"));

pub fn all() -> &'static [Theme] {
    &THEMES
}

pub fn find(id: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|theme| theme.id == id)
}
