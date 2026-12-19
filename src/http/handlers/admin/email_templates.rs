use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::email_templates::{self, TemplateDraft};
use crate::actions::email_content;
use crate::http::handlers::admin::email_editor;
use crate::models::{EmailContent, EmailDesign, EmailSection, EmailTemplate, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
    #[validate(required, max_length(2000000))]
    content: String,
    #[validate(required, max_length(5000))]
    design: String,
    #[validate(exists(EmailSection::id))]
    footer_section_id: Option<u64>,
}

impl TemplateForm {
    fn draft(self) -> laravel::Result<TemplateDraft> {
        let content = match email_content::parse_content(&self.content) {
            Ok(content) => content,
            Err(message) => invalid!(content => message),
        };
        let design = match email_content::parse_design(&self.design) {
            Ok(design) => design,
            Err(message) => invalid!(design => message),
        };

        Ok(TemplateDraft {
            name: self.name,
            description: self.description,
            content,
            design,
            footer_section_id: self.footer_section_id,
        })
    }
}

pub async fn index() -> laravel::Result<Page> {
    let templates: Vec<Value> = EmailTemplate::query()
        .order_by(EmailTemplate::name)
        .get()
        .await?
        .iter()
        .map(|template| {
            json!({
                "id": template.id,
                "name": template.name,
                "description": template.description,
                "blocks": template.content.0.blocks.len(),
                "used_count": template.used_count,
                "updated_at": template.updated_at,
            })
        })
        .collect();

    Ok(inertia::render("admin/campaigns/Templates", props! { templates }))
}

pub async fn create() -> laravel::Result<Page> {
    let content = EmailContent::default();
    let template = json!({
        "id": null,
        "name": "",
        "description": "",
        "content": content,
        "design": EmailDesign::default(),
        "footer_section_id": email_templates::default_footer().await?.map(|section| section.id),
    });

    editor(template, &content).await
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<TemplateForm>().await?;

    email_templates::save_template(&admin, None, form.draft()?, &request).await?;

    Ok(Redirect::to("/app-splash/email-templates").with("status", "The template has been saved."))
}

pub async fn edit(template: EmailTemplate) -> laravel::Result<Page> {
    let content = template.content.0.clone();
    let props = json!({
        "id": template.id,
        "name": template.name,
        "description": template.description.clone().unwrap_or_default(),
        "content": content,
        "design": template.design.0,
        "footer_section_id": template.footer_section_id,
    });

    editor(props, &content).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    template: EmailTemplate,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<TemplateForm>().await?;

    email_templates::save_template(&admin, Some(template), form.draft()?, &request).await?;

    Ok(Redirect::back().with("status", "The template has been saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    template: EmailTemplate,
    request: Request,
) -> laravel::Result<Redirect> {
    email_templates::delete_template(&admin, template, &request).await?;

    Ok(Redirect::to("/app-splash/email-templates").with("status", "The template has been deleted."))
}

async fn editor(template: Value, content: &EmailContent) -> laravel::Result<Page> {
    Ok(inertia::render(
        "admin/campaigns/TemplateEdit",
        props! { template, editor => email_editor::props(&[content]).await? },
    ))
}
