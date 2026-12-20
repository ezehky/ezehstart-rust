//! Marketing campaigns, from draft to sent.
//!
//! A campaign is scheduled (sending "now" is scheduling for now), and the `email:send-campaigns`
//! sweep does the rest every minute: it claims each due campaign with a conditional update,
//! writes one recipient row per address (unique per campaign), then works through the pending
//! rows in batches, claiming each before it is queued, so overlapping runs never mail twice.
//! An address that unsubscribed from the newsletter is left out of every audience. A repeating
//! campaign is copied into its next occurrence when it finishes; the sent row is never re-sent.

use std::collections::{BTreeSet, HashSet};

use laravel::db::Json;
use laravel::mail::{self, Address};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::actions::email_render::{self, Email, Reader, Resources, Variables};
use crate::actions::{email_content, email_templates, image_library, mail_delivery, newsletter, notifications};
use crate::mail::CampaignMail;
use crate::models::{
    ActivityAction, ActivityLog, CampaignAudience, CampaignStatus, EmailCampaign, EmailCampaignRecipient, EmailContent,
    EmailDesign, EmailSection, NewsletterSubscriber, NotificationType, RecipientStatus, Recurrence, SiteConfig, User,
    UserStatus, UserType,
};

pub const CHUNK: u64 = 200;
pub const MAX_SPECIFIC: usize = 500;
pub const MAX_TEST: usize = 5;

/// Every address the site may send a campaign as, as (address, label). A campaign's sender is
/// picked from these, or is anything at the custom domain: an address the provider was never
/// told about lands in spam.
pub fn sender_options(config: &SiteConfig) -> Vec<(String, String)> {
    let name = |preferred: &str| {
        Some(preferred.trim())
            .filter(|name| !name.is_empty())
            .unwrap_or(config.general.name.as_str())
            .to_owned()
    };
    let mut options = Vec::new();
    let sender = &config.mail.sender;

    if mail_delivery::is_email(&sender.from) {
        options.push((sender.from.trim().to_lowercase(), name(&sender.from_name)));
    }

    let fallback = laravel::config().mail.from.email().to_lowercase();
    if !options.iter().any(|(email, _)| *email == fallback) {
        options.push((fallback, name("")));
    }

    options
}

pub fn allows_sender(config: &SiteConfig, email: &str) -> bool {
    let email = email.trim().to_lowercase();

    sender_options(config).iter().any(|(option, _)| *option == email)
        || (mail_delivery::is_email(&email)
            && mail_delivery::custom_domain(&config.mail.custom.from)
                .is_some_and(|domain| email.ends_with(&format!("@{domain}"))))
}

/// The typed addresses, cleaned and deduplicated, in the order given.
pub fn valid_emails(emails: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();

    emails
        .iter()
        .map(|email| newsletter::normalize(email))
        .filter(|email| mail_delivery::is_email(email) && seen.insert(email.clone()))
        .collect()
}

/// Who the campaign would reach right now, as (address, member id).
pub async fn audience(campaign: &EmailCampaign) -> laravel::Result<Vec<(String, Option<u64>)>> {
    let opted_out = newsletter::opted_out().await?;
    let mut seen = BTreeSet::new();
    let mut people = Vec::new();

    let mut add = |email: String, user_id: Option<u64>| {
        let email = newsletter::normalize(&email);
        if !opted_out.contains(&email) && seen.insert(email.clone()) {
            people.push((email, user_id));
        }
    };

    match campaign.audience {
        CampaignAudience::Newsletter => {
            for subscriber in NewsletterSubscriber::query()
                .filter(NewsletterSubscriber::is_subscribed())
                .order_by(NewsletterSubscriber::id)
                .get()
                .await?
            {
                add(subscriber.email, subscriber.user_id);
            }
        }
        CampaignAudience::Members => {
            for member in User::query()
                .filter(User::user_type.eq(UserType::User) & User::is_live() & User::status.eq(UserStatus::Active))
                .order_by(User::id)
                .get()
                .await?
            {
                add(member.email, Some(member.id));
            }
        }
        CampaignAudience::NotificationType => {
            let notification_type = match campaign.notification_type_id {
                Some(id) => NotificationType::find(id).await?,
                None => None,
            };
            if let Some(notification_type) = notification_type {
                for member in notifications::subscribers(&notification_type)
                    .order_by(User::id)
                    .get()
                    .await?
                {
                    add(member.email, Some(member.id));
                }
            }
        }
        CampaignAudience::Specific => {
            let emails = valid_emails(&campaign.emails());
            let members: Vec<User> = match emails.is_empty() {
                true => Vec::new(),
                false => User::query().filter(User::email.is_in(emails.clone())).get().await?,
            };
            for email in emails {
                let user_id = members
                    .iter()
                    .find(|member| member.email == email)
                    .map(|member| member.id);
                add(email, user_id);
            }
        }
    }

    Ok(people)
}

/// What the campaign form sends, once parsed.
pub struct Draft {
    pub name: String,
    pub subject: String,
    pub preview_text: Option<String>,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: Option<String>,
    pub content: EmailContent,
    pub design: EmailDesign,
    pub footer_section_id: Option<u64>,
    pub audience: CampaignAudience,
    pub recipient_emails: Vec<String>,
    pub notification_type_id: Option<u64>,
    pub recurrence: Recurrence,
    pub recurrence_ends_at: Option<Timestamp>,
}

fn snapshot(campaign: &EmailCampaign) -> serde_json::Value {
    serde_json::json!({
        "name": campaign.name,
        "subject": campaign.subject,
        "preview_text": campaign.preview_text,
        "from": format!("{} <{}>", campaign.from_name, campaign.from_email),
        "reply_to": campaign.reply_to,
        "audience": campaign.audience,
        "recipient_emails": campaign.emails().len(),
        "notification_type_id": campaign.notification_type_id,
        "footer_section_id": campaign.footer_section_id,
        "recurrence": campaign.recurrence,
        "recurrence_ends_at": campaign.recurrence_ends_at,
        "content_changed": false,
    })
}

/// Create (`existing` None) or update a draft or scheduled campaign.
pub async fn save(
    admin: &User,
    existing: Option<EmailCampaign>,
    template_id: Option<u64>,
    draft: Draft,
    request: &Request,
) -> laravel::Result<EmailCampaign> {
    let config = SiteConfig::load().await?;

    if !allows_sender(&config, &draft.from_email) {
        invalid!(from_email => "Send from one of the site's own addresses, or an address at the custom domain on Email settings.");
    }
    if draft.audience == CampaignAudience::Specific {
        let emails = valid_emails(&draft.recipient_emails);
        if emails.is_empty() {
            invalid!(recipient_emails => "Add at least one valid address.");
        }
        if emails.len() > MAX_SPECIFIC {
            invalid!(recipient_emails => format!("At most {MAX_SPECIFIC} addresses; use the newsletter for more."));
        }
    }

    if draft.audience == CampaignAudience::NotificationType && draft.notification_type_id.is_none() {
        invalid!(notification_type_id => "Pick the notification type whose members get this.");
    }

    let recipient_emails = match draft.audience {
        CampaignAudience::Specific => Some(Json(valid_emails(&draft.recipient_emails))),
        _ => None,
    };
    let notification_type_id = match draft.audience {
        CampaignAudience::NotificationType => draft.notification_type_id,
        _ => None,
    };
    let recurrence_ends_at = match draft.recurrence {
        Recurrence::None => None,
        _ => draft.recurrence_ends_at,
    };

    let campaign = match existing {
        None => {
            let campaign = create!(EmailCampaign {
                user_id: Some(admin.id),
                email_template_id: template_id,
                footer_section_id: draft.footer_section_id,
                name: &draft.name,
                subject: &draft.subject,
                preview_text: draft.preview_text,
                from_name: &draft.from_name,
                from_email: draft.from_email.trim().to_lowercase(),
                reply_to: draft.reply_to,
                content: Json(draft.content),
                design: Json(draft.design),
                audience: draft.audience,
                recipient_emails,
                notification_type_id,
                recurrence: draft.recurrence,
                recurrence_ends_at,
            })
            .await?;

            ActivityLog::entry(
                ActivityAction::EmailCampaignCreate,
                format!("Created the campaign {}.", campaign.name),
            )
            .by(admin)
            .on("email_campaign", campaign.id)
            .from(request)
            .save()
            .await?;

            if let Some(template_id) = template_id {
                email_templates::record_use(template_id).await?;
            }

            campaign
        }
        Some(mut campaign) => {
            if !campaign.status.is_editable() {
                invalid!(name => "A campaign that is sending or sent can't be changed. Duplicate it instead.");
            }

            let original = snapshot(&campaign);
            let content_changed = campaign.content.0 != draft.content || campaign.design.0 != draft.design;

            update!(campaign {
                footer_section_id: draft.footer_section_id,
                name: &draft.name,
                subject: &draft.subject,
                preview_text: draft.preview_text,
                from_name: &draft.from_name,
                from_email: draft.from_email.trim().to_lowercase(),
                reply_to: draft.reply_to,
                content: Json(draft.content),
                design: Json(draft.design),
                audience: draft.audience,
                recipient_emails,
                notification_type_id,
                recurrence: draft.recurrence,
                recurrence_ends_at,
            })
            .await?;

            let mut changed = snapshot(&campaign);
            changed["content_changed"] = content_changed.into();

            if changed != original {
                ActivityLog::entry(
                    ActivityAction::EmailCampaignUpdate,
                    format!("Updated the campaign {}.", campaign.name),
                )
                .by(admin)
                .on("email_campaign", campaign.id)
                .changes(original, changed)
                .from(request)
                .save()
                .await?;
            }

            campaign
        }
    };

    track_images(&campaign).await?;

    Ok(campaign)
}

async fn track_images(campaign: &EmailCampaign) -> laravel::Result<()> {
    let ids: Vec<u64> = email_content::image_ids(&campaign.content.0).into_iter().collect();

    image_library::sync_usages(EmailCampaign::USAGE_TYPE, campaign.id, "content", &ids).await
}

/// Sets the moment the sweep may start it. `at` in the past (or now) sends on the next run.
pub async fn schedule(
    admin: &User,
    campaign: &mut EmailCampaign,
    at: Timestamp,
    request: &Request,
) -> laravel::Result<()> {
    if !campaign.status.is_editable() {
        invalid!(scheduled_at => "This campaign has already gone out.");
    }
    if audience(campaign).await?.is_empty() {
        invalid!(scheduled_at => "Nobody would receive this campaign. Check the audience.");
    }

    let original = serde_json::json!({ "status": campaign.status, "scheduled_at": campaign.scheduled_at });
    update!(campaign {
        status: CampaignStatus::Scheduled,
        scheduled_at: Some(at),
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::EmailCampaignSchedule,
        format!("Scheduled the campaign {}.", campaign.name),
    )
    .by(admin)
    .on("email_campaign", campaign.id)
    .changes(
        original,
        serde_json::json!({ "status": campaign.status, "scheduled_at": campaign.scheduled_at }),
    )
    .from(request)
    .save()
    .await?;

    Ok(())
}

/// Back to a draft, unless the sweep has already claimed it.
pub async fn unschedule(admin: &User, campaign: &EmailCampaign, request: &Request) -> laravel::Result<bool> {
    let claimed = update!(EmailCampaign::query().filter(
        EmailCampaign::id.eq(campaign.id) & EmailCampaign::status.eq(CampaignStatus::Scheduled)
    ) {
        status: CampaignStatus::Draft,
        scheduled_at: None::<Timestamp>,
    })
    .await?;

    if claimed > 0 {
        ActivityLog::entry(
            ActivityAction::EmailCampaignSchedule,
            format!("Took the campaign {} off the schedule.", campaign.name),
        )
        .by(admin)
        .on("email_campaign", campaign.id)
        .from(request)
        .save()
        .await?;
    }

    Ok(claimed > 0)
}

/// A new draft with the same content, for resending or starting over.
pub async fn duplicate(admin: &User, campaign: &EmailCampaign, request: &Request) -> laravel::Result<EmailCampaign> {
    let copy = create!(EmailCampaign {
        user_id: Some(admin.id),
        email_template_id: campaign.email_template_id,
        footer_section_id: campaign.footer_section_id,
        name: format!("{} (copy)", campaign.name),
        subject: &campaign.subject,
        preview_text: campaign.preview_text.clone(),
        from_name: &campaign.from_name,
        from_email: &campaign.from_email,
        reply_to: campaign.reply_to.clone(),
        content: campaign.content.clone(),
        design: campaign.design.clone(),
        audience: campaign.audience,
        recipient_emails: campaign.recipient_emails.clone(),
        notification_type_id: campaign.notification_type_id,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::EmailCampaignCreate,
        format!("Duplicated the campaign {} as a new draft.", campaign.name),
    )
    .by(admin)
    .on("email_campaign", copy.id)
    .from(request)
    .save()
    .await?;
    track_images(&copy).await?;

    Ok(copy)
}

pub async fn delete(admin: &User, campaign: EmailCampaign, request: &Request) -> laravel::Result<()> {
    if campaign.status == CampaignStatus::Sending {
        invalid!(campaign => "A campaign can't be deleted while it is sending.");
    }

    let (name, id) = (campaign.name.clone(), campaign.id);
    image_library::sync_usages(EmailCampaign::USAGE_TYPE, id, "content", &[]).await?;
    campaign.delete().await?;

    ActivityLog::entry(
        ActivityAction::EmailCampaignDelete,
        format!("Deleted the campaign {name}."),
    )
    .by(admin)
    .on("email_campaign", id)
    .from(request)
    .save()
    .await?;

    Ok(())
}

async fn footer_of(campaign: &EmailCampaign) -> laravel::Result<Option<EmailContent>> {
    Ok(match campaign.footer_section_id {
        Some(id) => EmailSection::find(id).await?.map(|section| section.content.0),
        None => None,
    })
}

/// Everything needed to render a campaign for one reader after another.
pub struct Prepared {
    footer: Option<EmailContent>,
    resources: Resources,
    config: SiteConfig,
}

pub async fn prepare(campaign: &EmailCampaign) -> laravel::Result<Prepared> {
    let footer = footer_of(campaign).await?;
    let mut contents = vec![&campaign.content.0];
    if let Some(footer) = &footer {
        contents.push(footer);
    }
    let resources = Resources::load(&contents).await?;

    Ok(Prepared {
        footer,
        resources,
        config: SiteConfig::load().await?,
    })
}

pub fn render_for(
    campaign: &EmailCampaign,
    prepared: &Prepared,
    reader: &Reader,
) -> laravel::Result<(email_render::Rendered, Variables)> {
    let variables = Variables::new(&prepared.config, reader)?;
    let rendered = email_render::render(
        &Email {
            subject: &campaign.subject,
            preview_text: campaign.preview_text.as_deref(),
            content: &campaign.content.0,
            design: &campaign.design.0,
            footer: prepared.footer.as_ref(),
        },
        &prepared.resources,
        &variables,
    );

    Ok((rendered, variables))
}

fn mail_for(campaign: &EmailCampaign, rendered: email_render::Rendered, email: &str) -> laravel::Result<CampaignMail> {
    Ok(CampaignMail {
        from: Address::new(&campaign.from_email).with_name(&campaign.from_name),
        reply_to: campaign.reply_to.clone(),
        subject: rendered.subject,
        text: email_render::plain_text(&rendered.html),
        html: rendered.html,
        unsubscribe_url: newsletter::unsubscribe_url(email)?,
    })
}

/// Straight to the addresses given, now, rendered as the admin would see it. Logged.
pub async fn send_test(
    admin: &User,
    campaign: &EmailCampaign,
    emails: &[String],
    request: &Request,
) -> laravel::Result<usize> {
    let emails = valid_emails(emails);
    let prepared = prepare(campaign).await?;
    let mut sent = 0;

    for email in emails.iter().take(MAX_TEST) {
        let (rendered, _) = render_for(campaign, &prepared, &Reader::of(admin))?;
        let mut message = mail_for(campaign, rendered, email)?;
        message.subject = format!("[Test] {}", message.subject);

        match mail::to(email.as_str()).send(message).await {
            Ok(_) => sent += 1,
            Err(error) => tracing::warn!(campaign = campaign.id, %error, "A campaign test email failed"),
        }
    }

    ActivityLog::entry(
        ActivityAction::EmailCampaignTest,
        format!("Sent a test of {} to {sent} address(es).", campaign.name),
    )
    .by(admin)
    .on("email_campaign", campaign.id)
    .from(request)
    .save()
    .await?;

    Ok(sent)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SweepCounts {
    pub started: usize,
    pub queued: usize,
    pub failed: usize,
    pub finished: usize,
}

/// One run of the sweep. `dry_run` counts the campaigns that are due and changes nothing.
pub async fn sweep(dry_run: bool) -> laravel::Result<SweepCounts> {
    let mut counts = SweepCounts::default();
    let due = EmailCampaign::query()
        .filter(EmailCampaign::status.eq(CampaignStatus::Scheduled) & EmailCampaign::scheduled_at.le(laravel::now()))
        .order_by(EmailCampaign::scheduled_at)
        .get()
        .await?;

    if dry_run {
        counts.started = due.len();
        return Ok(counts);
    }

    for campaign in due {
        if start(campaign).await? {
            counts.started += 1;
        }
    }

    let sending = EmailCampaign::query()
        .filter(EmailCampaign::status.eq(CampaignStatus::Sending))
        .get()
        .await?;

    for campaign in sending {
        let (queued, failed) = work(&campaign).await?;
        counts.queued += queued;
        counts.failed += failed;

        if finish(campaign).await? {
            counts.finished += 1;
        }
    }

    Ok(counts)
}

/// Claims a due campaign and writes its recipient rows. False when another run got there first.
async fn start(mut campaign: EmailCampaign) -> laravel::Result<bool> {
    let claimed = update!(EmailCampaign::query().filter(
        EmailCampaign::id.eq(campaign.id) & EmailCampaign::status.eq(CampaignStatus::Scheduled)
    ) {
        status: CampaignStatus::Sending,
    })
    .await?;

    if claimed == 0 {
        return Ok(false);
    }

    let people = audience(&campaign).await?;
    let existing: HashSet<String> = EmailCampaignRecipient::query()
        .filter(EmailCampaignRecipient::email_campaign_id.eq(campaign.id))
        .pluck(EmailCampaignRecipient::email)
        .await?
        .into_iter()
        .collect();

    for (email, user_id) in &people {
        if existing.contains(email) {
            continue;
        }
        // The unique index is the last word: a row another run wrote is simply already there.
        let _ = create!(EmailCampaignRecipient {
            email_campaign_id: campaign.id,
            user_id: *user_id,
            email: email,
        })
        .await;
    }

    update!(campaign {
        estimated_recipients: Some(people.len() as u64),
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::EmailCampaignSend,
        format!(
            "Started sending the campaign {} to {} address(es).",
            campaign.name,
            people.len()
        ),
    )
    .on("email_campaign", campaign.id)
    .save()
    .await?;

    Ok(true)
}

/// Queues one batch of pending rows, each claimed before it goes.
async fn work(campaign: &EmailCampaign) -> laravel::Result<(usize, usize)> {
    let rows = EmailCampaignRecipient::query()
        .filter(
            EmailCampaignRecipient::email_campaign_id.eq(campaign.id)
                & EmailCampaignRecipient::status.eq(RecipientStatus::Pending),
        )
        .with(EmailCampaignRecipient::user)
        .order_by(EmailCampaignRecipient::id)
        .limit(CHUNK)
        .get()
        .await?;

    if rows.is_empty() {
        return Ok((0, 0));
    }

    let prepared = prepare(campaign).await?;
    let (mut queued, mut failed) = (0, 0);

    for row in rows {
        let claimed = update!(EmailCampaignRecipient::query().filter(
            EmailCampaignRecipient::id.eq(row.id) & EmailCampaignRecipient::status.eq(RecipientStatus::Pending)
        ) {
            status: RecipientStatus::Queued,
            sent_at: Some(laravel::now()),
        })
        .await?;
        if claimed == 0 {
            continue;
        }

        let user = row.user.try_loaded().and_then(Option::as_ref);
        let outcome: laravel::Result<()> = async {
            let (rendered, _) = render_for(campaign, &prepared, &Reader::address(&row.email, user))?;
            let message = mail_for(campaign, rendered, &row.email)?;
            mail::to(row.email.as_str()).queue(message).await?;
            Ok(())
        }
        .await;

        match outcome {
            Ok(()) => queued += 1,
            Err(error) => {
                failed += 1;
                update!(EmailCampaignRecipient::query().filter(EmailCampaignRecipient::id.eq(row.id)) {
                    status: RecipientStatus::Failed,
                    error: Some(error.to_string().chars().take(1000).collect::<String>()),
                })
                .await?;
            }
        }
    }

    Ok((queued, failed))
}

/// Marks the campaign done once nothing is pending, and schedules the next run of a series.
async fn finish(campaign: EmailCampaign) -> laravel::Result<bool> {
    let pending = EmailCampaignRecipient::query()
        .filter(
            EmailCampaignRecipient::email_campaign_id.eq(campaign.id)
                & EmailCampaignRecipient::status.eq(RecipientStatus::Pending),
        )
        .exists()
        .await?;
    if pending {
        return Ok(false);
    }

    let reached = EmailCampaignRecipient::query()
        .filter(
            EmailCampaignRecipient::email_campaign_id.eq(campaign.id)
                & EmailCampaignRecipient::status.eq(RecipientStatus::Queued),
        )
        .exists()
        .await?;
    let status = if reached {
        CampaignStatus::Sent
    } else {
        CampaignStatus::Failed
    };

    let claimed = update!(EmailCampaign::query().filter(
        EmailCampaign::id.eq(campaign.id) & EmailCampaign::status.eq(CampaignStatus::Sending)
    ) {
        status: status,
        sent_at: Some(laravel::now()),
    })
    .await?;

    if claimed > 0 {
        next_occurrence(&campaign).await?;
    }

    Ok(claimed > 0)
}

/// The next run of a repeating campaign, as its own scheduled row. Measured from when this one
/// was meant to go, so a slow queue doesn't drag the series later; runs missed in an outage are
/// skipped rather than sent as a backlog.
pub async fn next_occurrence(campaign: &EmailCampaign) -> laravel::Result<Option<EmailCampaign>> {
    let from = campaign.scheduled_at.unwrap_or_else(|| laravel::now().timestamp());
    let now = laravel::now().timestamp();
    let Some(mut at) = campaign.recurrence.next(from) else {
        return Ok(None);
    };

    while at <= now {
        match campaign.recurrence.next(at) {
            Some(next) if next > at => at = next,
            _ => return Ok(None),
        }
    }
    if campaign.recurrence_ends_at.is_some_and(|ends| at > ends) {
        return Ok(None);
    }

    let occurrence = create!(EmailCampaign {
        user_id: campaign.user_id,
        email_template_id: campaign.email_template_id,
        footer_section_id: campaign.footer_section_id,
        name: &campaign.name,
        subject: &campaign.subject,
        preview_text: campaign.preview_text.clone(),
        from_name: &campaign.from_name,
        from_email: &campaign.from_email,
        reply_to: campaign.reply_to.clone(),
        content: campaign.content.clone(),
        design: campaign.design.clone(),
        audience: campaign.audience,
        recipient_emails: campaign.recipient_emails.clone(),
        notification_type_id: campaign.notification_type_id,
        status: CampaignStatus::Scheduled,
        scheduled_at: Some(at),
        recurrence: campaign.recurrence,
        recurrence_ends_at: campaign.recurrence_ends_at,
        recurs_from_id: Some(campaign.recurs_from_id.unwrap_or(campaign.id)),
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::EmailCampaignSchedule,
        format!(
            "Scheduled the next {} run of {}.",
            campaign.recurrence.label().to_lowercase(),
            campaign.name
        ),
    )
    .on("email_campaign", occurrence.id)
    .save()
    .await?;
    track_images(&occurrence).await?;

    Ok(Some(occurrence))
}

/// For the editor's preview: the content as it stands, unsaved, for the admin as the reader.
pub async fn preview(
    admin: &User,
    subject: &str,
    preview_text: Option<&str>,
    content: &EmailContent,
    design: &EmailDesign,
    footer_section_id: Option<u64>,
) -> laravel::Result<String> {
    let footer = match footer_section_id {
        Some(id) => EmailSection::find(id).await?.map(|section| section.content.0),
        None => None,
    };
    let mut contents = vec![content];
    if let Some(footer) = &footer {
        contents.push(footer);
    }
    let resources = Resources::load(&contents).await?;
    let variables = Variables::new(&SiteConfig::load().await?, &Reader::of(admin))?;

    Ok(email_render::render(
        &Email {
            subject,
            preview_text,
            content,
            design,
            footer: footer.as_ref(),
        },
        &resources,
        &variables,
    )
    .html)
}
