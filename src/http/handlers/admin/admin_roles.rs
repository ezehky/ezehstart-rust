use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::models::{ActivityAction, ActivityLog, Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct AssignRoles {
    #[serde(default)]
    #[validate(bail, max_items(50), each(exists(Role::id)))]
    role_ids: Vec<u64>,
}

/// Which roles an administrator holds. Two guards keep the workspace from locking itself out:
/// nobody revokes their own protected role, and a protected role never loses its last holder.
pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<AssignRoles>().await?;

    laravel::abort_unless(user.is_admin(), 404)?;

    let held = user.roles().get().await?;

    for role in held
        .iter()
        .filter(|role| role.is_protected && !form.role_ids.contains(&role.id))
    {
        if user.id == admin.id {
            invalid!(role_ids => format!("You can't remove your own {} role.", role.name));
        }

        if role.users().count().await? <= 1 {
            invalid!(role_ids => format!("{} is the last holder of the {} role.", user.name, role.name));
        }
    }

    let original: Vec<u64> = held.iter().map(|role| role.id).collect();

    user.roles().sync(&form.role_ids).await?;

    ActivityLog::entry(ActivityAction::UserUpdate, format!("Changed {}'s roles.", user.name))
        .by(&admin)
        .on("user", user.id)
        .changes(json!({ "role_ids": original }), json!({ "role_ids": form.role_ids }))
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Roles saved."))
}
