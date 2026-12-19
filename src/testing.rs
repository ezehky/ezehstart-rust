use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("PAYMENTS_WEBHOOK_VERIFY_SIGNATURE", "true"),
            ("PAYSTACK_SECRET_KEY", ""),
            ("QUEUE_CONNECTION", "sync"),
            ("R2_ACCESS_KEY_ID", ""),
            ("R2_SECRET_ACCESS_KEY", ""),
            ("R2_BUCKET", ""),
            ("R2_ENDPOINT", ""),
            ("R2_PUBLIC_URL", ""),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("STRIPE_SECRET_KEY", ""),
            ("STRIPE_WEBHOOK_SECRET", ""),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
