//! What every screen with the email builder hands it: the saved sections to drop in, the
//! pictures already in the content, and the merge tags it can offer.

use serde_json::{Value, json};

use crate::actions::{blog, email_content, email_render};
use crate::models::{
    Category, CategoryGroup, EmailContent, EmailDesign, EmailSection, EmailSectionType, Image, SiteConfig,
    SocialPlatform, Tag,
};

pub async fn props(contents: &[&EmailContent]) -> laravel::Result<Value> {
    let sections: Vec<Value> = EmailSection::query()
        .order_by(EmailSection::section_type)
        .order_by(EmailSection::name)
        .get()
        .await?
        .iter()
        .map(|section| {
            json!({
                "id": section.id,
                "name": section.name,
                "section_type": section.section_type,
                "type_label": section.section_type.label(),
                "is_default": section.is_default,
            })
        })
        .collect();

    let ids: Vec<u64> = contents
        .iter()
        .flat_map(|content| email_content::image_ids(content))
        .collect();
    let mut images = serde_json::Map::new();
    if !ids.is_empty() {
        for image in Image::query().filter(Image::id.is_in(ids)).get().await? {
            images.insert(
                image.id.to_string(),
                json!({ "title": image.title, "url": image.url().await? }),
            );
        }
    }

    let posts: Vec<Value> = blog::published()
        .limit(200)
        .get()
        .await?
        .iter()
        .map(|post| json!({ "id": post.id, "title": post.title }))
        .collect();
    let categories: Vec<Value> = Category::query()
        .filter(Category::category_group.eq(CategoryGroup::Blog) & Category::is_active.eq(true))
        .order_by(Category::name)
        .get()
        .await?
        .iter()
        .map(|category| json!({ "id": category.id, "name": category.name }))
        .collect();
    let tags: Vec<Value> = Tag::query()
        .filter(Tag::is_active.eq(true))
        .order_by(Tag::name)
        .get()
        .await?
        .iter()
        .map(|tag| json!({ "id": tag.id, "name": tag.name }))
        .collect();
    let config = SiteConfig::load().await?;
    let branding = config.branding;

    Ok(json!({
        "posts": posts,
        "categories": categories,
        "tags": tags,
        "platforms": SocialPlatform::ALL.map(|platform| json!({ "value": platform, "label": platform.label() })),
        "branding": {
            "logo": branding.logo.is_some(),
            "logo_dark": branding.logo_dark.is_some(),
            "favicon": branding.favicon.is_some(),
            "socials": branding.socials.len(),
        },
        "sections": sections,
        "sectionTypes": EmailSectionType::ALL.map(|kind| json!({ "value": kind, "label": kind.label() })),
        "images": images,
        "variables": email_render::Variables::known()
            .map(|(token, label)| json!({ "token": token, "label": label })),
        "defaultDesign": EmailDesign::on_brand(config.brand.primary()),
    }))
}
