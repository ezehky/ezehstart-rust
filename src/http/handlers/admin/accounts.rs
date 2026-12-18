//! The single-account view and edit, shared by the member and administrator listings. Each
//! listing routes these under its own gate; the account's type must match the listing.

use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::passwords;
use crate::models::{ActivityAction, ActivityLog, User, UserStatus, UserType};

#[laravel::input]
#[validate(authenticated)]
pub struct EditAccount {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email, ignore = route))]
    email: String,
    #[validate(max_length(20))]
    phone_number: Option<String>,
    #[serde(default)]
    active: bool,
    #[validate(password)]
    password: Option<Password>,
}

pub async fn page(user: User, kind: UserType) -> laravel::Result<Page> {
    ensure_listed(&user, kind)?;

    let profile = user.profile().first().await?;
    let roles = user.roles().get().await?;
    let activity = user
        .activity_logs()
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .limit(12)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/accounts/Show",
        props! { account => user, profile, roles, activity },
    ))
}

pub async fn save(admin: User, mut user: User, kind: UserType, request: Request) -> laravel::Result<Redirect> {
    ensure_listed(&user, kind)?;

    let form = request.validate::<EditAccount>().await?;

    // Neither deletion state is one an active/suspended switch can express...
    let status = match (user.status.in_deletion_flow(), form.active) {
        (true, _) => user.status,
        (false, true) => UserStatus::Active,
        (false, false) => UserStatus::Suspended,
    };

    if user.id == admin.id && status == UserStatus::Suspended {
        invalid!(active => "You can't suspend your own account.");
    }

    let original = snapshot(&user);

    update!(user {
        name: &form.name,
        email: &form.email,
        phone_number: form.phone_number.clone(),
        status,
    })
    .await?;

    if let Some(password) = &form.password {
        passwords::remember_current(&user).await?;
        update!(user { password }).await?;
    }

    let mut changes = snapshot(&user);
    changes["password_changed"] = json!(form.password.is_some());

    ActivityLog::entry(ActivityAction::UserUpdate, format!("Updated {}'s account.", user.name))
        .by(&admin)
        .on("user", user.id)
        .changes(original, changes)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Account saved."))
}

/// An anonymized row, or one of the other type, isn't on this listing...
fn ensure_listed(user: &User, kind: UserType) -> laravel::Result<()> {
    laravel::abort_unless(user.user_type == kind && user.deleted_at.is_none(), 404)
}

fn snapshot(user: &User) -> serde_json::Value {
    json!({
        "name": user.name,
        "email": user.email,
        "phone_number": user.phone_number,
        "status": user.status,
    })
}

/// A trimmed search term, or `None` for a blank box.
pub fn search_term(search: Option<&str>) -> Option<&str> {
    search.map(str::trim).filter(|search| !search.is_empty())
}

pub fn status_label(status: UserStatus) -> &'static str {
    match status {
        UserStatus::Active => "Active",
        UserStatus::Suspended => "Suspended",
        UserStatus::PendingDeletion => "Deletion scheduled",
        UserStatus::Deleted => "Deleted",
    }
}
