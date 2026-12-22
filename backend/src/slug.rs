const MAX_LEN: usize = 80;

/// A title as a URL segment: ASCII letters, digits and single hyphens. Never empty.
pub fn slugify(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        let c = match c {
            'ä' | 'å' | 'á' | 'à' | 'â' | 'ã' => 'a',
            'ö' | 'ø' | 'ó' | 'ò' | 'ô' | 'õ' => 'o',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'ü' | 'ú' | 'ù' | 'û' => 'u',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if c != '\'' && c != '’' && !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= MAX_LEN {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "post".into()
    } else {
        slug.into()
    }
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn titles_become_url_segments() {
        assert_eq!(
            slugify("Run Qwen4 locally, on a Mac!"),
            "run-qwen4-locally-on-a-mac"
        );
        assert_eq!(slugify("Yötyö & Åland"), "yotyo-aland");
        assert_eq!(slugify("it's fine"), "its-fine");
        assert_eq!(slugify("日本"), "post");
        assert!(slugify(&"long ".repeat(40)).len() <= 80);
    }
}
