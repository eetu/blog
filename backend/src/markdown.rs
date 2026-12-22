//! Markdown to HTML that is safe to put on the page. Preview and published post
//! go through the same renderer, so what the author sees is what gets published.

use std::borrow::Cow;

use ammonia::Builder;
use comrak::nodes::NodeValue;
use comrak::plugins::syntect::{SyntectAdapter, SyntectAdapterBuilder};
use comrak::{Arena, Options, markdown_to_html_with_plugins, options, parse_document};

const EXCERPT_CHARS: usize = 200;
const WORDS_PER_MINUTE: usize = 220;

/// Class prefixes the renderer itself writes. Any other class is an author's raw
/// HTML reaching for the app's own styles.
const CLASSES: [&str; 6] = [
    "anchor",
    "hl-",
    "language-",
    "syntax-highlighting",
    "markdown-alert",
    "footnote",
];

pub struct Renderer {
    highlighter: SyntectAdapter,
    sanitizer: Builder<'static>,
}

impl Renderer {
    pub fn new() -> Self {
        let mut sanitizer = Builder::default();
        sanitizer
            .add_tags(["input", "section"])
            .add_tag_attributes("input", ["type", "checked", "disabled"])
            .add_tag_attributes("a", ["id", "aria-hidden"])
            .add_tag_attributes("li", ["id"])
            .add_tag_attributes("h1", ["id"])
            .add_tag_attributes("h2", ["id"])
            .add_tag_attributes("h3", ["id"])
            .add_tag_attributes("h4", ["id"])
            .add_tag_attributes("h5", ["id"])
            .add_tag_attributes("h6", ["id"])
            .add_tag_attributes("details", ["open"])
            .add_generic_attributes(["class"])
            .attribute_filter(filter_attribute);
        Self {
            highlighter: SyntectAdapterBuilder::new()
                .css_with_class_prefix("hl-")
                .build(),
            sanitizer,
        }
    }

    pub fn html(&self, markdown: &str) -> String {
        let mut plugins = options::Plugins::default();
        plugins.render.codefence_syntax_highlighter = Some(&self.highlighter);
        let html = markdown_to_html_with_plugins(markdown, &options(), &plugins);
        self.sanitizer.clean(&html).to_string()
    }
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.footnotes = true;
    options.extension.alerts = true;
    options.extension.header_id_prefix = Some(String::new());
    // Raw HTML passes here because the sanitizer runs on everything after it.
    options.render.r#unsafe = true;
    options
}

fn filter_attribute<'u>(element: &str, attribute: &str, value: &'u str) -> Option<Cow<'u, str>> {
    match (element, attribute) {
        (_, "class") => {
            let kept: Vec<&str> = value
                .split_ascii_whitespace()
                .filter(|class| CLASSES.iter().any(|prefix| class.starts_with(prefix)))
                .collect();
            (!kept.is_empty()).then(|| kept.join(" ").into())
        }
        // Without a src the page shows the alt text. The CSP blocks other hosts anyway.
        ("img", "src") => value.starts_with("/api/images/").then_some(value.into()),
        ("input", "type") => (value == "checkbox").then_some(value.into()),
        _ => Some(value.into()),
    }
}

/// The first paragraph as plain text, cut at a word.
pub fn excerpt(markdown: &str) -> String {
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options());
    let text = root
        .children()
        .filter(|node| matches!(node.data().value, NodeValue::Paragraph))
        .map(|node| {
            let mut text = String::new();
            for child in node.descendants() {
                match &child.data().value {
                    NodeValue::Text(t) => text.push_str(t),
                    NodeValue::Code(code) => text.push_str(&code.literal),
                    NodeValue::SoftBreak | NodeValue::LineBreak => text.push(' '),
                    _ => {}
                }
            }
            text.trim().to_owned()
        })
        .find(|text| !text.is_empty())
        .unwrap_or_default();

    if text.chars().count() <= EXCERPT_CHARS {
        return text;
    }
    let cut: String = text.chars().take(EXCERPT_CHARS).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([',', '.', ';', ':']))
}

pub fn reading_minutes(markdown: &str) -> usize {
    markdown
        .split_whitespace()
        .count()
        .div_ceil(WORDS_PER_MINUTE)
        .max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn html(markdown: &str) -> String {
        Renderer::new().html(markdown)
    }

    #[test]
    fn scripts_handlers_and_foreign_classes_are_dropped() {
        let out = html(
            "<script>alert(1)</script><p onclick=\"x()\" class=\"halo-veil\">hi</p>\n\n\
             [link](javascript:alert(1)) <iframe src=\"https://example.com\"></iframe>\n\n\
             <input type=\"password\">",
        );
        for banned in [
            "<script",
            "onclick",
            "halo-veil",
            "javascript:",
            "<iframe",
            "password",
        ] {
            assert!(!out.contains(banned), "{banned} survived in {out}");
        }
        assert!(out.contains("hi"));
    }

    #[test]
    fn only_uploaded_images_load() {
        assert!(html("![a](/api/images/1)").contains("src=\"/api/images/1\""));
        let foreign = html("![panda](https://example.com/panda.png)");
        assert!(!foreign.contains("example.com"));
        assert!(foreign.contains("alt=\"panda\""));
    }

    #[test]
    fn tables_tasks_anchors_and_highlighting_render() {
        let out = html("## Before you start\n\n|a|b|\n|-|-|\n|1|2|\n\n- [x] done\n");
        assert!(out.contains("<table>"));
        assert!(out.contains("type=\"checkbox\""));
        assert!(out.contains("id=\"before-you-start\""));
        assert!(html("```sh\necho hi # note\n```").contains("hl-comment"));
    }

    #[test]
    fn the_excerpt_is_the_first_paragraph_as_text() {
        let markdown =
            "## Heading\n\n![pic](/api/images/1)\n\nRun *it* with `just dev`\nnow.\n\nNo.";
        assert_eq!(excerpt(markdown), "pic");
        assert_eq!(
            excerpt("## Heading\n\nRun *it* with `just dev`\nnow.\n\nNo."),
            "Run it with just dev now."
        );
        let long = excerpt(&"word ".repeat(100));
        assert!(long.ends_with("word…") && long.chars().count() <= EXCERPT_CHARS + 1);
    }
}
