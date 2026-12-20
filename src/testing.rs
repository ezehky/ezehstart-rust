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
            ("BACHS_SECRET_KEY", ""),
            ("BACHS_WEBHOOK_SECRET", ""),
            ("BCRYPT_ROUNDS", "4"),
            ("BREVO_API_KEY", ""),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("FLUTTERWAVE_SECRET_KEY", ""),
            ("FLUTTERWAVE_WEBHOOK_HASH", ""),
            ("INERTIA_SSR", "false"),
            ("KORAPAY_SECRET_KEY", ""),
            ("MAIL_HOST", ""),
            ("MAIL_MAILER", "log"),
            ("MONNIFY_API_KEY", ""),
            ("MONNIFY_CONTRACT_CODE", ""),
            ("MONNIFY_SECRET_KEY", ""),
            ("OPAY_MERCHANT_ID", ""),
            ("OPAY_PUBLIC_KEY", ""),
            ("OPAY_SECRET_KEY", ""),
            ("OTEL_SDK_DISABLED", "true"),
            ("PAYMENTS_WEBHOOK_VERIFY_SIGNATURE", "true"),
            ("PAYPAL_CLIENT_ID", ""),
            ("PAYPAL_SECRET", ""),
            ("PAYPAL_WEBHOOK_ID", ""),
            ("PAYSTACK_SECRET_KEY", ""),
            ("FACEBOOK_CLIENT_ID", ""),
            ("FACEBOOK_CLIENT_SECRET", ""),
            ("GITHUB_CLIENT_ID", "test-github-id"),
            ("GITHUB_CLIENT_SECRET", "test-github-secret"),
            ("GOOGLE_CLIENT_ID", "test-google-id"),
            ("GOOGLE_CLIENT_SECRET", "test-google-secret"),
            ("QUEUE_CONNECTION", "sync"),
            ("R2_ACCESS_KEY_ID", ""),
            ("R2_SECRET_ACCESS_KEY", ""),
            ("R2_BUCKET", ""),
            ("R2_ENDPOINT", ""),
            ("R2_PUBLIC_URL", ""),
            ("RESEND_API_KEY", ""),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("STRIPE_SECRET_KEY", ""),
            ("STRIPE_WEBHOOK_SECRET", ""),
            ("TURNSTILE_SECRET_KEY", "test-turnstile-secret"),
            ("TURNSTILE_SITE_KEY", "test-turnstile-site-key"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
