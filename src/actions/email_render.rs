//! Turns stored email content into the HTML an inbox shows. Everything the blocks point at
//! (library images, saved sections, the latest posts) is read first into `Resources`, so the
//! rendering itself is a plain function of its inputs. Tables and inline styles throughout,
//! because that is what mail clients still understand.

use std::collections::HashMap;

use laravel::prelude::*;

use crate::actions::email_content::PostQuery;
use crate::actions::{blog, email_content, newsletter};
use crate::models::{
    Block, CardLayout, Category, EmailContent, EmailDesign, EmailSection, HeadingLevel, IconVariant, Image,
    LogoVariant, Post, SiteConfig, SocialSource, SocialStyle, Tag, User,
};

/// Who the email is for, as far as the `{{tokens}}` care.
#[derive(Clone, Debug, Default)]
pub struct Reader {
    pub name: Option<String>,
    pub email: Option<String>,
}

impl Reader {
    pub fn of(user: &User) -> Self {
        Self {
            name: Some(user.name.clone()),
            email: Some(user.email.clone()),
        }
    }

    pub fn address(email: &str, user: Option<&User>) -> Self {
        Self {
            name: user.map(|user| user.name.clone()),
            email: Some(email.to_owned()),
        }
    }
}

/// The values `{{tokens}}` resolve to.
pub struct Variables {
    values: HashMap<&'static str, String>,
}

impl Variables {
    pub fn new(config: &SiteConfig, reader: &Reader) -> laravel::Result<Self> {
        let mut values = HashMap::new();
        let general = &config.general;

        values.insert("site.name", general.name.clone());
        values.insert("site.url", laravel::url::to("/").to_string());
        values.insert("site.email", general.email.clone());
        values.insert("site.phone", general.phone.clone());
        values.insert("site.address", general.address.clone());
        values.insert("current_year", laravel::now().year().to_string());
        values.insert("unsubscribe_url", "#".to_owned());

        if let Some(name) = &reader.name {
            values.insert("user.name", name.clone());
            values.insert(
                "user.first_name",
                name.split_whitespace().next().unwrap_or_default().to_owned(),
            );
        }
        if let Some(email) = &reader.email {
            values.insert("user.email", email.clone());
            values.insert("unsubscribe_url", newsletter::unsubscribe_url(email)?);
        }

        Ok(Self { values })
    }

    /// A value only one kind of email has, like a system email's `{{welcome.code}}`.
    pub fn with(mut self, path: &'static str, value: impl Into<String>) -> Self {
        self.values.insert(path, value.into());
        self
    }

    /// `{{path}}` or `{{path | default: "text"}}`. An unknown path resolves to its default, or
    /// to nothing; `escape` is for text going into markup.
    pub fn resolve(&self, text: &str, escape: bool) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;

        while let Some(start) = rest.find("{{") {
            let Some(length) = rest[start..].find("}}") else { break };
            out.push_str(&rest[..start]);

            let inner = &rest[start + 2..start + length];
            let (path, fallback) = match inner.split_once('|') {
                Some((path, filter)) => (path.trim(), default_of(filter)),
                None => (inner.trim(), String::new()),
            };
            let value = self
                .values
                .get(path)
                .filter(|value| !value.is_empty())
                .cloned()
                .unwrap_or(fallback);

            out.push_str(&if escape { escape_html(&value) } else { value });
            rest = &rest[start + length + 2..];
        }

        out.push_str(rest);
        out
    }

    pub fn known() -> [(&'static str, &'static str); 9] {
        [
            ("{{user.first_name | default: \"there\"}}", "First name"),
            ("{{user.name}}", "Full name"),
            ("{{user.email}}", "Email address"),
            ("{{site.name}}", "Site name"),
            ("{{site.url}}", "Site address"),
            ("{{site.email}}", "Site email"),
            ("{{site.phone}}", "Site phone"),
            ("{{site.address}}", "Site postal address"),
            ("{{unsubscribe_url}}", "Unsubscribe link"),
        ]
    }
}

fn default_of(filter: &str) -> String {
    filter
        .trim()
        .strip_prefix("default:")
        .map(|value| value.trim().trim_matches(|c| c == '"' || c == '\'').to_owned())
        .unwrap_or_default()
}

pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

struct Card {
    title: String,
    excerpt: String,
    url: String,
    image: Option<String>,
    date: String,
}

/// How a card is drawn, from the block that asked for it.
struct CardStyle<'a> {
    layout: CardLayout,
    show_image: bool,
    show_excerpt: bool,
    show_date: bool,
    button_text: &'a str,
}

/// What the blocks point at, read before rendering.
#[derive(Default)]
pub struct Resources {
    images: HashMap<u64, String>,
    sections: HashMap<u64, EmailContent>,
    cards: HashMap<PostQuery, Vec<Card>>,
    logos: HashMap<LogoVariant, String>,
    /// The site's handles, as (platform, label, url).
    socials: Vec<(crate::models::SocialPlatform, String, String)>,
    site_name: String,
}

async fn posts_for(query: PostQuery) -> laravel::Result<Vec<Post>> {
    Ok(match query {
        PostQuery::Latest(limit) => blog::published().limit(u64::from(limit)).get().await?,
        PostQuery::Specific(id) => blog::published().filter(Post::id.eq(id)).get().await?,
        PostQuery::Category(id, limit) => {
            blog::published()
                .filter(Post::categories.exists_where(Category::id.eq(id)))
                .limit(u64::from(limit))
                .get()
                .await?
        }
        PostQuery::Tag(id, limit) => {
            blog::published()
                .filter(Post::tags.exists_where(Tag::id.eq(id)))
                .limit(u64::from(limit))
                .get()
                .await?
        }
        PostQuery::Related(id, limit) => match blog::published().filter(Post::id.eq(id)).first().await? {
            Some(source) => blog::related_to(&source, u64::from(limit)).await?,
            None => Vec::new(),
        },
    })
}

async fn card(post: Post, timezone: &str) -> laravel::Result<Card> {
    let image = match post.image_id {
        Some(id) => match Image::find(id).await? {
            Some(image) => Some(image.url().await?),
            None => None,
        },
        None => None,
    };
    let date = post
        .published_at
        .and_then(|at| at.in_tz(timezone).ok())
        .map(|at| at.strftime("%-d %b %Y").to_string())
        .unwrap_or_default();

    Ok(Card {
        url: laravel::url::to(&post.path()).to_string(),
        title: post.title,
        excerpt: post.excerpt,
        image,
        date,
    })
}

impl Resources {
    pub async fn load(contents: &[&EmailContent]) -> laravel::Result<Self> {
        let mut resources = Self::default();

        let section_ids: Vec<u64> = contents
            .iter()
            .flat_map(|content| email_content::section_ids(content))
            .collect();
        if !section_ids.is_empty() {
            for section in EmailSection::query()
                .filter(EmailSection::id.is_in(section_ids))
                .get()
                .await?
            {
                resources.sections.insert(section.id, section.content.0);
            }
        }

        let all: Vec<&EmailContent> = contents.iter().copied().chain(resources.sections.values()).collect();

        let image_ids: Vec<u64> = all
            .iter()
            .flat_map(|content| email_content::image_ids(content))
            .collect();
        if !image_ids.is_empty() {
            for image in Image::query().filter(Image::id.is_in(image_ids)).get().await? {
                let url = image.url().await?;
                resources.images.insert(image.id, url);
            }
        }

        let config = SiteConfig::load().await?;
        resources.site_name = config.general.name.clone();

        let queries: std::collections::BTreeSet<PostQuery> = all
            .iter()
            .flat_map(|content| email_content::post_queries(content))
            .collect();
        for query in queries {
            let mut cards = Vec::new();
            for post in posts_for(query).await? {
                cards.push(card(post, &config.general.timezone).await?);
            }
            resources.cards.insert(query, cards);
        }

        let branding = &config.branding;
        if all.iter().any(|content| email_content::uses_branding(content)) {
            for (variant, id) in [
                (LogoVariant::Logo, branding.logo),
                (LogoVariant::LogoDark, branding.logo_dark),
                (LogoVariant::Favicon, branding.favicon),
            ] {
                if let Some(image) = match id {
                    Some(id) => Image::find(id).await?,
                    None => None,
                } {
                    resources.logos.insert(variant, image.url().await?);
                }
            }
        }
        resources.socials = branding
            .socials
            .iter()
            .map(|social| (social.platform, social.platform.label().to_owned(), social.url()))
            .collect();

        Ok(resources)
    }
}

pub struct Rendered {
    pub subject: String,
    pub html: String,
}

pub struct Email<'a> {
    pub subject: &'a str,
    pub preview_text: Option<&'a str>,
    pub content: &'a EmailContent,
    pub design: &'a EmailDesign,
    pub footer: Option<&'a EmailContent>,
}

pub fn render(email: &Email<'_>, resources: &Resources, variables: &Variables) -> Rendered {
    let painter = Painter {
        resources,
        variables,
        design: email.design,
    };

    let mut body = painter.blocks(&email.content.blocks, true);
    if let Some(footer) = email.footer {
        body.push_str(&painter.blocks(&footer.blocks, true));
    }

    let preview = email
        .preview_text
        .filter(|text| !text.trim().is_empty())
        .map(|text| {
            format!(
                r#"<div style="display:none;max-height:0;overflow:hidden;opacity:0;">{}</div>"#,
                variables.resolve(text, true)
            )
        })
        .unwrap_or_default();

    Rendered {
        subject: variables.resolve(email.subject, false),
        html: painter.document(&body, &preview),
    }
}

struct Painter<'a> {
    resources: &'a Resources,
    variables: &'a Variables,
    design: &'a EmailDesign,
}

impl Painter<'_> {
    fn blocks(&self, blocks: &[Block], sections_allowed: bool) -> String {
        blocks.iter().map(|block| self.block(block, sections_allowed)).collect()
    }

    fn text(&self, value: &str) -> String {
        self.variables.resolve(value, true)
    }

    fn markup(&self, value: &str) -> String {
        self.variables.resolve(value, true)
    }

    fn row(inner: &str, style: &str) -> String {
        format!(r#"<tr><td style="{style}">{inner}</td></tr>"#)
    }

    fn block(&self, block: &Block, sections_allowed: bool) -> String {
        let design = self.design;
        let font = design.font.stack();
        let padded = "padding:8px 32px;";

        match block {
            Block::Heading {
                text,
                level,
                align,
                color,
            } => {
                let (tag, size) = match level {
                    HeadingLevel::H1 => ("h1", 28),
                    HeadingLevel::H2 => ("h2", 22),
                    HeadingLevel::H3 => ("h3", 18),
                };
                let color = color.as_deref().unwrap_or("#0f172a");
                Self::row(
                    &format!(
                        r#"<{tag} style="margin:0;font-family:{font};font-size:{size}px;line-height:1.3;color:{color};text-align:{};">{}</{tag}>"#,
                        align.css(),
                        self.text(text)
                    ),
                    padded,
                )
            }
            Block::Paragraph { html, align, color } => Self::row(
                &format!(
                    r#"<div style="font-family:{font};font-size:15px;line-height:1.6;color:{};text-align:{};">{}</div>"#,
                    color.as_deref().unwrap_or(&design.text_color),
                    align.css(),
                    self.markup(html)
                ),
                padded,
            ),
            Block::Button {
                text,
                url,
                align,
                background,
                color,
                radius,
            } => {
                let href = self.text(url);
                let href = if href.is_empty() { "#".to_owned() } else { href };
                Self::row(
                    &format!(
                        r#"<div style="text-align:{};"><a href="{href}" style="display:inline-block;padding:12px 24px;border-radius:{radius}px;background:{};color:{};font-family:{font};font-size:15px;font-weight:bold;text-decoration:none;">{}</a></div>"#,
                        align.css(),
                        background.as_deref().unwrap_or(&design.brand),
                        color.as_deref().unwrap_or("#ffffff"),
                        self.text(if text.is_empty() { "Read more" } else { text }),
                    ),
                    "padding:12px 32px;",
                )
            }
            Block::Divider { color, thickness } => Self::row(
                &format!(
                    r#"<hr style="border:0;border-top:{thickness}px solid {};margin:0;">"#,
                    color.as_deref().unwrap_or("#e2e8f0")
                ),
                "padding:12px 32px;",
            ),
            Block::Spacer { height } => {
                format!(r#"<tr><td style="height:{height}px;line-height:{height}px;font-size:1px;">&nbsp;</td></tr>"#)
            }
            Block::Image {
                image_id,
                alt,
                link_url,
                width,
                align,
            } => {
                let Some(src) = image_id.and_then(|id| self.resources.images.get(&id)) else {
                    return String::new();
                };
                let mut image = format!(
                    r#"<img src="{}" alt="{}" style="display:inline-block;width:{width}%;max-width:100%;height:auto;border:0;border-radius:6px;">"#,
                    escape_html(src),
                    self.text(alt)
                );
                let href = self.text(link_url);
                if !href.is_empty() {
                    image = format!(r#"<a href="{href}" style="text-decoration:none;">{image}</a>"#);
                }
                Self::row(
                    &format!(r#"<div style="text-align:{};">{image}</div>"#, align.css()),
                    padded,
                )
            }
            Block::Html { html } => Self::row(
                &format!(
                    r#"<div style="font-family:{font};font-size:15px;line-height:1.6;color:{};">{}</div>"#,
                    design.text_color,
                    self.markup(html)
                ),
                padded,
            ),
            Block::Posts {
                layout,
                show_image,
                show_excerpt,
                show_date,
                button_text,
                ..
            } => {
                let style = CardStyle {
                    layout: *layout,
                    show_image: *show_image,
                    show_excerpt: *show_excerpt,
                    show_date: *show_date,
                    button_text,
                };
                let cards = self.cards_for(block, &style);
                if cards.is_empty() {
                    return String::new();
                }
                Self::row(&cards, padded)
            }
            Block::Related {
                heading,
                layout,
                show_image,
                show_excerpt,
                show_date,
                button_text,
                ..
            } => {
                let style = CardStyle {
                    layout: *layout,
                    show_image: *show_image,
                    show_excerpt: *show_excerpt,
                    show_date: *show_date,
                    button_text,
                };
                let cards = self.cards_for(block, &style);
                if cards.is_empty() {
                    return String::new();
                }
                let heading = if heading.is_empty() {
                    "You may also like"
                } else {
                    heading
                };
                Self::row(
                    &format!(
                        r#"<p style="margin:0 0 12px;font-family:{font};font-size:15px;font-weight:bold;color:#0f172a;text-align:center;">{}</p>{cards}"#,
                        escape_html(heading)
                    ),
                    padded,
                )
            }
            Block::Logo {
                variant,
                width,
                align,
                link_url,
            } => {
                let Some(src) = self.resources.logos.get(variant) else {
                    return String::new();
                };
                let mut image = format!(
                    r#"<img src="{}" alt="{}" width="{width}" style="display:inline-block;width:{width}px;max-width:100%;height:auto;border:0;">"#,
                    escape_html(src),
                    escape_html(&self.resources.site_name)
                );
                let href = self.text(link_url);
                if !href.is_empty() {
                    image = format!(r#"<a href="{href}" style="text-decoration:none;">{image}</a>"#);
                }
                Self::row(
                    &format!(r#"<div style="text-align:{};">{image}</div>"#, align.css()),
                    padded,
                )
            }
            Block::Socials {
                source,
                links,
                style,
                variant,
                size,
                align,
            } => {
                let links: Vec<(Option<crate::models::SocialPlatform>, String, String)> = match source {
                    SocialSource::Site => self
                        .resources
                        .socials
                        .iter()
                        .map(|(platform, label, url)| (Some(*platform), label.clone(), url.clone()))
                        .collect(),
                    SocialSource::Custom => links
                        .iter()
                        .map(|link| {
                            let label = match (&link.label, link.platform) {
                                (label, _) if !label.is_empty() => label.clone(),
                                (_, Some(platform)) => platform.label().to_owned(),
                                _ => "Link".to_owned(),
                            };
                            (link.platform, label, self.text(&link.url))
                        })
                        .collect(),
                };
                let items: String = links
                    .iter()
                    .filter(|(_, _, url)| !url.is_empty())
                    .map(|(platform, label, url)| {
                        let inner = match (style, platform) {
                            (SocialStyle::Icons, Some(platform)) => format!(
                                r#"<img src="{}" alt="{}" width="{size}" height="{size}" style="display:inline-block;vertical-align:middle;width:{size}px;height:{size}px;border:0;">"#,
                                escape_html(&social_icon(*platform, *variant)),
                                escape_html(label)
                            ),
                            _ => format!(
                                r#"<span style="font-family:{font};font-size:13px;font-weight:bold;color:{};">{}</span>"#,
                                design.brand,
                                escape_html(label)
                            ),
                        };
                        format!(
                            r#"<a href="{}" style="display:inline-block;margin:0 6px;text-decoration:none;">{inner}</a>"#,
                            escape_html(url)
                        )
                    })
                    .collect();
                if items.is_empty() {
                    return String::new();
                }
                Self::row(
                    &format!(r#"<div style="text-align:{};">{items}</div>"#, align.css()),
                    padded,
                )
            }
            Block::Columns { columns } => {
                if columns.is_empty() {
                    return String::new();
                }
                let width = 100 / columns.len();
                let cells: String = columns
                    .iter()
                    .map(|column| {
                        format!(
                            r#"<td valign="top" width="{width}%"><table role="presentation" width="100%" cellpadding="0" cellspacing="0">{}</table></td>"#,
                            self.blocks(&column.blocks, sections_allowed)
                        )
                    })
                    .collect();
                Self::row(
                    &format!(
                        r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr>{cells}</tr></table>"#
                    ),
                    "padding:0 16px;",
                )
            }
            // A section is never drawn inside another, so a section that names itself stops.
            Block::Section { email_section_id } if sections_allowed => email_section_id
                .and_then(|id| self.resources.sections.get(&id))
                .map(|section| self.blocks(&section.blocks, false))
                .unwrap_or_default(),
            Block::Section { .. } => String::new(),
        }
    }

    fn cards_for(&self, block: &Block, style: &CardStyle<'_>) -> String {
        let Some(cards) = PostQuery::of(block).and_then(|query| self.resources.cards.get(&query)) else {
            return String::new();
        };
        if cards.is_empty() {
            return String::new();
        }
        let table = |rows: String| {
            format!(r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0">{rows}</table>"#)
        };

        match style.layout {
            CardLayout::List => table(cards.iter().map(|card| self.list_card(card, style)).collect()),
            CardLayout::Featured => table(format!(
                r#"<tr><td style="padding:0 0 20px;">{}</td></tr>"#,
                self.stacked_card(&cards[0], style)
            )),
            CardLayout::Grid2 | CardLayout::Grid3 => {
                let per_row = if style.layout == CardLayout::Grid2 { 2 } else { 3 };
                let width = 100 / per_row;
                table(
                    cards
                        .chunks(per_row)
                        .map(|row| {
                            let cells: String = row
                                .iter()
                                .map(|card| {
                                    format!(
                                        r#"<td valign="top" width="{width}%" style="padding:0 8px 20px;">{}</td>"#,
                                        self.stacked_card(card, style)
                                    )
                                })
                                .collect();
                            format!("<tr>{cells}</tr>")
                        })
                        .collect(),
                )
            }
        }
    }

    /// The picture beside the text.
    fn list_card(&self, card: &Card, style: &CardStyle<'_>) -> String {
        let image = match (&card.image, style.show_image) {
            (Some(src), true) => format!(
                r#"<td valign="top" width="120" style="padding:0 16px 20px 0;"><a href="{}"><img src="{}" alt="" style="display:block;width:120px;border-radius:6px;border:0;"></a></td>"#,
                escape_html(&card.url),
                escape_html(src)
            ),
            _ => String::new(),
        };

        format!(
            r#"<tr>{image}<td valign="top" style="padding:0 0 20px;">{}</td></tr>"#,
            self.card_text(card, style)
        )
    }

    /// The picture above the text.
    fn stacked_card(&self, card: &Card, style: &CardStyle<'_>) -> String {
        let image = match (&card.image, style.show_image) {
            (Some(src), true) => format!(
                r#"<a href="{}"><img src="{}" alt="" style="display:block;width:100%;height:auto;border-radius:6px;border:0;margin-bottom:10px;"></a>"#,
                escape_html(&card.url),
                escape_html(src)
            ),
            _ => String::new(),
        };

        format!("{image}{}", self.card_text(card, style))
    }

    fn card_text(&self, card: &Card, style: &CardStyle<'_>) -> String {
        let font = self.design.font.stack();
        let url = escape_html(&card.url);
        let excerpt = match style.show_excerpt && !card.excerpt.is_empty() {
            true => format!(
                r#"<p style="margin:6px 0 0;font-family:{font};font-size:13px;line-height:1.5;color:#64748b;">{}</p>"#,
                escape_html(&card.excerpt)
            ),
            false => String::new(),
        };
        let date = match style.show_date && !card.date.is_empty() {
            true => format!(
                r#"<p style="margin:6px 0 0;font-family:{font};font-size:11px;color:#94a3b8;">{}</p>"#,
                escape_html(&card.date)
            ),
            false => String::new(),
        };
        let button = if style.button_text.is_empty() {
            "Read more"
        } else {
            style.button_text
        };

        format!(
            r#"<a href="{url}" style="font-family:{font};font-size:15px;font-weight:bold;color:#0f172a;text-decoration:none;">{}</a>{excerpt}{date}<p style="margin:8px 0 0;"><a href="{url}" style="font-family:{font};font-size:13px;font-weight:bold;color:{};text-decoration:none;">{} &rarr;</a></p>"#,
            escape_html(&card.title),
            self.design.brand,
            escape_html(button),
        )
    }

    fn document(&self, body: &str, preview: &str) -> String {
        let design = self.design;
        let accent = match design.accent_bar {
            true => format!(
                r#"<tr><td style="height:6px;line-height:6px;font-size:1px;background:{};">&nbsp;</td></tr>"#,
                design.brand
            ),
            false => String::new(),
        };

        format!(
            r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<style>a{{color:{brand};}} img{{max-width:100%;}} p{{margin:0 0 12px;}}</style>
</head>
<body style="margin:0;padding:0;background:{background};">
{preview}
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:{background};">
<tr><td align="center" style="padding:24px 12px;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:{width}px;background:{card};border-radius:8px;overflow:hidden;">
{accent}
<tr><td style="height:16px;line-height:16px;font-size:1px;">&nbsp;</td></tr>
{body}
<tr><td style="height:16px;line-height:16px;font-size:1px;">&nbsp;</td></tr>
</table>
</td></tr>
</table>
</body>
</html>"#,
            brand = design.brand,
            background = design.background,
            width = design.width,
            card = design.content_background,
        )
    }
}

/// One of the icon files under `public/images/socials`.
pub fn social_icon(platform: crate::models::SocialPlatform, variant: IconVariant) -> String {
    let suffix = match variant {
        IconVariant::Colour => "",
        IconVariant::White => "-white",
        IconVariant::Black => "-black",
    };

    laravel::url::to(&format!("/images/socials/{}{suffix}.png", platform.icon())).to_string()
}

/// A rough plain-text copy for clients that won't show HTML.
pub fn plain_text(html: &str) -> String {
    let mut text = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    let body = html
        .split_once("<body")
        .and_then(|(_, rest)| rest.split_once('>'))
        .map_or(html, |(_, rest)| rest);

    for c in body.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let name = tag
                    .trim_start_matches('/')
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if matches!(name.as_str(), "p" | "br" | "tr" | "h1" | "h2" | "h3" | "div" | "li") {
                    text.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ => text.push(c),
        }
    }

    let text = text
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&rarr;", "->");

    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variables() -> Variables {
        let mut values = HashMap::new();
        values.insert("user.first_name", "Ada".to_owned());
        values.insert("user.name", "<Ada>".to_owned());
        Variables { values }
    }

    #[test]
    fn tokens_resolve_with_defaults_and_escaping() {
        let variables = variables();

        assert_eq!(variables.resolve("Hi {{ user.first_name }}!", false), "Hi Ada!");
        assert_eq!(
            variables.resolve("Hi {{user.email | default: \"there\"}}", false),
            "Hi there"
        );
        assert_eq!(variables.resolve("{{user.name}}", true), "&lt;Ada&gt;");
        assert_eq!(variables.resolve("{{nope}} and {{", false), " and {{");
    }

    #[test]
    fn plain_text_keeps_the_words() {
        assert_eq!(
            plain_text("<body><p>Hello &amp; welcome</p><p>Bye</p></body>"),
            "Hello & welcome\nBye"
        );
    }
}
