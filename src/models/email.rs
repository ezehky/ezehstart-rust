use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{SocialPlatform, User};

/// What a campaign, template or saved section is made of. The editor keeps an `id` on each
/// block for its own bookkeeping; it is dropped here and handed out again on the next load.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailContent {
    pub blocks: Vec<Block>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

impl Align {
    pub fn css(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadingLevel {
    #[default]
    H1,
    H2,
    H3,
}

/// One piece of an email. Colours, addresses and markup are cleaned by
/// `actions::email_content::clean` before anything is stored, so the renderer can trust them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Block {
    Heading {
        #[serde(default)]
        text: String,
        #[serde(default)]
        level: HeadingLevel,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        color: Option<String>,
    },
    /// Rich text from the editor, sanitized like every other rich text.
    Paragraph {
        #[serde(default)]
        html: String,
        #[serde(default)]
        align: Align,
        #[serde(default)]
        color: Option<String>,
    },
    Button {
        #[serde(default)]
        text: String,
        #[serde(default)]
        url: String,
        #[serde(default)]
        align: Align,
        /// None paints the button in the design's brand colour.
        #[serde(default)]
        background: Option<String>,
        #[serde(default)]
        color: Option<String>,
        #[serde(default)]
        radius: u32,
    },
    Divider {
        #[serde(default)]
        color: Option<String>,
        #[serde(default = "one")]
        thickness: u32,
    },
    Spacer {
        #[serde(default = "spacer_height")]
        height: u32,
    },
    Image {
        #[serde(default)]
        image_id: Option<u64>,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        link_url: String,
        /// Percent of the content width.
        #[serde(default = "full_width")]
        width: u32,
        #[serde(default)]
        align: Align,
    },
    /// Hand-written markup, sanitized on the way in.
    Html {
        #[serde(default)]
        html: String,
    },
    /// Published posts, read when the email is rendered: the newest, one picked post, or the
    /// newest in a category or tag.
    Posts {
        #[serde(default)]
        mode: PostsMode,
        #[serde(default)]
        post_id: Option<u64>,
        #[serde(default)]
        category_id: Option<u64>,
        #[serde(default)]
        tag_id: Option<u64>,
        #[serde(default = "three")]
        limit: u32,
        #[serde(default)]
        layout: CardLayout,
        #[serde(default = "yes")]
        show_image: bool,
        #[serde(default = "yes")]
        show_excerpt: bool,
        #[serde(default)]
        show_date: bool,
        #[serde(default)]
        button_text: String,
    },
    /// Posts to read after the one named, by shared category, topped up with the newest.
    Related {
        #[serde(default)]
        post_id: Option<u64>,
        #[serde(default = "three")]
        limit: u32,
        #[serde(default)]
        heading: String,
        #[serde(default = "grid_three")]
        layout: CardLayout,
        #[serde(default = "yes")]
        show_image: bool,
        #[serde(default)]
        show_excerpt: bool,
        #[serde(default)]
        show_date: bool,
        #[serde(default)]
        button_text: String,
    },
    /// One of the site's own marks from Branding, so a new logo reaches every email.
    Logo {
        #[serde(default)]
        variant: LogoVariant,
        /// Pixels.
        #[serde(default = "logo_width")]
        width: u32,
        #[serde(default = "center")]
        align: Align,
        #[serde(default)]
        link_url: String,
    },
    /// Links to the site's social handles, or to a list of the block's own.
    Socials {
        #[serde(default)]
        source: SocialSource,
        #[serde(default)]
        links: Vec<SocialLink>,
        #[serde(default)]
        style: SocialStyle,
        #[serde(default)]
        variant: IconVariant,
        /// Icon size in pixels.
        #[serde(default = "icon_size")]
        size: u32,
        #[serde(default = "center")]
        align: Align,
    },
    /// Side by side on a wide screen. Columns never hold columns.
    Columns {
        #[serde(default)]
        columns: Vec<EmailContent>,
    },
    /// A saved section, read when the email is rendered so an edit to it reaches every email
    /// that uses it.
    Section {
        #[serde(default)]
        email_section_id: Option<u64>,
    },
}

fn one() -> u32 {
    1
}

fn three() -> u32 {
    3
}

fn yes() -> bool {
    true
}

fn spacer_height() -> u32 {
    24
}

fn full_width() -> u32 {
    100
}

fn logo_width() -> u32 {
    160
}

fn icon_size() -> u32 {
    28
}

fn center() -> Align {
    Align::Center
}

fn grid_three() -> CardLayout {
    CardLayout::Grid3
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostsMode {
    #[default]
    Latest,
    Specific,
    Category,
    Tag,
}

/// How post cards sit: a list with the picture beside the text, one large card, or a grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardLayout {
    #[default]
    List,
    Featured,
    Grid2,
    Grid3,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogoVariant {
    #[default]
    Logo,
    LogoDark,
    Favicon,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialSource {
    /// The handles on the Branding screen.
    #[default]
    Site,
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SocialStyle {
    #[default]
    Icons,
    Text,
}

/// Which of the three icon files a platform ships: its own colours, white or black.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconVariant {
    #[default]
    Colour,
    White,
    Black,
}

/// A link of the block's own. No platform, or a text style, shows the label.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SocialLink {
    pub platform: Option<SocialPlatform>,
    pub label: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EmailFont {
    #[default]
    Sans,
    Serif,
    Mono,
}

impl EmailFont {
    pub fn stack(self) -> &'static str {
        match self {
            Self::Sans => "Arial, Helvetica, sans-serif",
            Self::Serif => "Georgia, 'Times New Roman', serif",
            Self::Mono => "'Courier New', Courier, monospace",
        }
    }
}

/// The settings around the blocks: page and card colours, width, typeface, and the brand colour
/// buttons and the accent bar take unless they set their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailDesign {
    pub background: String,
    pub content_background: String,
    pub text_color: String,
    pub brand: String,
    pub width: u32,
    pub font: EmailFont,
    pub accent_bar: bool,
}

impl Default for EmailDesign {
    fn default() -> Self {
        Self {
            background: "#f1f5f9".to_owned(),
            content_background: "#ffffff".to_owned(),
            text_color: "#334155".to_owned(),
            brand: "#0f766e".to_owned(),
            width: 600,
            font: EmailFont::Sans,
            accent_bar: true,
        }
    }
}

impl EmailDesign {
    /// A new design, starting from the site's brand colour (`Brand::primary`).
    pub fn on_brand(brand: String) -> Self {
        Self {
            brand,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EmailSectionType {
    Header,
    Footer,
    Cta,
    Promo,
    #[default]
    Custom,
}

impl EmailSectionType {
    pub const ALL: [EmailSectionType; 5] = [Self::Header, Self::Footer, Self::Cta, Self::Promo, Self::Custom];

    pub fn label(self) -> &'static str {
        match self {
            Self::Header => "Header",
            Self::Footer => "Footer",
            Self::Cta => "Call to action",
            Self::Promo => "Promotion",
            Self::Custom => "Custom",
        }
    }
}

#[model]
pub struct EmailSection {
    pub id: u64,
    pub name: String,
    #[default]
    pub section_type: EmailSectionType,
    pub content: Json<EmailContent>,
    #[default]
    pub is_default: bool,
    #[default]
    pub used_count: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct EmailTemplate {
    pub id: u64,
    pub footer_section_id: Option<u64>,
    pub name: String,
    pub description: Option<String>,
    /// Only for a template that stands in for a system email.
    pub subject: Option<String>,
    pub system_email: Option<SystemEmail>,
    pub content: Json<EmailContent>,
    pub design: Json<EmailDesign>,
    #[default]
    pub used_count: u32,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The mail the app sends on its own that a template can stand in for. With no template
/// assigned, or one with no blocks yet, the built-in email goes out as before, so a slot can
/// be redesigned but never left broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SystemEmail {
    Welcome,
    UnverifiedWarning,
    InactivityReminder,
}

impl SystemEmail {
    pub const ALL: [SystemEmail; 3] = [Self::Welcome, Self::UnverifiedWarning, Self::InactivityReminder];

    pub fn label(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome (sign-up)",
            Self::UnverifiedWarning => "Unverified account warning",
            Self::InactivityReminder => "We missed you",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Welcome => {
                "Sent once, when an account is created. Carries the verification code when email verification is on."
            }
            Self::UnverifiedWarning => {
                "Sent once to an account that has not verified its email, before the sweep removes it."
            }
            Self::InactivityReminder => {
                "Sent to a member not seen for the configured number of days. Once per absence."
            }
        }
    }

    /// Used when the template leaves its own subject blank.
    pub fn default_subject(self) -> &'static str {
        match self {
            Self::Welcome => "Welcome to {{site.name}}",
            Self::UnverifiedWarning => "Verify your email to keep your {{site.name}} account",
            Self::InactivityReminder => "We missed you at {{site.name}}",
        }
    }

    /// The tokens this email adds to the site and reader ones, as (token, label).
    pub fn tokens(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Welcome => &[
                ("{{welcome.code}}", "Verification code (empty when verification is off)"),
                ("{{welcome.expires_minutes}}", "Minutes the code is valid for"),
                ("{{welcome.dashboard_url}}", "Dashboard link"),
            ],
            Self::UnverifiedWarning => &[
                ("{{unverified.days_left}}", "Days before the account is removed"),
                ("{{unverified.verify_url}}", "Verification link"),
            ],
            Self::InactivityReminder => &[
                ("{{inactivity.days}}", "Days since the last visit"),
                ("{{inactivity.login_url}}", "Sign-in link"),
            ],
        }
    }
}

/// Who a campaign goes to. Everybody who unsubscribed from the newsletter is left out of every
/// audience, whichever it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CampaignAudience {
    /// Every address on the mailing list, members or not.
    #[default]
    Newsletter,
    /// Every live, active member.
    Members,
    /// The addresses typed into the campaign.
    Specific,
    /// The members a notification type currently reaches.
    NotificationType,
}

impl CampaignAudience {
    pub const ALL: [CampaignAudience; 4] = [Self::Newsletter, Self::Members, Self::NotificationType, Self::Specific];

    pub fn label(self) -> &'static str {
        match self {
            Self::Newsletter => "Newsletter subscribers",
            Self::Members => "All members",
            Self::Specific => "Specific addresses",
            Self::NotificationType => "Members subscribed to a notification type",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CampaignStatus {
    #[default]
    Draft,
    Scheduled,
    Sending,
    Sent,
    Failed,
}

impl CampaignStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Scheduled => "Scheduled",
            Self::Sending => "Sending",
            Self::Sent => "Sent",
            Self::Failed => "Failed",
        }
    }

    pub fn is_editable(self) -> bool {
        matches!(self, Self::Draft | Self::Scheduled)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Recurrence {
    #[default]
    None,
    Daily,
    Weekly,
    Fortnightly,
    Monthly,
    Quarterly,
}

impl Recurrence {
    pub const ALL: [Recurrence; 6] = [
        Self::None,
        Self::Daily,
        Self::Weekly,
        Self::Fortnightly,
        Self::Monthly,
        Self::Quarterly,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "Once",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Fortnightly => "Fortnightly",
            Self::Monthly => "Monthly",
            Self::Quarterly => "Quarterly",
        }
    }

    /// The moment after `from` this lands on, or None when it never repeats. Calendar steps
    /// in UTC, so "monthly" keeps its date.
    pub fn next(self, from: Timestamp) -> Option<Timestamp> {
        let zoned = from.in_tz("UTC").ok()?;
        let next = match self {
            Self::None => return None,
            Self::Daily => zoned.plus(1.days()),
            Self::Weekly => zoned.plus(7.days()),
            Self::Fortnightly => zoned.plus(14.days()),
            Self::Monthly => zoned.plus(1.months()),
            Self::Quarterly => zoned.plus(3.months()),
        };

        Some(next.timestamp())
    }
}

#[model]
pub struct EmailCampaign {
    pub id: u64,
    pub user_id: Option<u64>,
    pub email_template_id: Option<u64>,
    pub footer_section_id: Option<u64>,
    pub name: String,
    pub subject: String,
    pub preview_text: Option<String>,
    pub from_name: String,
    pub from_email: String,
    pub reply_to: Option<String>,
    pub content: Json<EmailContent>,
    pub design: Json<EmailDesign>,
    #[default]
    pub audience: CampaignAudience,
    pub recipient_emails: Option<Json<Vec<String>>>,
    pub notification_type_id: Option<u64>,
    pub estimated_recipients: Option<u64>,
    #[default]
    pub status: CampaignStatus,
    pub scheduled_at: Option<Timestamp>,
    pub sent_at: Option<Timestamp>,
    #[default]
    pub recurrence: Recurrence,
    pub recurrence_ends_at: Option<Timestamp>,
    pub recurs_from_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl EmailSection {
    pub const USAGE_TYPE: &str = "email_section";
}

impl EmailTemplate {
    pub const USAGE_TYPE: &str = "email_template";
}

impl EmailCampaign {
    pub const USAGE_TYPE: &str = "email_campaign";

    pub fn emails(&self) -> Vec<String> {
        self.recipient_emails
            .as_ref()
            .map(|emails| emails.0.clone())
            .unwrap_or_default()
    }
}

#[factory(EmailCampaign)]
pub struct EmailCampaignFactory;

impl EmailCampaignFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<EmailCampaign> {
        create!(EmailCampaign {
            name: fake.sentence(),
            subject: fake.sentence(),
            from_name: "Ezeh Start",
            from_email: "hello@example.com",
            content: Json(EmailContent {
                blocks: vec![Block::Paragraph {
                    html: "<p>Hello {{user.first_name | default: \"there\"}}.</p>".to_owned(),
                    align: Align::Left,
                    color: None,
                }],
            }),
            design: Json(EmailDesign::default()),
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum RecipientStatus {
    #[default]
    Pending,
    /// Handed to the mail queue: the terminal success state here, since nothing in the sweep
    /// watches a queued job reach the inbox.
    Queued,
    Failed,
}

#[model]
pub struct EmailCampaignRecipient {
    pub id: u64,
    pub email_campaign_id: u64,
    pub user_id: Option<u64>,
    pub email: String,
    #[default]
    pub status: RecipientStatus,
    pub error: Option<String>,
    pub sent_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}
