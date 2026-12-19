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
