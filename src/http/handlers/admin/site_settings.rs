use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use laravel::validation::invalid;

use crate::actions::{captcha, social_accounts};
use crate::models::{
    Accounts, ActivityAction, ActivityLog, EmailSettings, General, Newsletter, Security, Site, SiteConfig,
    SocialProvider, Uploads, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct SiteSettingsForm {
    #[validate(required, max_length(100))]
    name: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    email: Option<String>,
    #[validate(max_length(30))]
    phone: Option<String>,
    #[validate(max_length(500))]
    address: Option<String>,
    #[validate(required, max_length(64))]
    timezone: String,
    #[serde(default)]
    registration: bool,
    #[validate(required, between(1, 50))]
    login_max_attempts: u32,
    #[validate(required, between(10, 3600))]
    login_decay_seconds: u32,
    #[validate(required, between(0, 24))]
    password_history: u32,
    #[validate(required, between(0, 3650))]
    activity_log_retention_days: u32,
    #[serde(default)]
    two_factor: bool,
    #[serde(default)]
    passkeys: bool,
    #[serde(default)]
    captcha: bool,
    #[serde(default)]
    email_code_sign_in: bool,
    #[serde(default)]
    social_sign_in: bool,
    /// The slugs of the providers left on.
    #[serde(default)]
    social_providers: Vec<String>,
    #[serde(default)]
    verification: bool,
    #[serde(default)]
    verification_strict: bool,
    #[serde(default)]
    unverified_auto_delete: bool,
    #[validate(required, between(1, 30))]
    unverified_notice_days: u32,
    #[validate(required, between(2, 60), gt(unverified_notice_days))]
    unverified_delete_days: u32,
    #[serde(default)]
    account_deletion: bool,
    #[validate(required, between(1, 365))]
    account_deletion_days: u32,
    #[serde(default)]
    anonymize_after_deletion: bool,
    #[serde(default)]
    inactivity_reminder: bool,
    #[serde(default)]
    data_export: bool,
    #[validate(required, between(1, 365))]
    inactivity_reminder_days: u32,
    #[serde(default)]
    cookie_banner: bool,
    #[validate(max_length(24))]
    measurement_id: Option<String>,
    #[validate(required, between(0, 100000))]
    user_image_limit: u32,
    #[validate(required, between(0, 10000))]
    user_video_limit: u32,
    #[validate(required, between(64, 20480))]
    max_image_size: u32,
    #[serde(default)]
    convert_to_webp: bool,
    #[serde(default)]
    newsletter: bool,
    #[serde(default)]
    newsletter_footer: bool,
    #[serde(default)]
    newsletter_popup: bool,
    #[validate(between(1, 120))]
    newsletter_popup_delay: Option<u32>,
}

pub async fn edit() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    Ok(inertia::render(
        "admin/SiteSettings",
        props! {
            config,
            captchaConfigured => captcha::is_configured(),
            socialProviders => SocialProvider::ALL.map(|provider| serde_json::json!({
                "slug": provider.slug(),
                "label": provider.label(),
                "configured": social_accounts::is_configured(provider),
            })),
        },
    ))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SiteSettingsForm>().await?;
    let original = SiteConfig::load().await?;

    let site = Site {
        cookie_banner: form.cookie_banner,
        measurement_id: form
            .measurement_id
            .clone()
            .unwrap_or_default()
            .trim()
            .to_ascii_uppercase(),
        contact_locations: original.site.contact_locations.clone(),
    };

    if (1..Security::RETENTION_MIN_DAYS).contains(&form.activity_log_retention_days) {
        invalid!(activity_log_retention_days => "Keep at least 30 days of activity, or 0 to keep it all.");
    }

    if !site.measurement_id.is_empty() && site.measurement_id().is_none() {
        invalid!(measurement_id => "A Google Analytics 4 measurement ID looks like G-XXXXXXXXXX.");
    }

    let config = SiteConfig {
        general: General {
            name: form.name,
            email: form.email.unwrap_or_default(),
            phone: form.phone.unwrap_or_default(),
            address: form.address.unwrap_or_default(),
            timezone: form.timezone,
        },
        security: Security {
            registration: form.registration,
            login_max_attempts: form.login_max_attempts,
            login_decay_seconds: form.login_decay_seconds,
            password_history: form.password_history,
            activity_log_retention_days: form.activity_log_retention_days,
            two_factor: form.two_factor,
            passkeys: form.passkeys,
            captcha: form.captcha,
            email_code_sign_in: form.email_code_sign_in,
            social_sign_in: form.social_sign_in,
            social_providers_off: SocialProvider::ALL
                .into_iter()
                .filter(|provider| !form.social_providers.iter().any(|slug| slug == provider.slug()))
                .collect(),
        },
        email: EmailSettings {
            verification: form.verification,
            // Strict means nothing without verification, so it can't be left on by itself...
            verification_strict: form.verification && form.verification_strict,
            unverified_auto_delete: form.unverified_auto_delete,
            unverified_notice_days: form.unverified_notice_days,
            unverified_delete_days: form.unverified_delete_days,
        },
        accounts: Accounts {
            deletion: form.account_deletion,
            deletion_days: form.account_deletion_days,
            anonymize_after_deletion: form.anonymize_after_deletion,
            inactivity_reminder: form.inactivity_reminder,
            inactivity_reminder_days: form.inactivity_reminder_days,
            data_export: form.data_export,
        },
        site,
        uploads: Uploads {
            user_image_limit: form.user_image_limit,
            user_video_limit: form.user_video_limit,
            max_image_size: form.max_image_size,
            convert_to_webp: form.convert_to_webp,
        },
        storage: original.storage.clone(),
        payments: original.payments.clone(),
        mail: original.mail.clone(),
        branding: original.branding.clone(),
        brand: original.brand.clone(),
        newsletter: Newsletter {
            enabled: form.newsletter,
            footer: form.newsletter_footer,
            popup: form.newsletter_popup,
            popup_delay: form.newsletter_popup_delay.unwrap_or(original.newsletter.popup_delay),
        },
    };

    config.save().await?;

    ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the site configuration.")
        .by(&admin)
        .changes(serde_json::to_value(&original)?, serde_json::to_value(&config)?)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Settings saved."))
}
