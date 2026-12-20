//! Clean rich-text editor HTML before it is stored. HTML from a form is untrusted however
//! trusted its author is: an author account is exactly what an attacker would go for.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::models::VideoProvider;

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
    "iframe",
];

const IMAGE_WIDTH: (u32, u32) = (80, 2000);

/// Text typed in a spreadsheet or a plain field, read as Markdown and stored the way the editor's
/// own output is: through `sanitize`, so raw HTML in it is held to the same allowlist.
pub fn from_markdown(text: &str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(text));

    sanitize(&html)
}

pub fn sanitize(html: &str) -> String {
    let attributes = HashMap::from([
        ("a", HashSet::from(["href", "target"])),
        ("img", HashSet::from(["src", "alt", "width", "data-image-id"])),
        ("span", HashSet::from(["style"])),
        ("ol", HashSet::from(["start"])),
        ("th", HashSet::from(["colspan", "rowspan"])),
        ("td", HashSet::from(["colspan", "rowspan"])),
        ("iframe", HashSet::from(["src"])),
    ]);

    // Every link gets noopener, so a hand-written target="_blank" can't reach back through window.opener...
    let cleaned = ammonia::Builder::default()
        .tags(TAGS.iter().copied().collect())
        .tag_attributes(attributes)
        .generic_attributes(HashSet::new())
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| match (element, attribute) {
            ("img", "width") => image_width(value).map(Cow::Owned),
            ("img", "data-image-id") => value.parse::<u64>().ok().map(|id| Cow::Owned(id.to_string())),
            ("span", "style") => colours(value).map(Cow::Owned),
            ("a", "target") => (value == "_blank").then_some(Cow::Borrowed(value)),
            ("iframe", "src") => {
                VideoProvider::resolve(value).map(|(provider, id)| Cow::Owned(provider.embed_url(&id)))
            }
            _ => Some(Cow::Borrowed(value)),
        })
        .clean(html)
        .to_string();

    rebuild_embeds(&cleaned).trim().to_owned()
}

/// Write every iframe again from nothing but its (already rebuilt) player address. None of the
/// author's markup survives an iframe: sandbox, allow and referrerpolicy are attributes they could
/// otherwise set for us. One whose src didn't resolve to an allowed host is dropped, not cleaned,
/// because there's no version of it we can vouch for.
fn rebuild_embeds(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(start) = rest.find("<iframe") {
        out.push_str(&rest[..start]);

        let after = &rest[start..];
        let Some(end) = after.find("</iframe>") else {
            rest = "";
            break;
        };

        let tag = &after[..after.find('>').unwrap_or(end)];

        if let Some(src) = attribute(tag, "src") {
            out.push_str(&format!(
                r#"<iframe src="{src}" loading="lazy" allowfullscreen referrerpolicy="strict-origin-when-cross-origin" allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture"></iframe>"#
            ));
        }

        rest = &after[end + "</iframe>".len()..];
    }

    out.push_str(rest);
    out
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = tag[start..].find('"')?;

    Some(&tag[start..start + end])
}

/// The library images a stored fragment shows, by the id the editor stamps on each one.
pub fn image_ids(html: &str) -> Vec<u64> {
    tags(html, "<img")
        .filter_map(|tag| attribute(tag, "data-image-id")?.parse().ok())
        .collect()
}

/// The videos a stored fragment frames, as (provider, id) pairs read back from each player.
pub fn video_refs(html: &str) -> Vec<(VideoProvider, String)> {
    tags(html, "<iframe")
        .filter_map(|tag| VideoProvider::resolve(attribute(tag, "src")?))
        .collect()
}

fn tags<'a>(html: &'a str, opening: &'a str) -> impl Iterator<Item = &'a str> {
    html.match_indices(opening).filter_map(move |(start, _)| {
        let rest = &html[start..];
        rest.find('>').map(|end| &rest[..end])
    })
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

    #[test]
    fn a_video_embed_is_rebuilt_and_any_other_frame_is_dropped() {
        let clean = sanitize(
            r#"<iframe src="https://www.youtube.com/watch?v=dQw4w9WgXcQ" sandbox="allow-scripts" onload="x()"></iframe><iframe src="https://evil.example/frame"></iframe><p>after</p>"#,
        );

        assert!(
            clean.starts_with(r#"<iframe src="https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ" loading="lazy""#)
        );
        assert!(!clean.contains("evil"));
        assert!(!clean.contains("sandbox"));
        assert!(!clean.contains("onload"));
        assert_eq!(clean.matches("<iframe").count(), 1);
        assert!(clean.ends_with("<p>after</p>"));
    }

    #[test]
    fn library_images_and_videos_are_read_back_from_stored_html() {
        let clean = sanitize(
            r#"<img src="/a.webp" data-image-id="12"><img src="/b.webp" data-image-id="x1"><iframe src="https://youtu.be/dQw4w9WgXcQ"></iframe>"#,
        );

        assert_eq!(super::image_ids(&clean), vec![12]);
        assert_eq!(
            super::video_refs(&clean),
            vec![(crate::models::VideoProvider::Youtube, "dQw4w9WgXcQ".to_owned())]
        );
    }
}
