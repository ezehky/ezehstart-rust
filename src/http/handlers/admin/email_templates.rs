use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::email_content;
use crate::actions::email_templates::{self, TemplateDraft};
use crate::http::handlers::admin::email_editor;
use crate::models::{EmailContent, EmailDesign, EmailSection, EmailTemplate, SiteConfig, SystemEmail, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TemplateForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(500))]
    description: Option<String>,
    #[validate(max_length(255))]
    subject: Option<String>,
    system_email: Option<SystemEmail>,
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
            subject: self.subject,
            system_email: self.system_email,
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
                "system_email": template.system_email.map(SystemEmail::label),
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
        "subject": "",
        "system_email": null,
        "content": content,
        "design": EmailDesign::on_brand(SiteConfig::load().await?.brand.primary()),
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
        "subject": template.subject.clone().unwrap_or_default(),
        "system_email": template.system_email,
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
    let taken: Vec<(SystemEmail, String, u64)> = EmailTemplate::query()
        .filter(EmailTemplate::system_email.is_not_null())
        .get()
        .await?
        .into_iter()
        .filter_map(|holder| holder.system_email.map(|slot| (slot, holder.name, holder.id)))
        .collect();
    let slots: Vec<Value> = SystemEmail::ALL
        .iter()
        .map(|slot| {
            let holder = taken.iter().find(|(held, _, _)| held == slot);
            json!({
                "value": slot,
                "label": slot.label(),
                "description": slot.description(),
                "default_subject": slot.default_subject(),
                "tokens": slot.tokens().iter().map(|(token, label)| json!({ "token": token, "label": label })).collect::<Vec<_>>(),
                "held_by": holder.map(|(_, name, id)| json!({ "id": id, "name": name })),
            })
        })
        .collect();

    Ok(inertia::render(
        "admin/campaigns/TemplateEdit",
        props! { template, slots, editor => email_editor::props(&[content]).await? },
    ))
}
