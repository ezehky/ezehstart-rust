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
    /// A row per vendor call, for diagnosing an integration. Off by default: it grows quickly
    /// once traffic is real.
    #[env("PAYMENTS_TRACING", default = false)]
    pub tracing: bool,
    #[env("PAYMENTS_TRACING_RETENTION", default = 30)]
    pub tracing_retention_days: u32,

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

    #[env("FLUTTERWAVE_ENABLED", default = true)]
    pub flutterwave_enabled: bool,
    #[env("FLUTTERWAVE_SECRET_KEY")]
    pub flutterwave_secret: Option<String>,
    /// The secret hash set on the dashboard, echoed back in every webhook's verif-hash header.
    #[env("FLUTTERWAVE_WEBHOOK_HASH")]
    pub flutterwave_webhook_hash: Option<String>,

    #[env("PAYPAL_ENABLED", default = true)]
    pub paypal_enabled: bool,
    #[env("PAYPAL_SANDBOX", default = true)]
    pub paypal_sandbox: bool,
    #[env("PAYPAL_CLIENT_ID")]
    pub paypal_client_id: Option<String>,
    #[env("PAYPAL_SECRET")]
    pub paypal_secret: Option<String>,
    /// The id of the registered webhook, which PayPal's signature check needs.
    #[env("PAYPAL_WEBHOOK_ID")]
    pub paypal_webhook_id: Option<String>,

    #[env("OPAY_ENABLED", default = true)]
    pub opay_enabled: bool,
    #[env("OPAY_SANDBOX", default = true)]
    pub opay_sandbox: bool,
    #[env("OPAY_MERCHANT_ID")]
    pub opay_merchant_id: Option<String>,
    #[env("OPAY_PUBLIC_KEY")]
    pub opay_public: Option<String>,
    #[env("OPAY_SECRET_KEY")]
    pub opay_secret: Option<String>,
    #[env("OPAY_COUNTRY", default = "NG")]
    pub opay_country: String,
    /// OPay's own pages disagree on the host, so the one the merchant dashboard names can be
    /// pinned here.
    #[env("OPAY_BASE_URL")]
    pub opay_base_url: Option<String>,

    #[env("MONNIFY_ENABLED", default = true)]
    pub monnify_enabled: bool,
    #[env("MONNIFY_SANDBOX", default = true)]
    pub monnify_sandbox: bool,
    #[env("MONNIFY_API_KEY")]
    pub monnify_api_key: Option<String>,
    #[env("MONNIFY_SECRET_KEY")]
    pub monnify_secret: Option<String>,
    #[env("MONNIFY_CONTRACT_CODE")]
    pub monnify_contract_code: Option<String>,

    #[env("KORAPAY_ENABLED", default = true)]
    pub korapay_enabled: bool,
    #[env("KORAPAY_SECRET_KEY")]
    pub korapay_secret: Option<String>,

    #[env("BACHS_ENABLED", default = true)]
    pub bachs_enabled: bool,
    /// sk_live_ talks to the live API, anything else to the sandbox.
    #[env("BACHS_SECRET_KEY")]
    pub bachs_secret: Option<String>,
    #[env("BACHS_WEBHOOK_SECRET")]
    pub bachs_webhook_secret: Option<String>,
}

/// What each mail provider needs. Which one is used is a site setting (Email settings >
/// Delivery); the keys stay here, so a secret is never saved where an admin could read it back.
#[derive(Debug, Clone, Section)]
pub struct MailKeys {
    #[env("RESEND_API_KEY")]
    pub resend_key: Option<String>,
    #[env("BREVO_API_KEY")]
    pub brevo_key: Option<String>,
    #[env("MAIL_HOST")]
    pub smtp_host: Option<String>,
    #[env("MAIL_PORT")]
    pub smtp_port: Option<u16>,
    #[env("MAIL_USERNAME")]
    pub smtp_username: Option<String>,
    #[env("MAIL_PASSWORD")]
    pub smtp_password: Option<String>,
    /// `smtps` for TLS from the first byte; anything else upgrades with STARTTLS when offered.
    #[env("MAIL_SCHEME")]
    pub smtp_scheme: Option<String>,
}

/// Cloudflare Turnstile, the captcha on the guest forms. The site key is public by design (it
/// is in every page that shows the widget); the secret never leaves the server.
#[derive(Debug, Clone, Section)]
pub struct Turnstile {
    #[env("TURNSTILE_SITE_KEY")]
    pub site_key: Option<String>,
    #[env("TURNSTILE_SECRET_KEY")]
    pub secret: Option<String>,
}
