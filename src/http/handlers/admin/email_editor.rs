//! What every screen with the email builder hands it: the saved sections to drop in, the
//! pictures already in the content, and the merge tags it can offer.

use serde_json::{Value, json};

use crate::actions::{email_content, email_render};
use crate::models::{EmailContent, EmailDesign, EmailSection, EmailSectionType, Image};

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
            images.insert(image.id.to_string(), json!({ "title": image.title, "url": image.url().await? }));
        }
    }

    Ok(json!({
        "sections": sections,
        "sectionTypes": EmailSectionType::ALL.map(|kind| json!({ "value": kind, "label": kind.label() })),
        "images": images,
        "variables": email_render::Variables::known()
            .map(|(token, label)| json!({ "token": token, "label": label })),
        "defaultDesign": EmailDesign::default(),
    }))
}
