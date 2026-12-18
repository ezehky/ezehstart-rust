use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::ValidateSignature;
use laravel::prelude::*;

use crate::http::handlers::{account, admin, auth, dashboard, impersonation, member, welcome};
use crate::http::middleware::{gate, not_impersonating, workspace};
use crate::models::{GateAccess, UserType};

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::session::create);
        route.post("/login", auth::session::store);
        route.get("/register", auth::registration::create);
        route.post("/register", auth::registration::store);
        route.get("/forgot-password", auth::password_reset::create);
        route.post("/forgot-password", auth::password_reset::store);
        route.get("/reset-password", auth::password_reset::edit);
        route.post("/reset-password", auth::password_reset::update);
        route.get("/two-factor-challenge", auth::two_factor_challenge::create);
        route.post("/two-factor-challenge", auth::two_factor_challenge::store);
    });

    // Outside every group: the link has to work straight from the email, signed in or not...
    route
        .get("/account/restore/{user}", account::deletion_link::show)
        .middleware(ValidateSignature);

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::session::destroy);
        route.delete("/impersonation", impersonation::destroy);
        route.get("/dashboard", dashboard::show);
        route.get("/email/verify", auth::email_verification::show);
        route.post("/email/verify", auth::email_verification::store);
        route.post("/email/verification-code", auth::verification_code::store);
    });

    route
        .prefix("/app")
        .middleware((Authenticate, workspace(UserType::User)))
        .group(|route| {
            route.get("/", member::dashboard::show);
            account_routes(route);

            route.middleware(not_impersonating).group(|route| {
                route.get("/delete-account", account::deletion::edit);
                route.post("/delete-account", account::deletion::store);
                route.delete("/delete-account", account::deletion::destroy);
            });
        });

    route
        .prefix("/app-splash")
        .middleware((Authenticate, workspace(UserType::Admin)))
        .group(admin_routes);

    route.fallback(async || laravel::abort(404));
}

/// The same account screens in both workspaces; the session decides whose account it is.
fn account_routes(route: &mut Router) {
    route.get("/profile", account::profile::edit);

    route.middleware(not_impersonating).group(|route| {
        route.put("/profile", account::profile::update);
        route.get("/security", account::password::edit);
        route.put("/security/password", account::password::update);
        route.delete("/security/other-sessions", account::other_sessions::destroy);
        route.post("/security/two-factor", account::two_factor::store);
        route.put("/security/two-factor", account::two_factor::update);
        route.delete("/security/two-factor", account::two_factor::destroy);
        route.post("/security/recovery-codes", account::recovery_codes::store);
    });
}

fn admin_routes(route: &mut Router) {
    use GateAccess::{Create, Full, Modify, View};

    route
        .get("/", admin::dashboard::show)
        .middleware(gate("dashboard", View));
    account_routes(route);

    route
        .get("/members", admin::members::index)
        .middleware(gate("users.members", View));
    route
        .get("/members/export", admin::members::export)
        .middleware(gate("users.members", View));
    route
        .get("/members/{user}", admin::members::show)
        .middleware(gate("users.members", View));
    route
        .put("/members/{user}", admin::members::update)
        .middleware(gate("users.members", Modify));
    route
        .post("/members/{user}/impersonation", admin::impersonations::store)
        .middleware(gate("users.members", Full));

    route
        .get("/admins", admin::admins::index)
        .middleware(gate("users.admins", View));
    route
        .get("/admins/export", admin::admins::export)
        .middleware(gate("users.admins", View));
    route
        .get("/admins/{user}", admin::admins::show)
        .middleware(gate("users.admins", View));
    route
        .put("/admins/{user}", admin::admins::update)
        .middleware(gate("users.admins", Modify));
    route
        .put("/admins/{user}/roles", admin::admin_roles::update)
        .middleware(gate("users.admins", Modify));

    route
        .get("/roles", admin::roles::index)
        .middleware(gate("users.roles", View));
    route
        .get("/roles/create", admin::roles::create)
        .middleware(gate("users.roles", Create));
    route
        .post("/roles", admin::roles::store)
        .middleware(gate("users.roles", Create));
    route
        .get("/roles/{role}/edit", admin::roles::edit)
        .middleware(gate("users.roles", Modify));
    route
        .put("/roles/{role}", admin::roles::update)
        .middleware(gate("users.roles", Modify));
    route
        .delete("/roles/{role}", admin::roles::destroy)
        .middleware(gate("users.roles", Full));

    route
        .get("/activity", admin::activity::index)
        .middleware(gate("users.activity", View));
    route
        .get("/activity/export", admin::activity::export)
        .middleware(gate("users.activity", View));

    route.put("/tables/{table}/columns", admin::table_columns::update);

    route
        .get("/deleted-accounts", admin::deleted_accounts::index)
        .middleware(gate("users.deleted", View));
    route
        .put("/deleted-accounts/{user}", admin::deleted_accounts::update)
        .middleware(gate("users.deleted", Modify));
    route
        .delete("/deleted-accounts/{user}", admin::deleted_accounts::destroy)
        .middleware(gate("users.deleted", Full));

    route
        .get("/settings", admin::site_settings::edit)
        .middleware(gate("config.site", View));
    route
        .put("/settings", admin::site_settings::update)
        .middleware(gate("config.site", Modify));
}
