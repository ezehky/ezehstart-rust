//! What the email editor sends, made safe to store. Content arrives as JSON text, is read into
//! `EmailContent`, and every colour, address, number and piece of markup is checked here, so
//! the renderer never has to: a colour is a hex value or nothing, a link is a web address, a
//! mail address or a single `{{token}}`, and markup goes through `rich_text::sanitize`.

use std::collections::BTreeSet;

use crate::actions::rich_text;
use crate::models::{Block, EmailContent, EmailDesign, PostsMode, SocialLink, SocialSource};

pub const MAX_BLOCKS: usize = 200;

pub fn parse_content(json: &str) -> Result<EmailContent, String> {
    let content: EmailContent =
        serde_json::from_str(json).map_err(|_| "The email content could not be read. Reload the editor.".to_owned())?;

    if count(&content) > MAX_BLOCKS {
        return Err(format!("An email holds at most {MAX_BLOCKS} blocks."));
    }

    Ok(clean(content, true))
}

pub fn parse_design(json: &str) -> Result<EmailDesign, String> {
    let design: EmailDesign = serde_json::from_str(json)
        .map_err(|_| "The design settings could not be read. Reload the editor.".to_owned())?;

    Ok(clean_design(design))
}

fn count(content: &EmailContent) -> usize {
    content
        .blocks
        .iter()
        .map(|block| match block {
            Block::Columns { columns } => 1 + columns.iter().map(count).sum::<usize>(),
            _ => 1,
        })
        .sum()
}

/// A hex colour, or None.
pub fn color(value: Option<String>) -> Option<String> {
    let value = value?.trim().to_ascii_lowercase();
    let digits = value.strip_prefix('#')?;

    (matches!(digits.len(), 3 | 6) && digits.chars().all(|c| c.is_ascii_hexdigit())).then_some(value)
}

fn color_or(value: String, fallback: &str) -> String {
    color(Some(value)).unwrap_or_else(|| fallback.to_owned())
}

/// A link a reader may follow, or an empty string.
pub fn link(value: &str) -> String {
    let value = value.trim();
    let token = value.starts_with("{{") && value.ends_with("}}") && value.matches("{{").count() == 1;
    let web = url::Url::parse(value).is_ok_and(|url| match url.scheme() {
        "http" | "https" => url.host().is_some(),
        "mailto" => true,
        _ => false,
    });

    if (token || web)
        && !value
            .chars()
            .any(|c| c == '"' || c == '<' || c == '>' || c.is_whitespace())
    {
        value.to_owned()
    } else {
        String::new()
    }
}

fn plain(value: String, max: usize) -> String {
    value.trim().chars().take(max).collect()
}

/// `columns_allowed` is false inside a column, so columns never nest.
pub fn clean(content: EmailContent, columns_allowed: bool) -> EmailContent {
    let blocks = content
        .blocks
        .into_iter()
        .filter_map(|block| clean_block(block, columns_allowed))
        .collect();

    EmailContent { blocks }
}

fn clean_block(block: Block, columns_allowed: bool) -> Option<Block> {
    Some(match block {
        Block::Heading {
            text,
            level,
            align,
            color: tint,
        } => Block::Heading {
            text: plain(text, 300),
            level,
            align,
            color: color(tint),
        },
        Block::Paragraph {
            html,
            align,
            color: tint,
        } => Block::Paragraph {
            html: rich_text::sanitize(&html),
            align,
            color: color(tint),
        },
        Block::Button {
            text,
            url,
            align,
            background,
            color: tint,
            radius,
        } => Block::Button {
            text: plain(text, 100),
            url: link(&url),
            align,
            background: color(background),
            color: color(tint),
            radius: radius.min(40),
        },
        Block::Divider { color: tint, thickness } => Block::Divider {
            color: color(tint),
            thickness: thickness.clamp(1, 8),
        },
        Block::Spacer { height } => Block::Spacer {
            height: height.clamp(4, 120),
        },
        Block::Image {
            image_id,
            alt,
            link_url,
            width,
            align,
        } => Block::Image {
            image_id,
            alt: plain(alt, 200),
            link_url: link(&link_url),
            width: width.clamp(10, 100),
            align,
        },
        Block::Html { html } => Block::Html {
            html: rich_text::sanitize(&html),
        },
        Block::Posts {
            mode,
            post_id,
            category_id,
            tag_id,
            limit,
            layout,
            show_image,
            show_excerpt,
            show_date,
            button_text,
        } => Block::Posts {
            mode,
            post_id: post_id.filter(|_| mode == PostsMode::Specific),
            category_id: category_id.filter(|_| mode == PostsMode::Category),
            tag_id: tag_id.filter(|_| mode == PostsMode::Tag),
            limit: limit.clamp(1, 6),
            layout,
            show_image,
            show_excerpt,
            show_date,
            button_text: plain(button_text, 40),
        },
        Block::Related {
            post_id,
            limit,
            heading,
            layout,
            show_image,
            show_excerpt,
            show_date,
            button_text,
        } => Block::Related {
            post_id,
            limit: limit.clamp(1, 6),
            heading: plain(heading, 120),
            layout,
            show_image,
            show_excerpt,
            show_date,
            button_text: plain(button_text, 40),
        },
        Block::Logo {
            variant,
            width,
            align,
            link_url,
        } => Block::Logo {
            variant,
            width: width.clamp(16, 600),
            align,
            link_url: link(&link_url),
        },
        Block::Socials {
            source,
            links,
            style,
            variant,
            size,
            align,
        } => Block::Socials {
            source,
            links: match source {
                SocialSource::Site => Vec::new(),
                SocialSource::Custom => links
                    .into_iter()
                    .take(12)
                    .map(|social| SocialLink {
                        platform: social.platform,
                        label: plain(social.label, 40),
                        url: link(&social.url),
                    })
                    .filter(|social| !social.url.is_empty())
                    .collect(),
            },
            style,
            variant,
            size: size.clamp(16, 48),
            align,
        },
        Block::Columns { columns } if columns_allowed => Block::Columns {
            columns: columns.into_iter().take(3).map(|column| clean(column, false)).collect(),
        },
        Block::Columns { .. } => return None,
        Block::Section { email_section_id } => Block::Section { email_section_id },
    })
}

pub fn clean_design(design: EmailDesign) -> EmailDesign {
    let fallback = EmailDesign::default();

    EmailDesign {
        background: color_or(design.background, &fallback.background),
        content_background: color_or(design.content_background, &fallback.content_background),
        text_color: color_or(design.text_color, &fallback.text_color),
        brand: color_or(design.brand, &fallback.brand),
        width: design.width.clamp(480, 800),
        font: design.font,
        accent_bar: design.accent_bar,
    }
}

/// Every library image the content shows, columns included, for usages and rendering.
pub fn image_ids(content: &EmailContent) -> BTreeSet<u64> {
    let mut ids = BTreeSet::new();

    for block in &content.blocks {
        match block {
            Block::Image { image_id: Some(id), .. } => {
                ids.insert(*id);
            }
            Block::Paragraph { html, .. } | Block::Html { html } => ids.extend(rich_text::image_ids(html)),
            Block::Columns { columns } => columns.iter().for_each(|column| ids.extend(image_ids(column))),
            _ => {}
        }
    }

    ids
}

pub fn section_ids(content: &EmailContent) -> BTreeSet<u64> {
    let mut ids = BTreeSet::new();

    for block in &content.blocks {
        match block {
            Block::Section {
                email_section_id: Some(id),
            } => {
                ids.insert(*id);
            }
            Block::Columns { columns } => columns.iter().for_each(|column| ids.extend(section_ids(column))),
            _ => {}
        }
    }

    ids
}

/// What a posts block asks the blog for, so each distinct question is read once per email.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PostQuery {
    Latest(u32),
    Specific(u64),
    Category(u64, u32),
    Tag(u64, u32),
    Related(u64, u32),
}

impl PostQuery {
    /// None for a block still missing its post, category or tag: it renders as nothing.
    pub fn of(block: &Block) -> Option<Self> {
        match *block {
            Block::Posts {
                mode,
                post_id,
                category_id,
                tag_id,
                limit,
                ..
            } => match mode {
                PostsMode::Latest => Some(Self::Latest(limit)),
                PostsMode::Specific => post_id.map(Self::Specific),
                PostsMode::Category => category_id.map(|id| Self::Category(id, limit)),
                PostsMode::Tag => tag_id.map(|id| Self::Tag(id, limit)),
            },
            Block::Related { post_id, limit, .. } => post_id.map(|id| Self::Related(id, limit)),
            _ => None,
        }
    }
}

pub fn post_queries(content: &EmailContent) -> BTreeSet<PostQuery> {
    let mut queries = BTreeSet::new();

    for block in &content.blocks {
        match block {
            Block::Columns { columns } => columns.iter().for_each(|column| queries.extend(post_queries(column))),
            block => queries.extend(PostQuery::of(block)),
        }
    }

    queries
}

pub fn uses_branding(content: &EmailContent) -> bool {
    content.blocks.iter().any(|block| match block {
        Block::Logo { .. } => true,
        Block::Columns { columns } => columns.iter().any(uses_branding),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_links_are_checked() {
        assert_eq!(color(Some("#ABC".into())).as_deref(), Some("#abc"));
        assert_eq!(color(Some("red;background:url(x)".into())), None);
        assert_eq!(link("https://example.com/a?b=1"), "https://example.com/a?b=1");
        assert_eq!(link("{{unsubscribe_url}}"), "{{unsubscribe_url}}");
        assert_eq!(link("javascript:alert(1)"), "");
        assert_eq!(link("https://example.com\" onclick=\"x"), "");
    }

    #[test]
    fn columns_never_nest_and_markup_is_sanitized() {
        let content: EmailContent = serde_json::from_value(serde_json::json!({
            "blocks": [
                { "id": "a", "type": "columns", "data": { "columns": [
                    { "blocks": [{ "type": "columns", "data": { "columns": [] } }] },
                    { "blocks": [{ "type": "html", "data": { "html": "<p>Hi<script>x()</script></p>" } }] }
                ] } }
            ]
        }))
        .unwrap();

        let cleaned = clean(content, true);
        let Block::Columns { columns } = &cleaned.blocks[0] else {
            panic!()
        };

        assert!(columns[0].blocks.is_empty());
        assert_eq!(
            columns[1].blocks[0],
            Block::Html {
                html: "<p>Hi</p>".into()
            }
        );
    }
}
