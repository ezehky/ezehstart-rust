use laravel::cache;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::SocialProvider;

#[model]
pub struct SiteSetting {
    pub id: u64,
    pub key: String,
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The site configuration an administrator edits from the dashboard rather than a deploy.
///
/// Every field has a default, so an install that never saved anything, or a stored document
/// missing a key added later, still reads as a complete configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteConfig {
    pub general: General,
    pub security: Security,
    pub email: EmailSettings,
    pub accounts: Accounts,
    pub site: Site,
    pub uploads: Uploads,
    pub storage: Storage,
    pub payments: Payments,
    pub mail: MailSettings,
    pub newsletter: Newsletter,
    pub branding: Branding,
    pub brand: Brand,
}

/// The brand colour, edited from Configuration › Brand colour. `actions::brand_colour` turns it
/// into the CSS variables the root view prints over the compiled stylesheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Brand {
    pub palette: BrandPalette,
    /// Only read for Custom. A preset copies its hex here so switching to Custom starts from it.
    pub primary: String,
}

impl Default for Brand {
    fn default() -> Self {
        Self {
            palette: BrandPalette::Teal,
            primary: BrandPalette::Teal.primary().unwrap_or_default().to_owned(),
        }
    }
}

impl Brand {
    /// The hex in force. A preset is read from the enum rather than the stored copy, so a preset
    /// tuned in code reaches every install using it; anything unreadable falls back to teal.
    pub fn primary(&self) -> String {
        let teal = BrandPalette::Teal.primary().unwrap_or_default();

        match self.palette.primary() {
            Some(hex) => hex.to_owned(),
            None => crate::actions::brand_colour::normalize(&self.primary).unwrap_or_else(|| teal.to_owned()),
        }
    }
}

/// The colours an install can start from. Each hex is the 600 shade, the light theme's button
/// colour; `actions::brand_colour` derives the rest around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BrandPalette {
    /// The colour app.css is compiled with.
    #[default]
    Teal,
    Sky,
    Indigo,
    Violet,
    Rose,
    Amber,
    Custom,
}

impl BrandPalette {
    pub const ALL: [BrandPalette; 7] = [
        Self::Teal,
        Self::Sky,
        Self::Indigo,
        Self::Violet,
        Self::Rose,
        Self::Amber,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Teal => "Teal",
            Self::Sky => "Sky",
            Self::Indigo => "Indigo",
            Self::Violet => "Violet",
            Self::Rose => "Rose",
            Self::Amber => "Amber",
            Self::Custom => "Custom",
        }
    }

    /// None for Custom, which has no colour of its own.
    pub fn primary(self) -> Option<&'static str> {
        match self {
            Self::Teal => Some("#0d9488"),
            Self::Sky => Some("#0284c7"),
            Self::Indigo => Some("#4f46e5"),
            Self::Violet => Some("#7c3aed"),
            Self::Rose => Some("#e11d48"),
            Self::Amber => Some("#d97706"),
            Self::Custom => None,
        }
    }
}

/// The site's marks and where it is found. Pictures are library images, recorded as usages
/// so the library won't delete one the site still shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Branding {
    pub logo: Option<u64>,
    /// For dark backgrounds.
    pub logo_dark: Option<u64>,
    pub favicon: Option<u64>,
    pub socials: Vec<SocialHandle>,
}

impl Branding {
    pub const USAGE_TYPE: &str = "site_branding";

    pub fn image_ids(&self) -> Vec<u64> {
        [self.logo, self.logo_dark, self.favicon]
            .into_iter()
            .flatten()
            .collect()
    }
}

/// A handle as it was typed: "@someone", "someone" or a full address. `SocialPlatform::url_for`
/// turns it into a link, so the stored value keeps whichever the admin meant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SocialHandle {
    pub platform: SocialPlatform,
    pub handle: String,
}

impl SocialHandle {
    pub fn url(&self) -> String {
        self.platform.url_for(&self.handle)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SocialPlatform {
    Facebook,
    Instagram,
    X,
    Tiktok,
    Youtube,
    Linkedin,
    Pinterest,
    Telegram,
    TelegramSupport,
    TelegramChannel,
    WhatsappGroup,
    WhatsappSupport,
    WhatsappChannel,
}

impl SocialPlatform {
    pub const ALL: [SocialPlatform; 13] = [
        Self::Facebook,
        Self::Instagram,
        Self::X,
        Self::Tiktok,
        Self::Youtube,
        Self::Linkedin,
        Self::Pinterest,
        Self::Telegram,
        Self::TelegramSupport,
        Self::TelegramChannel,
        Self::WhatsappGroup,
        Self::WhatsappSupport,
        Self::WhatsappChannel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Facebook => "Facebook",
            Self::Instagram => "Instagram",
            Self::X => "X",
            Self::Tiktok => "TikTok",
            Self::Youtube => "YouTube",
            Self::Linkedin => "LinkedIn",
            Self::Pinterest => "Pinterest",
            Self::Telegram => "Telegram",
            Self::TelegramSupport => "Telegram support",
            Self::TelegramChannel => "Telegram channel",
            Self::WhatsappGroup => "WhatsApp group",
            Self::WhatsappSupport => "WhatsApp support",
            Self::WhatsappChannel => "WhatsApp channel",
        }
    }

    /// The icon file under `public/images/socials`, shared by the platform's variants.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Facebook => "facebook",
            Self::Instagram => "instagram",
            Self::X => "x",
            Self::Tiktok => "tiktok",
            Self::Youtube => "youtube",
            Self::Linkedin => "linkedin",
            Self::Pinterest => "pinterest",
            Self::Telegram | Self::TelegramSupport | Self::TelegramChannel => "telegram",
            Self::WhatsappGroup | Self::WhatsappSupport | Self::WhatsappChannel => "whatsapp",
        }
    }

    pub fn url_for(self, handle: &str) -> String {
        let handle = handle.trim();
        if handle.starts_with("https://") || handle.starts_with("http://") {
            return handle.to_owned();
        }

        let handle = handle.trim_start_matches(['@', '/']);
        match self {
            Self::Facebook => format!("https://facebook.com/{handle}"),
            Self::Instagram => format!("https://instagram.com/{handle}"),
            Self::X => format!("https://x.com/{handle}"),
            Self::Tiktok => format!("https://tiktok.com/@{handle}"),
            Self::Youtube => format!("https://youtube.com/@{handle}"),
            Self::Linkedin => format!("https://linkedin.com/in/{handle}"),
            Self::Pinterest => format!("https://pinterest.com/{handle}"),
            Self::Telegram | Self::TelegramSupport | Self::TelegramChannel => format!("https://t.me/{handle}"),
            Self::WhatsappGroup | Self::WhatsappSupport | Self::WhatsappChannel => format!("https://wa.me/{handle}"),
        }
    }
}

/// Where outgoing mail goes and who it comes from. Only the choice lives here: each provider's
/// keys stay in `.env` (`config::services::MailKeys`), and one without them is never used.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MailSettings {
    pub provider: MailProvider,
    /// Every email that doesn't name its own sender. Blank falls back to MAIL_FROM_ADDRESS.
    pub sender: Sender,
    /// A domain rather than an address: campaigns send as anything@it...
    pub custom: Sender,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sender {
    pub from: String,
    pub from_name: String,
    pub reply_to: String,
    pub reply_to_name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MailProvider {
    /// Nothing leaves the server: every email is written to the log.
    #[default]
    Log,
    Resend,
    Brevo,
    Smtp,
}

impl MailProvider {
    pub const ALL: [MailProvider; 4] = [Self::Log, Self::Resend, Self::Brevo, Self::Smtp];

    pub fn label(self) -> &'static str {
        match self {
            Self::Log => "Log only",
            Self::Resend => "Resend",
            Self::Brevo => "Brevo",
            Self::Smtp => "SMTP",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Log => {
                "Writes every email to the application log. Nothing is delivered: for development, or until a provider is set up."
            }
            Self::Resend => "Sends through the Resend API. Needs a verified sending domain in Resend.",
            Self::Brevo => {
                "Sends through the Brevo (formerly Sendinblue) transactional API. Needs a verified sender in Brevo."
            }
            Self::Smtp => {
                "Any provider that offers SMTP: Mailgun, SendGrid, Zoho, Amazon SES, or your host's own mail server."
            }
        }
    }

    pub fn delivers(self) -> bool {
        self != Self::Log
    }
}

/// The public sign-up form. Off closes the form everywhere, popup and footer alike.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Newsletter {
    pub enabled: bool,
    pub footer: bool,
    pub popup: bool,
    /// Seconds on a page before the popup opens.
    pub popup_delay: u32,
}

impl Default for Newsletter {
    fn default() -> Self {
        Self {
            enabled: true,
            footer: true,
            popup: true,
            popup_delay: 5,
        }
    }
}

impl Newsletter {
    pub const MAX_POPUP_DELAY: u32 = 120;

    pub fn shows_footer(&self) -> bool {
        self.enabled && self.footer
    }

    pub fn shows_popup(&self) -> bool {
        self.enabled && self.popup
    }

    pub fn popup_delay(&self) -> u32 {
        self.popup_delay.clamp(1, Self::MAX_POPUP_DELAY)
    }
}

/// What a checkout adds on top of a purchase. Keyed by `PaymentVendor::key`; a vendor with no
/// entry charges nothing, which is every vendor until an owner sets a fee.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Payments {
    pub fees: std::collections::BTreeMap<String, FeeTerms>,
    /// ISO 3166 alpha-2 code of the country the site trades from. Flutterwave lists the banks
    /// of this country for a subaccount; empty means Nigeria.
    pub home_country: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FeeTerms {
    /// Hundredths of a percent, so 1.5% is 150 and the sum stays in integers.
    pub percent_bps: u32,
    /// Minor units of the default currency.
    pub flat: u64,
    /// The most the fee may come to, in minor units. Zero means no cap.
    pub cap: u64,
}

impl FeeTerms {
    pub fn fee_for(&self, amount: u64) -> u64 {
        let percent = ((u128::from(amount) * u128::from(self.percent_bps) + 5_000) / 10_000) as u64;
        let fee = percent.saturating_add(self.flat);

        if self.cap > 0 { fee.min(self.cap) } else { fee }
    }
}

/// Where new uploads go. Only the switch and the public address live here; the keys stay
/// in `.env` (see `config::services::R2`)...
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Storage {
    pub cloud: bool,
    /// Overrides R2_PUBLIC_URL, kept without a trailing slash.
    pub public_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub timezone: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Security {
    pub registration: bool,
    pub login_max_attempts: u32,
    pub login_decay_seconds: u32,
    /// How many earlier passwords an account may not reuse. Zero switches the check off...
    pub password_history: u32,
    /// Offer TOTP two-factor sign-in. Off closes the routes, and stops asking for codes...
    pub two_factor: bool,
    /// Offer passkey sign-in and enrolment. On by default: nothing about a passkey needs a key
    /// in `.env`. Off closes the routes as well as hiding the buttons.
    pub passkeys: bool,
    /// Ask for a Cloudflare Turnstile check on registration, password reset and the newsletter
    /// form, and on sign-in once an address has failed twice. Needs the keys in `.env`.
    pub captcha: bool,
    /// Offer signing in, or signing up, with a code mailed to the address instead of a password.
    pub email_code_sign_in: bool,
    /// Offer sign-in with Google, GitHub or Facebook. A provider also needs its keys in `.env`.
    pub social_sign_in: bool,
    /// Providers switched off here while their keys stay in `.env`.
    pub social_providers_off: Vec<SocialProvider>,
    /// Days of audit trail kept. Zero keeps it forever, and is the default: throwing an audit
    /// trail away is a decision somebody makes, not something an install does by itself.
    pub activity_log_retention_days: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSettings {
    pub verification: bool,
    /// Keep an unverified member out of their workspace until they verify, rather than only nagging...
    pub verification_strict: bool,
    /// Warn an account that never verifies, then remove it. Never while verification is off,
    /// when every new account is unverified and the sweep would take the whole member list...
    pub unverified_auto_delete: bool,
    pub unverified_notice_days: u32,
    pub unverified_delete_days: u32,
}

/// What happens to accounts over their lifetime: deletion on request, and the nudges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    /// Whether members may ask for their own account to be deleted at all.
    pub deletion: bool,
    pub deletion_days: u32,
    /// At the end of the window, keep an anonymized row where other records point at the
    /// account. Off removes it outright along with everything it owns.
    pub anonymize_after_deletion: bool,
    pub inactivity_reminder: bool,
    pub inactivity_reminder_days: u32,
    /// Whether members may download a copy of what the site holds about them. Off closes the
    /// route, not just the page.
    pub data_export: bool,
}

/// The media libraries: how much a member may hold, and what happens to a photo on the way in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Uploads {
    /// How many images one member may hold. Zero is no limit; administrators are never counted...
    pub user_image_limit: u32,
    /// How many videos one member may keep. Zero is no limit.
    pub user_video_limit: u32,
    /// The per-file ceiling, in kilobytes.
    pub max_image_size: u32,
    /// Re-encode JPEG and PNG as WebP, scaled to 2560px on the longest side.
    pub convert_to_webp: bool,
}

/// The public site: analytics, and the cookie banner in front of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Site {
    pub cookie_banner: bool,
    /// A Google Analytics 4 measurement ID. Set, the banner becomes a choice and the tag waits on it...
    pub measurement_id: String,
    /// Offices, branches, desks. None (never saved) shows placeholders; an empty list shows no section...
    pub contact_locations: Option<Vec<ContactLocation>>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContactLocation {
    pub label: String,
    pub address: String,
    pub phones: Vec<String>,
    pub emails: Vec<String>,
    /// A Google Maps or OpenStreetMap embed address, or a pasted iframe holding one.
    pub map: String,
}

impl ContactLocation {
    fn placeholder(label: &str, address: &str, phones: &[&str], emails: &[&str], map: &str) -> Self {
        Self {
            label: label.to_owned(),
            address: address.to_owned(),
            phones: phones.iter().map(|phone| (*phone).to_owned()).collect(),
            emails: emails.iter().map(|email| (*email).to_owned()).collect(),
            map: map.to_owned(),
        }
    }

    /// What a fresh install shows, so the section's shape is visible before it's filled in.
    pub fn placeholders() -> Vec<ContactLocation> {
        vec![
            Self::placeholder(
                "Head office",
                "12 Allen Avenue\nIkeja, Lagos",
                &["+2348000000001", "+2348000000002"],
                &["hello@example.com", "sales@example.com"],
                "https://maps.google.com/maps?q=Allen+Avenue%2C+Ikeja%2C+Lagos&output=embed",
            ),
            Self::placeholder(
                "Abuja branch",
                "3 Aminu Kano Crescent\nWuse II, Abuja",
                &["+2349000000003"],
                &["abuja@example.com"],
                "https://maps.google.com/maps?q=Aminu+Kano+Crescent%2C+Wuse+II%2C+Abuja&output=embed",
            ),
            Self::placeholder("Support desk", "", &["+2347000000004"], &["support@example.com"], ""),
        ]
    }

    /// Ready to render: blanks dropped and the map asked again, so a hand-edited document can't put
    /// anything on the page the form would have refused.
    pub fn cleaned(&self) -> ContactLocation {
        let filled = |values: &[String]| {
            values
                .iter()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
                .collect()
        };

        ContactLocation {
            label: self.label.trim().to_owned(),
            address: self.address.trim().to_owned(),
            phones: filled(&self.phones),
            emails: filled(&self.emails),
            map: map_embed_url(&self.map).unwrap_or_default(),
        }
    }
}

/// An embed address from Google Maps or OpenStreetMap over https, or None. A pasted iframe keeps
/// only its src; anything else is refused, because a frame on our page is our responsibility.
pub fn map_embed_url(value: &str) -> Option<String> {
    let mut value = value.trim().to_owned();

    if let Some(start) = value.to_ascii_lowercase().find("src=") {
        let rest = &value[start + 4..];
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let end = rest[1..].find(quote)?;
        value = rest[1..=end].to_owned();
    }

    let value = value.replace("&amp;", "&");
    let rest = value.strip_prefix("https://")?;
    let (host, path_and_query) = rest.split_once('/').map_or((rest, ""), |(host, path)| (host, path));
    let host = host.to_ascii_lowercase();
    let (path, query) = path_and_query.split_once('?').unwrap_or((path_and_query, ""));
    let path = format!("/{path}");

    if value
        .chars()
        .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>')
    {
        return None;
    }

    let google = matches!(host.as_str(), "www.google.com" | "google.com" | "maps.google.com")
        && (path.starts_with("/maps/embed")
            || (path.starts_with("/maps") && query.split('&').any(|pair| pair == "output=embed")));
    let open_street_map =
        matches!(host.as_str(), "www.openstreetmap.org" | "openstreetmap.org") && path == "/export/embed.html";

    (google || open_street_map).then_some(value)
}

impl Default for Site {
    fn default() -> Self {
        Self {
            cookie_banner: true,
            measurement_id: String::new(),
            contact_locations: None,
        }
    }
}

impl Site {
    /// The ID only when it has the shape GA4 gives one, so a typo never loads a stranger's script.
    pub fn measurement_id(&self) -> Option<String> {
        let id = self.measurement_id.trim().to_ascii_uppercase();
        let digits = id.strip_prefix("G-")?;

        (matches!(digits.len(), 4..=20) && digits.chars().all(|c| c.is_ascii_alphanumeric())).then_some(id)
    }

    pub fn contact_locations(&self) -> Vec<ContactLocation> {
        self.contact_locations
            .clone()
            .unwrap_or_else(ContactLocation::placeholders)
            .iter()
            .map(ContactLocation::cleaned)
            .filter(|location| !location.label.is_empty())
            .collect()
    }

    /// Asking needs something to ask about: without analytics the site sets only the cookies it needs.
    pub fn asks_for_consent(&self) -> bool {
        self.cookie_banner && self.measurement_id().is_some()
    }
}

impl Default for Uploads {
    fn default() -> Self {
        Self {
            user_image_limit: 50,
            user_video_limit: 25,
            max_image_size: 2048,
            convert_to_webp: true,
        }
    }
}

impl Default for General {
    fn default() -> Self {
        Self {
            name: laravel::config().app.name.clone(),
            email: String::new(),
            phone: String::new(),
            address: String::new(),
            timezone: "UTC".to_owned(),
        }
    }
}

impl Default for Security {
    fn default() -> Self {
        Self {
            registration: true,
            login_max_attempts: 5,
            login_decay_seconds: 60,
            password_history: 3,
            two_factor: false,
            passkeys: true,
            captcha: false,
            email_code_sign_in: true,
            social_sign_in: false,
            social_providers_off: Vec::new(),
            activity_log_retention_days: 0,
        }
    }
}

impl Security {
    pub const RETENTION_MIN_DAYS: u32 = 30;
    pub const RETENTION_MAX_DAYS: u32 = 3650;

    /// The window the nightly prune uses, or `None` while the trail is kept forever. A value
    /// written outside the form is held inside the bounds the form allows.
    pub fn activity_log_retention(&self) -> Option<u32> {
        match self.activity_log_retention_days {
            0 => None,
            days => Some(days.clamp(Self::RETENTION_MIN_DAYS, Self::RETENTION_MAX_DAYS)),
        }
    }
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            verification: true,
            verification_strict: false,
            unverified_auto_delete: true,
            unverified_notice_days: 2,
            unverified_delete_days: 3,
        }
    }
}

impl Default for Accounts {
    fn default() -> Self {
        Self {
            deletion: false,
            deletion_days: 30,
            anonymize_after_deletion: true,
            inactivity_reminder: true,
            inactivity_reminder_days: 30,
            data_export: true,
        }
    }
}

// The getters below clamp to the bounds the settings form enforces, so a hand-edited
// document can't set a window of zero and have the next sweep act on it...

impl EmailSettings {
    pub fn prunes_unverified(&self) -> bool {
        self.verification && self.unverified_auto_delete
    }

    pub fn unverified_notice_days(&self) -> i64 {
        i64::from(self.unverified_notice_days.clamp(1, 30))
    }

    /// Always at least a day past the notice, so the warning and the removal never share a run.
    pub fn unverified_delete_days(&self) -> i64 {
        let notice = self.unverified_notice_days();

        i64::from(self.unverified_delete_days.min(60)).max(notice + 1)
    }

    /// What the warning promises: the days between it and the removal.
    pub fn unverified_grace_days(&self) -> i64 {
        self.unverified_delete_days() - self.unverified_notice_days()
    }
}

impl Accounts {
    pub fn deletion_days(&self) -> i64 {
        i64::from(self.deletion_days.clamp(1, 365))
    }

    pub fn inactivity_reminder_days(&self) -> i64 {
        i64::from(self.inactivity_reminder_days.clamp(1, 365))
    }
}

impl Uploads {
    pub fn image_limit(&self) -> Option<u64> {
        (self.user_image_limit > 0).then_some(u64::from(self.user_image_limit))
    }

    pub fn video_limit(&self) -> Option<u64> {
        (self.user_video_limit > 0).then_some(u64::from(self.user_video_limit))
    }

    pub fn max_image_kilobytes(&self) -> u32 {
        self.max_image_size.clamp(64, 20480)
    }
}

const KEY: &str = "site";
const CACHE_KEY: &str = "site-settings:site";

impl SiteConfig {
    pub async fn load() -> laravel::Result<SiteConfig> {
        cache::remember(CACHE_KEY, 1.day(), async || {
            let stored = SiteSetting::query()
                .filter(SiteSetting::key.eq(KEY))
                .value(SiteSetting::value)
                .await?;

            Ok(stored
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default())
        })
        .await
    }

    pub async fn save(&self) -> laravel::Result<()> {
        let value = serde_json::to_value(self)?;

        match SiteSetting::first_where(SiteSetting::key.eq(KEY)).await? {
            Some(mut setting) => {
                update!(setting { value }).await?;
            }
            None => {
                create!(SiteSetting { key: KEY, value }).await?;
            }
        }

        cache::forget(CACHE_KEY).await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::map_embed_url;

    #[test]
    fn only_known_map_embeds_are_kept() {
        let google = "https://www.google.com/maps/embed?pb=abc";

        assert_eq!(map_embed_url(google).as_deref(), Some(google));
        assert_eq!(
            map_embed_url(&format!(r#"<iframe src="{google}" width="600"></iframe>"#)).as_deref(),
            Some(google)
        );
        assert!(map_embed_url("https://www.openstreetmap.org/export/embed.html?bbox=1").is_some());
        assert!(map_embed_url("http://www.google.com/maps/embed?pb=abc").is_none());
        assert!(map_embed_url("https://evil.example/maps/embed").is_none());
        assert!(map_embed_url("https://maps.google.com/maps?q=x").is_none());
    }
}
