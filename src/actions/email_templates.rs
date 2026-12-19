//! Saved sections and templates for campaigns.
//!
//! A section is a run of blocks kept once and read at render time, so editing a footer reaches
//! every email that uses it; each type has at most one default, which a new campaign starts
//! with. A template is a starting point: a campaign made from one copies its content and design,
//! so a later edit to the template never changes a campaign that already exists.

use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::actions::email_render::{self, Email, Reader, Resources, Variables};
use crate::actions::{email_content, image_library};
use crate::mail::SystemMail;
use crate::models::{
    ActivityAction, ActivityLog, Block, EmailCampaign, EmailContent, EmailDesign, EmailSection, EmailSectionType,
    EmailTemplate, SiteConfig, SystemEmail, User,
};

pub struct SectionDraft {
    pub name: String,
    pub section_type: EmailSectionType,
    pub content: EmailContent,
    pub is_default: bool,
}

/// Sections hold no columns of sections, and never another section: a section is rendered
/// in place, once.
fn flatten(content: EmailContent) -> EmailContent {
    EmailContent {
        blocks: content
            .blocks
            .into_iter()
            .filter(|block| !matches!(block, Block::Section { .. }))
            .collect(),
    }
}

pub async fn save_section(
    admin: &User,
    existing: Option<EmailSection>,
    draft: SectionDraft,
    request: &Request,
) -> laravel::Result<EmailSection> {
    let content = flatten(draft.content);
    let created = existing.is_none();

    let section = db::transaction(async |_| {
        if draft.is_default {
            let mut others = EmailSection::query()
                .filter(EmailSection::section_type.eq(draft.section_type) & EmailSection::is_default.eq(true));
            if let Some(existing) = &existing {
                others = others.filter(EmailSection::id.ne(existing.id));
            }
            update!(others { is_default: false }).await?;
        }

        match existing {
            None => Ok(create!(EmailSection {
                name: &draft.name,
                section_type: draft.section_type,
                content: Json(content.clone()),
                is_default: draft.is_default,
            })
            .await?),
            Some(mut section) => {
                update!(section {
                    name: &draft.name,
                    section_type: draft.section_type,
                    content: Json(content.clone()),
                    is_default: draft.is_default,
                })
                .await?;
                Ok(section)
            }
        }
    })
    .await?;

    let ids: Vec<u64> = email_content::image_ids(&section.content.0).into_iter().collect();
    image_library::sync_usages(EmailSection::USAGE_TYPE, section.id, "content", &ids).await?;

    ActivityLog::entry(
        if created {
            ActivityAction::EmailSectionCreate
        } else {
            ActivityAction::EmailSectionUpdate
        },
        format!(
            "{} the email section {}.",
            if created { "Created" } else { "Updated" },
            section.name
        ),
    )
    .by(admin)
    .on("email_section", section.id)
    .from(request)
    .save()
    .await?;

    Ok(section)
}

/// Templates and campaigns that point at the section, as a footer or as a block.
pub async fn section_uses(section: &EmailSection) -> laravel::Result<usize> {
    let referenced = |content: &EmailContent| email_content::section_ids(content).contains(&section.id);

    let templates = EmailTemplate::query()
        .get()
        .await?
        .into_iter()
        .filter(|template| template.footer_section_id == Some(section.id) || referenced(&template.content.0))
        .count();
    let campaigns = EmailCampaign::query()
        .filter(EmailCampaign::status.is_in([
            crate::models::CampaignStatus::Draft,
            crate::models::CampaignStatus::Scheduled,
        ]))
        .get()
        .await?
        .into_iter()
        .filter(|campaign| campaign.footer_section_id == Some(section.id) || referenced(&campaign.content.0))
        .count();

    Ok(templates + campaigns)
}

pub async fn delete_section(admin: &User, section: EmailSection, request: &Request) -> laravel::Result<()> {
    let (name, id) = (section.name.clone(), section.id);

    image_library::sync_usages(EmailSection::USAGE_TYPE, id, "content", &[]).await?;
    section.delete().await?;

    ActivityLog::entry(
        ActivityAction::EmailSectionDelete,
        format!("Deleted the email section {name}."),
    )
    .by(admin)
    .on("email_section", id)
    .from(request)
    .save()
    .await?;

    Ok(())
}

/// The default footer a new campaign or template starts with.
pub async fn default_footer() -> laravel::Result<Option<EmailSection>> {
    EmailSection::query()
        .filter(EmailSection::section_type.eq(EmailSectionType::Footer) & EmailSection::is_default.eq(true))
        .first()
        .await
}

pub struct TemplateDraft {
    pub name: String,
    pub description: Option<String>,
    pub subject: Option<String>,
    pub system_email: Option<SystemEmail>,
    pub content: EmailContent,
    pub design: EmailDesign,
    pub footer_section_id: Option<u64>,
}

pub async fn save_template(
    admin: &User,
    existing: Option<EmailTemplate>,
    draft: TemplateDraft,
    request: &Request,
) -> laravel::Result<EmailTemplate> {
    if let Some(slot) = draft.system_email {
        let mut holder = EmailTemplate::query().filter(EmailTemplate::system_email.eq(slot));
        if let Some(existing) = &existing {
            holder = holder.filter(EmailTemplate::id.ne(existing.id));
        }
        if let Some(holder) = holder.first().await? {
            laravel::validation::invalid!(system_email => format!(
                "{} already stands in for this email. Take it off that one first.",
                holder.name
            ));
        }
    }
    let subject = draft.system_email.and(draft.subject);

    let template = match existing {
        None => {
            let template = create!(EmailTemplate {
                footer_section_id: draft.footer_section_id,
                name: &draft.name,
                description: draft.description,
                subject: subject,
                system_email: draft.system_email,
                content: Json(draft.content),
                design: Json(draft.design),
            })
            .await?;

            ActivityLog::entry(
                ActivityAction::EmailTemplateCreate,
                format!("Created the email template {}.", template.name),
            )
            .by(admin)
            .on("email_template", template.id)
            .from(request)
            .save()
            .await?;

            template
        }
        Some(mut template) => {
            let original = serde_json::json!({ "system_email": template.system_email, "subject": template.subject });
            update!(template {
                footer_section_id: draft.footer_section_id,
                name: &draft.name,
                description: draft.description,
                subject: subject,
                system_email: draft.system_email,
                content: Json(draft.content),
                design: Json(draft.design),
            })
            .await?;

            ActivityLog::entry(
                ActivityAction::EmailTemplateUpdate,
                format!("Updated the email template {}.", template.name),
            )
            .by(admin)
            .on("email_template", template.id)
            .changes(
                original,
                serde_json::json!({ "system_email": template.system_email, "subject": template.subject }),
            )
            .from(request)
            .save()
            .await?;

            template
        }
    };

    let ids: Vec<u64> = email_content::image_ids(&template.content.0).into_iter().collect();
    image_library::sync_usages(EmailTemplate::USAGE_TYPE, template.id, "content", &ids).await?;

    Ok(template)
}

pub async fn delete_template(admin: &User, template: EmailTemplate, request: &Request) -> laravel::Result<()> {
    let (name, id) = (template.name.clone(), template.id);

    image_library::sync_usages(EmailTemplate::USAGE_TYPE, id, "content", &[]).await?;
    template.delete().await?;

    ActivityLog::entry(
        ActivityAction::EmailTemplateDelete,
        format!("Deleted the email template {name}."),
    )
    .by(admin)
    .on("email_template", id)
    .from(request)
    .save()
    .await?;

    Ok(())
}

/// Counted once a campaign is actually made from it.
pub async fn record_use(template_id: u64) -> laravel::Result<()> {
    if let Some(mut template) = EmailTemplate::find(template_id).await? {
        let used_count = template.used_count + 1;
        update!(template { used_count: used_count }).await?;
    }

    Ok(())
}

/// The template assigned to `slot`, rendered for `user` with the email's own values, or None
/// when the built-in email should go out: nothing assigned, or a design with no blocks yet.
pub async fn system_mail(
    slot: SystemEmail,
    user: &User,
    context: &[(&'static str, String)],
) -> laravel::Result<Option<SystemMail>> {
    let Some(template) = EmailTemplate::first_where(EmailTemplate::system_email.eq(slot)).await? else {
        return Ok(None);
    };
    if template.content.0.blocks.is_empty() {
        return Ok(None);
    }

    let footer = match template.footer_section_id {
        Some(id) => EmailSection::find(id).await?.map(|section| section.content.0),
        None => None,
    };
    let mut contents = vec![&template.content.0];
    if let Some(footer) = &footer {
        contents.push(footer);
    }
    let resources = Resources::load(&contents).await?;
    let variables = context.iter().fold(
        Variables::new(&SiteConfig::load().await?, &Reader::of(user))?,
        |variables, (path, value)| variables.with(path, value.clone()),
    );
    let subject = template
        .subject
        .as_deref()
        .map(str::trim)
        .filter(|subject| !subject.is_empty())
        .unwrap_or(slot.default_subject());

    let rendered = email_render::render(
        &Email {
            subject,
            preview_text: None,
            content: &template.content.0,
            design: &template.design.0,
            footer: footer.as_ref(),
        },
        &resources,
        &variables,
    );

    Ok(Some(SystemMail {
        slot,
        subject: rendered.subject,
        text: email_render::plain_text(&rendered.html),
        html: rendered.html,
    }))
}
