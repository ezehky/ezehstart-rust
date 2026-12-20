use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::account_deletion;
use crate::actions::reauthentication::{self, Purpose};
use crate::models::{SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmDeletion {
    password: Option<Password>,
    #[validate(digits(6))]
    email_code: Option<String>,
    #[validate(required, one_of(["DELETE"]))]
    confirmation: String,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let config = ensure_enabled().await?;

    Ok(inertia::render(
        "account/DeleteAccount",
        props! {
            pending => account_deletion::is_pending(&user),
            hasPassword => user.has_password(),
            scheduledAt => user.deletion_scheduled_at,
            daysRemaining => account_deletion::days_remaining(&user),
            graceDays => config.accounts.deletion_days(),
        },
    ))
}

pub async fn store(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    ensure_enabled().await?;
    let form = request.validate::<ConfirmDeletion>().await?;
    reauthentication::confirm(
        &user,
        form.password.as_ref(),
        form.email_code.as_deref(),
        Purpose::DeleteAccount,
        "password",
    )
    .await?;

    laravel::abort_if(account_deletion::is_pending(&user), 409)?;

    let scheduled_at = account_deletion::schedule(&mut user, &request).await?;

    Ok(Redirect::back().with(
        "status",
        format!(
            "Your account is scheduled for deletion on {}. You can cancel any time before then.",
            account_deletion::format_date(scheduled_at)
        ),
    ))
}

pub async fn destroy(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(account_deletion::is_pending(&user), 404)?;

    account_deletion::cancel(&mut user, &request, true).await?;

    Ok(Redirect::back().with("status", "Your account is no longer scheduled for deletion."))
}

/// Switching deletion off closes the route, not just the link to it...
async fn ensure_enabled() -> laravel::Result<SiteConfig> {
    let config = SiteConfig::load().await?;

    laravel::abort_unless(config.accounts.deletion, 404)?;

    Ok(config)
}
