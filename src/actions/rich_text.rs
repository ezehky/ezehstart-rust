//! Clean rich-text editor HTML before it is stored. HTML from a form is untrusted however
//! trusted its author is: an author account is exactly what an attacker would go for.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const TAGS: &[&str] = &[
    "p",
    "br",
    "strong",
    "b",
    "em",
    "i",
    "u",
    "s",
    "sub",
    "sup",
    "a",
    "span",
    "ul",
    "ol",
    "li",
    "h2",
    "h3",
    "h4",
    "blockquote",
    "code",
    "pre",
    "img",
    "hr",
    "figure",
    "figcaption",
    "table",
    "colgroup",
    "col",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
];

const IMAGE_WIDTH: (u32, u32) = (80, 2000);

pub fn sanitize(html: &str) -> String {
    let attributes = HashMap::from([
        ("a", HashSet::from(["href", "target"])),
        ("img", HashSet::from(["src", "alt", "width"])),
        ("span", HashSet::from(["style"])),
        ("ol", HashSet::from(["start"])),
        ("th", HashSet::from(["colspan", "rowspan"])),
        ("td", HashSet::from(["colspan", "rowspan"])),
    ]);

    // Every link gets noopener, so a hand-written target="_blank" can't reach back through window.opener...
    ammonia::Builder::default()
        .tags(TAGS.iter().copied().collect())
        .tag_attributes(attributes)
        .generic_attributes(HashSet::new())
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("img", "width") => image_width(value).map(Cow::Owned),
            ("span", "style") => colours(value).map(Cow::Owned),
            ("a", "target") => (value == "_blank").then_some(Cow::Borrowed(value)),
            _ => Some(Cow::Borrowed(value)),
        })
        .clean(html)
        .to_string()
        .trim()
        .to_owned()
}

/// The visible text of a fragment, with every tag gone and entities decoded.
pub fn text(html: &str) -> String {
    let stripped = ammonia::Builder::empty().clean(html).to_string();

    stripped
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

/// A plain number held to what a reader can be served; anything else loses the attribute.
fn image_width(value: &str) -> Option<String> {
    let width: u32 = value.trim().parse().ok()?;

    Some(width.clamp(IMAGE_WIDTH.0, IMAGE_WIDTH.1).to_string())
}

/// A span carries the text and background colour the editor writes, and nothing else: a style
/// can load a url(), cover the page with position: fixed, or hide text.
fn colours(style: &str) -> Option<String> {
    let kept: Vec<String> = style
        .split(';')
        .filter_map(|declaration| {
            let (property, value) = declaration.split_once(':')?;
            let property = property.trim().to_ascii_lowercase();
            let value = value.trim().to_ascii_lowercase();

            (matches!(property.as_str(), "color" | "background-color") && is_colour(&value))
                .then(|| format!("{property}: {value}"))
        })
        .collect();

    (!kept.is_empty()).then(|| kept.join("; "))
}

fn is_colour(value: &str) -> bool {
    let hex = value
        .strip_prefix('#')
        .is_some_and(|digits| matches!(digits.len(), 3..=8) && digits.chars().all(|c| c.is_ascii_hexdigit()));
    let function = ["rgb(", "rgba("].iter().any(|prefix| value.starts_with(prefix))
        && value.ends_with(')')
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ,.%/()".contains(c))
        && !value.contains("url");
    let named = !value.is_empty() && value.chars().all(|c| c.is_ascii_alphabetic());

    hex || function || named
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_handlers_and_hostile_urls_are_removed() {
        let clean = sanitize(
            r#"<p onclick="x()">Hi<script>alert(1)</script></p><a href="javascript:alert(1)">x</a><img src="data:image/png;base64,AA">"#,
        );

        assert!(!clean.contains("script"));
        assert!(!clean.contains("onclick"));
        assert!(!clean.contains("javascript"));
        assert!(!clean.contains("data:"));
    }

    #[test]
    fn links_open_safely_and_widths_and_colours_are_held() {
        let clean = sanitize(
            r#"<a href="https://example.com" target="_blank">x</a><img src="/a.png" width="99999"><span style="color: red; position: fixed; background-color: url(x)">y</span>"#,
        );

        assert!(clean.contains(r#"rel="noopener noreferrer""#));
        assert!(clean.contains(r#"width="2000""#));
        assert!(clean.contains(r#"<span style="color: red">"#));
    }
}
