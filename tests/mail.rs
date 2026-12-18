use app::mail::{
    AccountDeletionCancelled, AccountDeletionReminder, AccountDeletionScheduled, InactivityReminder,
    UnverifiedAccountWarning,
};
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_account_lifecycle_emails_render(_app: Application) -> laravel::Result<()> {
    let app_name = || "Ezeh Start".to_owned();
    let name = || "Jane".to_owned();
    let url = || "https://example.test/link".to_owned();

    mail::render(AccountDeletionScheduled {
        app_name: app_name(),
        name: name(),
        date: "January 17, 2027".to_owned(),
        cancel_url: url(),
    })?;
    mail::render(AccountDeletionReminder {
        app_name: app_name(),
        name: name(),
        lead: "tomorrow".to_owned(),
        date: "January 17, 2027".to_owned(),
        cancel_url: url(),
    })?;
    mail::render(AccountDeletionCancelled {
        app_name: app_name(),
        name: name(),
    })?;
    mail::render(UnverifiedAccountWarning {
        app_name: app_name(),
        name: name(),
        days: 1,
        url: url(),
    })?;
    mail::render(InactivityReminder {
        app_name: app_name(),
        name: name(),
        days_away: 31,
        url: url(),
    })?;

    Ok(())
}
