use laravel::hash::{self, Password};
use laravel::model::{create, update};
use laravel::validation::invalid;

use crate::actions::notifications;
use crate::models::{PasswordHistory, SiteConfig, User};

/// Refuse a password this account is using now or has used within the configured depth.
pub async fn ensure_unused(user: &User, password: &Password) -> laravel::Result<()> {
    let depth = SiteConfig::load().await?.security.password_history;

    if depth == 0 {
        return Ok(());
    }

    if let Some(current) = &user.password
        && hash::check(password, current).await
    {
        invalid!(password => "Choose a password you haven't used before.");
    }

    let previous = user
        .password_histories()
        .order_by(PasswordHistory::created_at.desc())
        .order_by(PasswordHistory::id.desc())
        .limit(u64::from(depth))
        .get()
        .await?;

    for entry in previous {
        if hash::check(password, &entry.password).await {
            invalid!(password => "Choose a password you haven't used before.");
        }
    }

    Ok(())
}

/// Keep the hash being replaced, then prune what falls outside the configured depth.
pub async fn remember_current(user: &User) -> laravel::Result<()> {
    let depth = SiteConfig::load().await?.security.password_history;
    let Some(current) = &user.password else {
        return Ok(());
    };

    create!(PasswordHistory {
        user_id: user.id,
        password: current.clone()
    })
    .await?;

    let stale = user
        .password_histories()
        .order_by(PasswordHistory::created_at.desc())
        .order_by(PasswordHistory::id.desc())
        .offset(u64::from(depth))
        .pluck(PasswordHistory::id)
        .await?;

    PasswordHistory::query()
        .filter(PasswordHistory::id.is_in(stale))
        .delete()
        .await?;

    Ok(())
}

/// Set a new password for an account that is not the one signed in (a reset by code).
pub async fn reset(user: &mut User, password: &Password) -> laravel::Result<()> {
    ensure_unused(user, password).await?;
    remember_current(user).await?;

    update!(user { password }).await?;
    notifications::security_alert(user, "Your password was reset with an emailed code.").await;

    Ok(())
}
