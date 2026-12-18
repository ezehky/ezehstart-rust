use laravel::prelude::*;

use crate::models::User;

/// Where a signed-in account lands: its own workspace, decided by its type.
#[laravel::auth::page(home)]
pub async fn show(Authenticated(user): Authenticated<User>) -> Redirect {
    Redirect::to(user.user_type.dashboard_path())
}
