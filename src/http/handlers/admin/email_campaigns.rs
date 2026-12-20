use laravel::db::Builder;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::email_campaigns::{self, Draft};
use crate::actions::{email_content, email_templates};
use crate::http::handlers::admin::email_editor;
use crate::models::{
    CampaignAudience, CampaignStatus, EmailCampaign, EmailCampaignRecipient, EmailContent, EmailDesign, EmailSection,
    EmailTemplate, NotificationType, RecipientStatus, Recurrence, SiteConfig, User,
};
use crate::tables::{Column, Table, TableState};

pub(crate) const COLUMNS: &[Column] = &[
    Column::new("name", "Campaign").locked().sortable(),
    Column::new("audience", "Audience"),
    Column::new("status", "Status").sortable(),
    Column::new("scheduled_at", "Goes out").sortable(),
    Column::new("sent_at", "Sent").sortable(),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// Drafts and anything waiting to go or going.
    #[default]
    Outbox,
    Sent,
}

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    view: Option<View>,
}

#[laravel::query]
pub struct Start {
    template: Option<u64>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct CampaignForm {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, max_length(255))]
    subject: String,
    #[validate(max_length(500))]
    preview_text: Option<String>,
    #[validate(required, max_length(100))]
    from_name: String,
    #[validate(required, email, max_length(255))]
    #[transform(lowercase)]
    from_email: String,
    #[validate(email, max_length(255))]
    #[transform(lowercase)]
    reply_to: Option<String>,
    #[validate(required, max_length(2000000))]
    content: String,
    #[validate(required, max_length(5000))]
    design: String,
    #[validate(exists(EmailSection::id))]
    footer_section_id: Option<u64>,
    #[validate(exists(EmailTemplate::id))]
    email_template_id: Option<u64>,
    #[serde(default)]
    audience: CampaignAudience,
    #[validate(max_length(50000))]
    recipient_emails: Option<String>,
    #[validate(exists(NotificationType::id))]
    notification_type_id: Option<u64>,
    #[serde(default)]
    recurrence: Recurrence,
    recurrence_ends_at: Option<Timestamp>,
}

impl CampaignForm {
    fn draft(self) -> laravel::Result<(Draft, Option<u64>)> {
        let content = match email_content::parse_content(&self.content) {
            Ok(content) => content,
            Err(message) => invalid!(content => message),
        };
        let design = match email_content::parse_design(&self.design) {
            Ok(design) => design,
            Err(message) => invalid!(design => message),
        };
        let recipient_emails = self
            .recipient_emails
            .unwrap_or_default()
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|email| !email.is_empty())
            .map(str::to_owned)
            .collect();

        Ok((
            Draft {
                name: self.name,
                subject: self.subject,
                preview_text: self.preview_text,
                from_name: self.from_name,
                from_email: self.from_email,
                reply_to: self.reply_to,
                content,
                design,
                footer_section_id: self.footer_section_id,
                audience: self.audience,
                recipient_emails,
                notification_type_id: self.notification_type_id,
                recurrence: self.recurrence,
                recurrence_ends_at: self.recurrence_ends_at,
            },
            self.email_template_id,
        ))
    }
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("email_campaigns", COLUMNS, state, &admin);
    let campaigns = table
        .apply(listing(&filters), "created_at")
        .paginate(20)
        .await?
        .with_query_string()
        .map(|campaign| row(&campaign));

    let count = |status: CampaignStatus| EmailCampaign::query().filter(EmailCampaign::status.eq(status)).count();
    let metrics = json!({
        "drafts": count(CampaignStatus::Draft).await?,
        "scheduled": count(CampaignStatus::Scheduled).await?,
        "sent": count(CampaignStatus::Sent).await?,
        "delivered": EmailCampaignRecipient::query()
            .filter(EmailCampaignRecipient::status.eq(RecipientStatus::Queued))
            .count()
            .await?,
    });
    let templates: Vec<Value> = EmailTemplate::query()
        .order_by(EmailTemplate::name)
        .get()
        .await?
        .iter()
        .map(|template| json!({ "id": template.id, "name": template.name, "description": template.description }))
        .collect();

    Ok(inertia::render(
        "admin/campaigns/Index",
        props! { campaigns, filters, metrics, templates, table => table.props() },
    ))
}

pub async fn create(Query(start): Query<Start>) -> laravel::Result<Page> {
    let template = match start.template {
        Some(id) => EmailTemplate::find(id).await?,
        None => None,
    };
    let config = SiteConfig::load().await?;
    let (from_email, from_name) = email_campaigns::sender_options(&config)
        .into_iter()
        .next()
        .unwrap_or_default();
    let footer_section_id = match &template {
        Some(template) => template.footer_section_id,
        None => email_templates::default_footer().await?.map(|section| section.id),
    };
    let (content, design) = match &template {
        Some(template) => (template.content.0.clone(), template.design.0.clone()),
        None => (EmailContent::default(), EmailDesign::on_brand(config.brand.primary())),
    };

    let campaign = json!({
        "id": null,
        "name": template.as_ref().map(|template| template.name.clone()).unwrap_or_default(),
        "subject": "",
        "preview_text": "",
        "from_name": from_name,
        "from_email": from_email,
        "reply_to": config.mail.sender.reply_to,
        "content": content,
        "design": design,
        "footer_section_id": footer_section_id,
        "email_template_id": template.as_ref().map(|template| template.id),
        "audience": CampaignAudience::Newsletter,
        "recipient_emails": "",
        "notification_type_id": null,
        "recurrence": Recurrence::None,
        "recurrence_ends_at": null,
        "status": CampaignStatus::Draft,
        "scheduled_at": null,
    });

    editor(campaign, &content, &config).await
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CampaignForm>().await?;
    let (draft, template_id) = form.draft()?;

    let campaign = email_campaigns::save(&admin, None, template_id, draft, &request).await?;

    Ok(Redirect::to(format!("/app-splash/campaigns/{}/edit", campaign.id))
        .with("status", "The campaign has been saved."))
}

/// A sent campaign is a record: it opens as its results, never as the editor.
pub async fn show(campaign: EmailCampaign) -> laravel::Result<Page> {
    let recipients =
        || EmailCampaignRecipient::query().filter(EmailCampaignRecipient::email_campaign_id.eq(campaign.id));
    let stats = json!({
        "total": recipients().count().await?,
        "pending": recipients().filter(EmailCampaignRecipient::status.eq(RecipientStatus::Pending)).count().await?,
        "queued": recipients().filter(EmailCampaignRecipient::status.eq(RecipientStatus::Queued)).count().await?,
        "failed": recipients().filter(EmailCampaignRecipient::status.eq(RecipientStatus::Failed)).count().await?,
    });
    let failures: Vec<Value> = recipients()
        .filter(EmailCampaignRecipient::status.eq(RecipientStatus::Failed))
        .order_by(EmailCampaignRecipient::id)
        .limit(50)
        .get()
        .await?
        .iter()
        .map(|recipient| json!({ "email": recipient.email, "error": recipient.error }))
        .collect();
    let next = EmailCampaign::query()
        .filter(
            EmailCampaign::recurs_from_id.eq(campaign.recurs_from_id.unwrap_or(campaign.id))
                & EmailCampaign::status.eq(CampaignStatus::Scheduled),
        )
        .first()
        .await?
        .map(|next| json!({ "id": next.id, "scheduled_at": next.scheduled_at }));

    let admin = campaign.user().first().await?;
    let html = match &admin {
        Some(admin) => {
            email_campaigns::preview(
                admin,
                &campaign.subject,
                campaign.preview_text.as_deref(),
                &campaign.content.0,
                &campaign.design.0,
                campaign.footer_section_id,
            )
            .await?
        }
        None => String::new(),
    };

    Ok(inertia::render(
        "admin/campaigns/Show",
        props! {
            campaign => json!({
                "id": campaign.id,
                "name": campaign.name,
                "subject": campaign.subject,
                "from": format!("{} <{}>", campaign.from_name, campaign.from_email),
                "audience": campaign.audience.label(),
                "status": campaign.status,
                "status_label": campaign.status.label(),
                "recurrence": campaign.recurrence.label(),
                "scheduled_at": campaign.scheduled_at,
                "sent_at": campaign.sent_at,
                "is_editable": campaign.status.is_editable(),
            }),
            stats,
            failures,
            next,
            html,
        },
    ))
}

pub async fn edit(campaign: EmailCampaign) -> laravel::Result<Response> {
    if !campaign.status.is_editable() {
        return Ok(Redirect::to(format!("/app-splash/campaigns/{}", campaign.id)).into_response());
    }

    let config = SiteConfig::load().await?;
    let content = campaign.content.0.clone();
    let props = json!({
        "id": campaign.id,
        "name": campaign.name,
        "subject": campaign.subject,
        "preview_text": campaign.preview_text.clone().unwrap_or_default(),
        "from_name": campaign.from_name,
        "from_email": campaign.from_email,
        "reply_to": campaign.reply_to.clone().unwrap_or_default(),
        "content": content,
        "design": campaign.design.0,
        "footer_section_id": campaign.footer_section_id,
        "email_template_id": campaign.email_template_id,
        "audience": campaign.audience,
        "recipient_emails": campaign.emails().join("\n"),
        "notification_type_id": campaign.notification_type_id,
        "recurrence": campaign.recurrence,
        "recurrence_ends_at": campaign.recurrence_ends_at,
        "status": campaign.status,
        "scheduled_at": campaign.scheduled_at,
        "estimated": email_campaigns::audience(&campaign).await?.len(),
    });

    Ok(editor(props, &content, &config).await?.into_response())
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<CampaignForm>().await?;
    let (draft, _) = form.draft()?;

    email_campaigns::save(&admin, Some(campaign), None, draft, &request).await?;

    Ok(Redirect::back().with("status", "The campaign has been saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    email_campaigns::delete(&admin, campaign, &request).await?;

    Ok(Redirect::to("/app-splash/campaigns").with("status", "The campaign has been deleted."))
}

async fn editor(campaign: Value, content: &EmailContent, config: &SiteConfig) -> laravel::Result<Page> {
    let senders: Vec<Value> = email_campaigns::sender_options(config)
        .into_iter()
        .map(|(email, name)| json!({ "email": email, "name": name }))
        .collect();

    Ok(inertia::render(
        "admin/campaigns/Edit",
        props! {
            campaign,
            senders,
            customDomain => crate::actions::mail_delivery::custom_domain(&config.mail.custom.from),
            audiences => CampaignAudience::ALL.map(|audience| json!({ "value": audience, "label": audience.label() })),
            notificationTypes => NotificationType::offered()
                .await?
                .into_iter()
                .map(|notification_type| json!({ "id": notification_type.id, "title": notification_type.title }))
                .collect::<Vec<_>>(),
            recurrences => Recurrence::ALL.map(|recurrence| json!({ "value": recurrence, "label": recurrence.label() })),
            editor => email_editor::props(&[content]).await?,
        },
    ))
}

pub(crate) fn listing(filters: &Filters) -> Builder<EmailCampaign> {
    let mut query = EmailCampaign::query();

    query = match filters.view.unwrap_or_default() {
        View::Outbox => query.filter(EmailCampaign::status.is_in([
            CampaignStatus::Draft,
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
        ])),
        View::Sent => query.filter(EmailCampaign::status.is_in([CampaignStatus::Sent, CampaignStatus::Failed])),
    };
    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        let pattern = format!("%{search}%");
        query = query.filter(EmailCampaign::name.like(pattern.clone()) | EmailCampaign::subject.like(pattern));
    }

    query
}

fn row(campaign: &EmailCampaign) -> Value {
    json!({
        "id": campaign.id,
        "name": campaign.name,
        "subject": campaign.subject,
        "audience": campaign.audience.label(),
        "status": campaign.status,
        "status_label": campaign.status.label(),
        "recurrence": campaign.recurrence,
        "recurrence_label": campaign.recurrence.label(),
        "scheduled_at": campaign.scheduled_at,
        "sent_at": campaign.sent_at,
        "estimated_recipients": campaign.estimated_recipients,
        "is_editable": campaign.status.is_editable(),
    })
}
