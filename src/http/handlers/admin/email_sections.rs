use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::email_content;
use crate::actions::email_templates::{self, SectionDraft};
use crate::http::handlers::admin::email_editor;
use crate::models::{EmailContent, EmailDesign, EmailSection, EmailSectionType, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SectionForm {
    #[validate(required, max_length(255))]
    name: String,
    #[serde(default)]
    section_type: EmailSectionType,
    #[validate(required, max_length(500000))]
    content: String,
    #[serde(default)]
    is_default: bool,
}

impl SectionForm {
    fn draft(self) -> laravel::Result<SectionDraft> {
        let content = match email_content::parse_content(&self.content) {
            Ok(content) => content,
            Err(message) => invalid!(content => message),
        };

        Ok(SectionDraft {
            name: self.name,
            section_type: self.section_type,
            content,
            is_default: self.is_default,
        })
    }
}

pub async fn index() -> laravel::Result<Page> {
    let mut sections = Vec::new();
    for section in EmailSection::query()
        .order_by(EmailSection::section_type)
        .order_by(EmailSection::name)
        .get()
        .await?
    {
        sections.push(json!({
            "id": section.id,
            "name": section.name,
            "section_type": section.section_type,
            "type_label": section.section_type.label(),
            "is_default": section.is_default,
            "blocks": section.content.0.blocks.len(),
            "uses": email_templates::section_uses(&section).await?,
        }));
    }

    Ok(inertia::render("admin/campaigns/Sections", props! { sections }))
}

pub async fn create() -> laravel::Result<Page> {
    let content = EmailContent::default();
    let section = json!({
        "id": null,
        "name": "",
        "section_type": EmailSectionType::Custom,
        "content": content,
        "is_default": false,
    });

    editor(section, &content).await
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SectionForm>().await?;

    email_templates::save_section(&admin, None, form.draft()?, &request).await?;

    Ok(Redirect::to("/app-splash/email-sections").with("status", "The section has been saved."))
}

pub async fn edit(section: EmailSection) -> laravel::Result<Page> {
    let content = section.content.0.clone();
    let props = json!({
        "id": section.id,
        "name": section.name,
        "section_type": section.section_type,
        "content": content,
        "is_default": section.is_default,
    });

    editor(props, &content).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    section: EmailSection,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<SectionForm>().await?;

    email_templates::save_section(&admin, Some(section), form.draft()?, &request).await?;

    Ok(Redirect::back().with("status", "The section has been saved."))
}

/// Emails that used it simply lose it: a section is read at render time, so a deleted one
/// renders as nothing rather than breaking the email.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    section: EmailSection,
    request: Request,
) -> laravel::Result<Redirect> {
    email_templates::delete_section(&admin, section, &request).await?;

    Ok(Redirect::to("/app-splash/email-sections").with("status", "The section has been deleted."))
}

async fn editor(section: Value, content: &EmailContent) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/campaigns/SectionEdit",
        props! {
            section,
            design => EmailDesign::on_brand(SiteConfig::load().await?.brand.primary()),
            editor => email_editor::props(&[content]).await?,
        },
    ))
}
