use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::account_deletion;
use crate::models::User;

/// The cancel link from a deletion email. Signed rather than behind the sign-in, so it works
/// straight from the inbox, including for somebody signed in as another account.
pub async fn show(auth: Auth<User>, mut user: User, request: Request) -> laravel::Result<Redirect> {
    // A link used twice, or after an administrator already put the account back, has nothing to undo...
    laravel::abort_unless(account_deletion::is_pending(&user), 404)?;

    account_deletion::cancel(&mut user, &request, false).await?;

    let message = "Welcome back. Your account is no longer scheduled for deletion.";
    let signed_in_as_them = auth.id().await? == Some(user.id);

    Ok(match signed_in_as_them {
        true => Redirect::to(user.user_type.dashboard_path()).with("status", message),
        false => Redirect::to("/login").with("status", message),
    })
}
