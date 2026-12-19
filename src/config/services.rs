use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The Cloudflare R2 bucket uploads may go to. The keys stay here, never in the site
/// configuration, so a secret is never saved to the database or shown on a screen.
#[derive(Debug, Clone, Section)]
pub struct R2 {
    #[env("R2_ACCESS_KEY_ID")]
    pub key: Option<String>,
    #[env("R2_SECRET_ACCESS_KEY")]
    pub secret: Option<String>,
    #[env("R2_BUCKET")]
    pub bucket: Option<String>,
    #[env("R2_ENDPOINT")]
    pub endpoint: Option<String>,
    #[env("R2_PUBLIC_URL")]
    pub public_url: Option<String>,
}

/// Payment vendor keys. Like R2's, they stay in `.env`: a secret an admin screen could read
/// back would not be a secret. A vendor is offered only once every key it needs is set, and
/// its switch turns it off without deleting them.
#[derive(Debug, Clone, Section)]
pub struct PaymentKeys {
    #[env("PAYMENTS_DEFAULT_VENDOR", default = "paystack")]
    pub default_vendor: String,
    #[env("PAYMENTS_CHECKOUT_EXPIRY", default = 60)]
    pub checkout_expiry_minutes: u32,
    /// Honoured only while running locally or under test: anywhere else an unsigned webhook
    /// is anybody on the internet telling the ledger they paid.
    #[env("PAYMENTS_WEBHOOK_VERIFY_SIGNATURE", default = true)]
    pub verify_webhook_signature: bool,

    #[env("PAYSTACK_ENABLED", default = true)]
    pub paystack_enabled: bool,
    #[env("PAYSTACK_SECRET_KEY")]
    pub paystack_secret: Option<String>,

    #[env("STRIPE_ENABLED", default = true)]
    pub stripe_enabled: bool,
    #[env("STRIPE_SECRET_KEY")]
    pub stripe_secret: Option<String>,
    /// The whsec_ signing secret of the webhook endpoint.
    #[env("STRIPE_WEBHOOK_SECRET")]
    pub stripe_webhook_secret: Option<String>,
}
