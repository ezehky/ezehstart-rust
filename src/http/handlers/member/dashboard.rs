use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ActivityLog, User};

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let profile = user.profile().first().await?;
    let completion = profile_completion(
        &user,
        profile.as_ref().and_then(|profile| profile.gender.as_deref()),
        profile.as_ref().and_then(|profile| profile.bio.as_deref()),
    );

    // Prompts the account still owes, each gone once it is satisfied.
    let mut next_steps = Vec::new();
    if !user.has_verified_email() {
        next_steps.push(json!({
            "key": "verify-email",
            "label": "Verify your email address",
            "description": format!("We sent a code to {}. Confirm it to secure your account.", user.email),
            "href": "/email/verify",
            "cta": "Verify",
        }));
    }
    if !user.has_password() {
        next_steps.push(json!({
            "key": "set-password",
            "label": "Set a password",
            "description": "You sign in without one now. A password gives you another way in, and lets you sign out other devices.",
            "href": "/app/security",
            "cta": "Set password",
        }));
    }
    if completion < 100 {
        next_steps.push(json!({
            "key": "complete-profile",
            "label": "Finish your profile",
            "description": "Add a photo, a phone number, and a few words about yourself.",
            "href": "/app/profile",
            "cta": "Complete",
        }));
    }

    let recent_activity = ActivityLog::query()
        .filter(ActivityLog::user_id.eq(user.id))
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .limit(6)
        .get()
        .await?;

    Ok(inertia::render(
        "member/Dashboard",
        props! {
            overview => json!({
                "completion": completion,
                "verified": user.has_verified_email(),
                "email": user.email,
                "memberSince": user.created_at,
                "timezone": user.timezone.as_deref().unwrap_or("UTC"),
            }),
            nextSteps => next_steps,
            recentActivity => recent_activity,
        },
    ))
}

/// The share of the optional details filled in, as a whole percentage.
fn profile_completion(user: &User, gender: Option<&str>, bio: Option<&str>) -> u8 {
    let filled = |value: Option<&str>| value.is_some_and(|value| !value.trim().is_empty());
    let fields = [
        filled(user.avatar.as_deref()),
        filled(user.phone_number.as_deref()),
        filled(gender),
        filled(bio),
    ];

    (fields.iter().filter(|done| **done).count() * 100 / fields.len()) as u8
}
