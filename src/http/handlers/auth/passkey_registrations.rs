use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::db;
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{passkeys, policies};
use crate::http::handlers::auth::{email_verification, registration};
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(anyone)]
pub struct PasskeySignup {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[serde(default)]
    #[validate(accepted.message("Please accept our policies to create an account."))]
    agreed_to_terms: bool,
    #[validate(required, max_length(16384))]
    credential: String,
}

/// Open an account with the key the device just made, and no password. The details are checked
/// again rather than trusted from the challenge step: the address could have been taken since.
/// The address is still unproven, so the welcome code goes out as for any sign-up.
pub async fn store(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let config = ensure_open().await?;
    let form = request.validate::<PasskeySignup>().await?;

    let Some(key) = passkeys::finish_signup(&session, &form.email, &form.credential).await? else {
        invalid!(passkey => "Your device couldn't create the passkey. Please try again.");
    };

    let consented = policies::requiring_consent().await?;
    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &form.name,
            email: &form.email,
        })
        .await?;

        passkeys::keep(&user, key).await?;
        policies::accept(&user, &consented, &request).await?;

        Ok(user)
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    auth.login(&user).await?;

    ActivityLog::entry(ActivityAction::Register, "Created an account with a passkey.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(match registration::send_welcome(&user, &config).await? {
        Some(_) => redirect!(email_verification::show),
        None => redirect!(dashboard::show),
    })
}

/// Both switches: registration open, and passkeys on.
pub async fn ensure_open() -> laravel::Result<SiteConfig> {
    let config = SiteConfig::load().await?;
    laravel::abort_unless(config.security.registration && config.security.passkeys, 404)?;

    Ok(config)
}
