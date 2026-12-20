use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::{LimitUploads, PreventRequestForgery, Timeout, ValidateSignature};
use laravel::prelude::*;

use crate::http::handlers::{account, admin, auth, dashboard, impersonation, library, member, payments, site};
use crate::http::middleware::{gate, not_impersonating, workspace};
use crate::models::{GateAccess, PolicyType, UserType};

pub fn routes(route: &mut Router) {
    route.get("/", site::home::show);
    route.get("/robots.txt", site::robots::show);
    route.get("/sitemap.xml", site::sitemap::show);
    route.get("/blog", site::blog::index);
    route.get("/careers", site::careers::show);
    route.get("/contact", site::contact::show);
    route.post("/contact", site::enquiries::store);
    // Ahead of the post route, or "feed" would be looked up as a slug...
    route.get("/blog/feed", site::blog::feed);
    route.get("/blog/{post:slug}", site::blog::show);
    route.post("/newsletter", site::newsletter_subscriptions::store);
    // Signed, and outside every group so it works straight from the inbox...
    route
        .get("/newsletter/unsubscribe/{email}", site::newsletter_unsubscribe::show)
        .middleware(ValidateSignature);
    // One-click unsubscribe: the mail client posts without a CSRF token.
    route
        .post("/newsletter/unsubscribe/{email}", site::newsletter_unsubscribe::store)
        .middleware(ValidateSignature)
        .without_middleware::<PreventRequestForgery>();

    // One page per policy type, at its own slug...
    for policy_type in PolicyType::ALL {
        route.get(
            &policy_type.path(),
            async move |version: Query<site::legal::Version>| site::legal::show(policy_type, version).await,
        );
    }

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::session::create);
        route.post("/login", auth::session::store);
        route.get("/login/code", auth::code_sign_in::create);
        route.post("/login/code", auth::code_sign_in::store);
        route.put("/login/code", auth::code_sign_in::update);
        route.delete("/login/code", auth::code_sign_in::destroy);
        route.post("/login/code/resend", auth::code_sign_in_codes::store);
        route.post("/login/code/verify", auth::code_sign_in_verifications::store);
        route.get("/register", auth::registration::create);
        route.post("/register", auth::registration::store);
        route.post("/register/passkey-challenges", auth::passkey_signup_challenges::store);
        route.post("/register/passkey", auth::passkey_registrations::store);
        route.get("/forgot-password", auth::password_reset::create);
        route.post("/forgot-password", auth::password_reset::store);
        route.get("/reset-password", auth::password_reset::edit);
        route.post("/reset-password", auth::password_reset::update);
        route.get("/two-factor-challenge", auth::two_factor_challenge::create);
        route.post("/two-factor-challenge", auth::two_factor_challenge::store);
        route.post("/passkey-challenges", auth::passkey_challenges::store);
        route.post("/passkey-session", auth::passkey_session::store);
    });

    // The vendor sends the customer back here; the session may have lapsed during a long checkout...
    route.get("/payments/{vendor}/callback/{reference}", payments::callbacks::show);
    // Signed by the vendor rather than carrying a CSRF token...
    route
        .post("/webhooks/payments/{vendor}", payments::webhooks::store)
        .without_middleware::<PreventRequestForgery>();

    // Outside the guest group: signed in, the same round trip connects a provider instead...
    route.get("/auth/{provider}/redirect", auth::social_redirects::show);
    route.get("/auth/{provider}/callback", auth::social_callbacks::show);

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
            route.get("/images", library::images::index);
            route.get("/videos", library::videos::index);
            route.get("/transactions", member::transactions::index);
            route.get("/transactions/export", member::transactions::export);
            route.get("/subscriptions", member::subscriptions::index);
            route.get("/notification-preferences", account::notification_preferences::edit);
            account_routes(route);

            route.middleware(not_impersonating).group(|route| {
                route
                    .post("/images", library::images::store)
                    .middleware((LimitUploads::megabytes(210), Timeout::after(2.minutes())));
                route.put("/images/{image}", library::images::update);
                route.put("/images/{image}/crop", library::image_crops::update);
                route.delete("/images", library::images::destroy);
                route.post("/image-moves", library::image_moves::store);
                route.post("/image-folders", library::image_folders::store);
                route.put("/image-folders/{image_folder}", library::image_folders::update);
                route.delete("/image-folders/{image_folder}", library::image_folders::destroy);
                route.post("/videos", library::videos::store);
                route.put("/videos/{video}", library::videos::update);
                route.delete("/videos", library::videos::destroy);
                route.post("/video-moves", library::video_moves::store);
                route.post("/video-folders", library::video_folders::store);
                route.put("/video-folders/{video_folder}", library::video_folders::update);
                route.delete("/video-folders/{video_folder}", library::video_folders::destroy);
                route.post("/consents", account::consents::store);
                // An impersonating admin never pays from somebody else's account...
                route.post("/deposits", member::deposits::store);
                route.post("/subscription-checkouts", member::subscription_checkouts::store);
                route.post("/subscription-trials", member::subscription_trials::store);
                route.post("/subscription/cancellation", member::subscription_cancellations::store);
                route.delete(
                    "/subscription/cancellation",
                    member::subscription_cancellations::destroy,
                );
                route.put("/notification-preferences", account::notification_preferences::update);
                route.delete(
                    "/security/connected-accounts/{provider}",
                    account::connected_accounts::destroy,
                );
                // A support session looks at what a member sees; it never walks off with a copy...
                route.get("/data-export", account::data_export::show);
                route.get("/data-export/file", account::data_export_file::show);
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
        route.post("/security/confirmation-codes", account::confirmation_codes::store);
        route.delete("/security/other-sessions", account::other_sessions::destroy);
        route.post("/security/two-factor", account::two_factor::store);
        route.put("/security/two-factor", account::two_factor::update);
        route.delete("/security/two-factor", account::two_factor::destroy);
        route.post("/security/recovery-codes", account::recovery_codes::store);
        route.post("/security/passkey-challenges", account::passkey_challenges::store);
        route.post("/security/passkeys", account::passkeys::store);
        route.delete("/security/passkeys/{passkey}", account::passkeys::destroy);
        route.put("/currency", account::currency::update);
        route.put("/notifications", account::notifications::update);
        route.delete("/notifications", account::notifications::destroy);
        route.post("/notifications/{notification}/read", account::notification_reads::store);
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
        .get("/members/{user}/images", admin::member_images::index)
        .middleware((gate("users.members", View), gate(library::IMAGE_GATE, View)));
    route
        .get("/members/{user}/videos", admin::member_videos::index)
        .middleware((gate("users.members", View), gate(library::VIDEO_GATE, View)));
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
        .get("/policies", admin::policies::index)
        .middleware(gate("static.policies", View));
    route
        .get("/policies/create", admin::policies::create)
        .middleware(gate("static.policies", Create));
    route
        .post("/policies", admin::policies::store)
        .middleware(gate("static.policies", Create));
    route
        .get("/policies/{policy}/preview", admin::policy_previews::show)
        .middleware(gate("static.policies", View));
    route
        .get("/policies/{policy}/edit", admin::policies::edit)
        .middleware(gate("static.policies", Modify));
    route
        .put("/policies/{policy}", admin::policies::update)
        .middleware(gate("static.policies", Modify));
    route
        .post("/policies/{policy}/publication", admin::policy_publications::store)
        .middleware(gate("static.policies", Modify));

    route
        .get("/faqs", admin::faqs::index)
        .middleware(gate("static.faqs", View));
    route
        .post("/faqs", admin::faqs::store)
        .middleware(gate("static.faqs", Create));
    route
        .post("/faqs/import", admin::faq_imports::store)
        .middleware(gate("static.faqs", Create));
    route
        .put("/faqs/order", admin::faq_order::update)
        .middleware(gate("static.faqs", Modify));
    route
        .put("/faqs/{faq}", admin::faqs::update)
        .middleware(gate("static.faqs", Modify));
    route
        .delete("/faqs/{faq}", admin::faqs::destroy)
        .middleware(gate("static.faqs", Full));

    route
        .get("/enquiries", admin::enquiries::index)
        .middleware(gate("website.enquiries", View));
    route
        .get("/enquiries/export", admin::enquiries::export)
        .middleware(gate("website.enquiries", View));
    route
        .delete("/enquiries/selection", admin::enquiry_selections::destroy)
        .middleware(gate("website.enquiries", Full));
    route
        .get("/enquiries/{enquiry}", admin::enquiries::show)
        .middleware(gate("website.enquiries", View));
    route
        .get("/enquiries/{enquiry}/cv", admin::enquiry_cvs::show)
        .middleware(gate("website.enquiries", View));
    route
        .put("/enquiries/{enquiry}", admin::enquiries::update)
        .middleware(gate("website.enquiries", Modify));
    route
        .delete("/enquiries/{enquiry}", admin::enquiries::destroy)
        .middleware(gate("website.enquiries", Full));

    route
        .get("/careers", admin::careers::index)
        .middleware(gate("website.careers", View));
    route
        .post("/careers", admin::careers::store)
        .middleware(gate("website.careers", Create));
    route
        .put("/careers/order", admin::career_order::update)
        .middleware(gate("website.careers", Modify));
    route
        .put("/careers/{career_opening}", admin::careers::update)
        .middleware(gate("website.careers", Modify));
    route
        .delete("/careers/{career_opening}", admin::careers::destroy)
        .middleware(gate("website.careers", Full));

    route
        .get("/images", library::images::index)
        .middleware(gate(library::IMAGE_GATE, View));
    route.post("/images", library::images::store).middleware((
        gate(library::IMAGE_GATE, Create),
        LimitUploads::megabytes(210),
        Timeout::after(2.minutes()),
    ));
    route
        .put("/images/{image}", library::images::update)
        .middleware(gate(library::IMAGE_GATE, Modify));
    route
        .put("/images/{image}/crop", library::image_crops::update)
        .middleware(gate(library::IMAGE_GATE, Modify));
    route
        .delete("/images", library::images::destroy)
        .middleware(gate(library::IMAGE_GATE, Full));
    route
        .post("/image-moves", library::image_moves::store)
        .middleware(gate(library::IMAGE_GATE, Modify));
    route
        .post("/image-folders", library::image_folders::store)
        .middleware(gate(library::IMAGE_GATE, Create));
    route
        .put("/image-folders/{image_folder}", library::image_folders::update)
        .middleware(gate(library::IMAGE_GATE, Modify));
    route
        .delete("/image-folders/{image_folder}", library::image_folders::destroy)
        .middleware(gate(library::IMAGE_GATE, Full));

    route
        .get("/videos", library::videos::index)
        .middleware(gate(library::VIDEO_GATE, View));
    route
        .post("/videos", library::videos::store)
        .middleware(gate(library::VIDEO_GATE, Create));
    route
        .put("/videos/{video}", library::videos::update)
        .middleware(gate(library::VIDEO_GATE, Modify));
    route
        .delete("/videos", library::videos::destroy)
        .middleware(gate(library::VIDEO_GATE, Full));
    route
        .post("/video-moves", library::video_moves::store)
        .middleware(gate(library::VIDEO_GATE, Modify));
    route
        .post("/video-folders", library::video_folders::store)
        .middleware(gate(library::VIDEO_GATE, Create));
    route
        .put("/video-folders/{video_folder}", library::video_folders::update)
        .middleware(gate(library::VIDEO_GATE, Modify));
    route
        .delete("/video-folders/{video_folder}", library::video_folders::destroy)
        .middleware(gate(library::VIDEO_GATE, Full));

    route
        .get("/posts", admin::posts::index)
        .middleware(gate("content.blogs", View));
    route
        .get("/posts/export", admin::posts::export)
        .middleware(gate("content.blogs", View));
    route
        .get("/posts/create", admin::posts::create)
        .middleware(gate("content.blogs", Create));
    route
        .post("/posts", admin::posts::store)
        .middleware(gate("content.blogs", Create));
    route
        .get("/posts/{post}/preview", admin::post_previews::show)
        .middleware(gate("content.blogs", View));
    route
        .get("/posts/{post}/edit", admin::posts::edit)
        .middleware(gate("content.blogs", Modify));
    route
        .put("/posts/{post}", admin::posts::update)
        .middleware(gate("content.blogs", Modify));
    route
        .delete("/posts/{post}", admin::posts::destroy)
        .middleware(gate("content.blogs", Full));
    route
        .get("/image-choices", library::image_choices::index)
        .middleware(gate("content.blogs", Modify));
    route
        .get("/video-choices", library::video_choices::index)
        .middleware(gate("content.blogs", Modify));

    route
        .get("/categories", admin::categories::index)
        .middleware(gate("content.categories", View));
    route
        .post("/categories", admin::categories::store)
        .middleware(gate("content.categories", Create));
    route
        .post("/categories/import", admin::category_imports::store)
        .middleware(gate("content.categories", Create));
    route
        .post("/category-batches", admin::category_batches::store)
        .middleware(gate("content.categories", Create));
    route
        .put("/categories/{category}", admin::categories::update)
        .middleware(gate("content.categories", Modify));
    route
        .delete("/categories/{category}", admin::categories::destroy)
        .middleware(gate("content.categories", Full));

    route
        .get("/tags", admin::tags::index)
        .middleware(gate("content.tags", View));
    route
        .post("/tags", admin::tags::store)
        .middleware(gate("content.tags", Create));
    route
        .post("/tags/import", admin::tag_imports::store)
        .middleware(gate("content.tags", Create));
    route
        .put("/tags/{tag}", admin::tags::update)
        .middleware(gate("content.tags", Modify));
    route
        .delete("/tags/{tag}", admin::tags::destroy)
        .middleware(gate("content.tags", Full));

    route
        .get("/contact-locations", admin::contact_locations::edit)
        .middleware(gate("config.site", View));
    route
        .put("/contact-locations", admin::contact_locations::update)
        .middleware(gate("config.site", Modify));

    route
        .get("/file-storage", admin::file_storage::edit)
        .middleware(gate("config.file-storage", View));
    route
        .put("/file-storage", admin::file_storage::update)
        .middleware(gate("config.file-storage", Modify));
    route
        .post("/storage-syncs", admin::storage_syncs::store)
        .middleware((gate("config.file-storage", Modify), Timeout::after(2.minutes())));

    route
        .get("/transactions", admin::transactions::index)
        .middleware(gate("finance.transactions", View));
    route
        .get("/transactions/export", admin::transactions::export)
        .middleware(gate("finance.transactions", View));
    route
        .post(
            "/transactions/{transaction}/settlement",
            admin::transaction_settlements::store,
        )
        .middleware(gate("finance.transactions", Modify));
    route
        .post("/transaction-adjustments", admin::transaction_adjustments::store)
        .middleware(gate("finance.transactions", Create));
    route
        .post("/transactions/{transaction}/refunds", admin::refunds::store)
        .middleware(gate("finance.transactions", Create));

    route
        .get("/payments", admin::payments::index)
        .middleware(gate("finance.payments", View));
    route
        .get("/payment-traces", admin::payment_traces::index)
        .middleware(gate("finance.payments", View));
    route
        .put("/payment-fees/{vendor}", admin::payment_fees::update)
        .middleware(gate("finance.payments", Modify));
    route
        .post(
            "/payment-webhooks/{payment_webhook}/retries",
            admin::webhook_retries::store,
        )
        .middleware(gate("finance.payments", Modify));

    route
        .get("/subscription-plans", admin::subscription_plans::index)
        .middleware(gate("finance.subscriptions", View));
    route
        .post("/subscription-plans", admin::subscription_plans::store)
        .middleware(gate("finance.subscriptions", Create));
    route
        .put(
            "/subscription-plans/{subscription_plan}",
            admin::subscription_plans::update,
        )
        .middleware(gate("finance.subscriptions", Modify));
    route
        .delete(
            "/subscription-plans/{subscription_plan}",
            admin::subscription_plans::destroy,
        )
        .middleware(gate("finance.subscriptions", Full));
    route
        .get("/subscriptions", admin::subscriptions::index)
        .middleware(gate("finance.subscriptions", View));
    route
        .get("/subscriptions/export", admin::subscriptions::export)
        .middleware(gate("finance.subscriptions", View));
    route
        .post(
            "/subscriptions/{subscription}/refresh",
            admin::subscription_refreshes::store,
        )
        .middleware(gate("finance.subscriptions", Modify));
    route
        .post(
            "/subscriptions/{subscription}/cancellation",
            admin::subscription_cancellations::store,
        )
        .middleware(gate("finance.subscriptions", Modify));
    route
        .delete(
            "/subscriptions/{subscription}/cancellation",
            admin::subscription_cancellations::destroy,
        )
        .middleware(gate("finance.subscriptions", Modify));

    route
        .get("/subaccounts", admin::subaccounts::index)
        .middleware(gate("finance.subaccounts", View));
    route
        .get("/subaccounts/banks", admin::subaccount_banks::index)
        .middleware(gate("finance.subaccounts", Create));
    route
        .post("/subaccounts", admin::subaccounts::store)
        .middleware(gate("finance.subaccounts", Create));
    route
        .put("/subaccounts/{payment_subaccount}", admin::subaccounts::update)
        .middleware(gate("finance.subaccounts", Modify));
    route
        .delete("/subaccounts/{payment_subaccount}", admin::subaccounts::destroy)
        .middleware(gate("finance.subaccounts", Full));

    route
        .get("/currencies", admin::currencies::index)
        .middleware(gate("config.currencies", View));
    route
        .post("/currencies", admin::currencies::store)
        .middleware(gate("config.currencies", Create));
    route
        .put("/currencies/{currency}", admin::currencies::update)
        .middleware(gate("config.currencies", Modify));
    route
        .delete("/currencies/{currency}", admin::currencies::destroy)
        .middleware(gate("config.currencies", Full));
    // Rebasing every rate reinterprets the whole ledger, so it needs full access...
    route
        .put("/default-currency", admin::default_currency::update)
        .middleware(gate("config.currencies", Full));

    route
        .get("/email-senders", admin::email_senders::edit)
        .middleware(gate("config.email-settings", View));
    route
        .put("/email-senders", admin::email_senders::update)
        .middleware(gate("config.email-settings", Modify));
    route
        .get("/email-delivery", admin::email_delivery::edit)
        .middleware(gate("config.email-settings", View));
    // Full access: this decides whether the site's mail reaches anybody at all.
    route
        .put("/email-delivery", admin::email_delivery::update)
        .middleware(gate("config.email-settings", Full));
    route
        .post("/delivery-tests", admin::delivery_tests::store)
        .middleware(gate("config.email-settings", Modify));

    route
        .get("/newsletter", admin::newsletter::index)
        .middleware(gate("users.newsletter", View));
    route
        .get("/newsletter/export", admin::newsletter::export)
        .middleware(gate("users.newsletter", View));
    route
        .post(
            "/newsletter/{newsletter_subscriber}/membership",
            admin::newsletter_memberships::store,
        )
        .middleware(gate("users.newsletter", Modify));
    route
        .delete(
            "/newsletter/{newsletter_subscriber}/membership",
            admin::newsletter_memberships::destroy,
        )
        .middleware(gate("users.newsletter", Modify));

    route
        .get("/announcements", admin::announcements::index)
        .middleware(gate("content.announcements", View));
    route
        .post("/announcements", admin::announcements::store)
        .middleware(gate("content.announcements", Create));
    route
        .put("/announcements/{announcement}", admin::announcements::update)
        .middleware(gate("content.announcements", Modify));
    route
        .delete("/announcements/{announcement}", admin::announcements::destroy)
        .middleware(gate("content.announcements", Full));

    route
        .get("/campaigns", admin::email_campaigns::index)
        .middleware(gate("marketing.campaigns", View));
    route
        .get("/campaigns/create", admin::email_campaigns::create)
        .middleware(gate("marketing.campaigns", Create));
    route
        .post("/campaigns", admin::email_campaigns::store)
        .middleware(gate("marketing.campaigns", Create));
    route
        .delete("/campaigns/selection", admin::email_campaign_selections::destroy)
        .middleware(gate("marketing.campaigns", Full));
    route
        .get("/campaigns/{email_campaign}", admin::email_campaigns::show)
        .middleware(gate("marketing.campaigns", View));
    route
        .get("/campaigns/{email_campaign}/edit", admin::email_campaigns::edit)
        .middleware(gate("marketing.campaigns", Modify));
    route
        .put("/campaigns/{email_campaign}", admin::email_campaigns::update)
        .middleware(gate("marketing.campaigns", Modify));
    route
        .delete("/campaigns/{email_campaign}", admin::email_campaigns::destroy)
        .middleware(gate("marketing.campaigns", Full));
    route
        .post(
            "/campaigns/{email_campaign}/schedule",
            admin::email_campaign_schedules::store,
        )
        .middleware(gate("marketing.campaigns", Modify));
    route
        .delete(
            "/campaigns/{email_campaign}/schedule",
            admin::email_campaign_schedules::destroy,
        )
        .middleware(gate("marketing.campaigns", Modify));
    route
        .post("/campaigns/{email_campaign}/tests", admin::email_campaign_tests::store)
        .middleware(gate("marketing.campaigns", Modify));
    route
        .post(
            "/campaigns/{email_campaign}/copies",
            admin::email_campaign_copies::store,
        )
        .middleware(gate("marketing.campaigns", Create));
    // Read-only, but the unsaved content is too large for a query string.
    route
        .post("/email-previews", admin::email_previews::store)
        .middleware(gate("marketing.campaigns", View));

    route
        .get("/email-templates", admin::email_templates::index)
        .middleware(gate("marketing.templates", View));
    route
        .get("/email-templates/create", admin::email_templates::create)
        .middleware(gate("marketing.templates", Create));
    route
        .post("/email-templates", admin::email_templates::store)
        .middleware(gate("marketing.templates", Create));
    route
        .get("/email-templates/{email_template}/edit", admin::email_templates::edit)
        .middleware(gate("marketing.templates", Modify));
    route
        .put("/email-templates/{email_template}", admin::email_templates::update)
        .middleware(gate("marketing.templates", Modify));
    route
        .delete("/email-templates/{email_template}", admin::email_templates::destroy)
        .middleware(gate("marketing.templates", Full));
    route
        .get("/email-sections", admin::email_sections::index)
        .middleware(gate("marketing.templates", View));
    route
        .get("/email-sections/create", admin::email_sections::create)
        .middleware(gate("marketing.templates", Create));
    route
        .post("/email-sections", admin::email_sections::store)
        .middleware(gate("marketing.templates", Create));
    route
        .get("/email-sections/{email_section}/edit", admin::email_sections::edit)
        .middleware(gate("marketing.templates", Modify));
    route
        .put("/email-sections/{email_section}", admin::email_sections::update)
        .middleware(gate("marketing.templates", Modify));
    route
        .delete("/email-sections/{email_section}", admin::email_sections::destroy)
        .middleware(gate("marketing.templates", Full));

    route
        .get("/notification-types", admin::notification_types::index)
        .middleware(gate("config.notification-types", View));
    route
        .post("/notification-types", admin::notification_types::store)
        .middleware(gate("config.notification-types", Create));
    route
        .put(
            "/notification-types/{notification_type}",
            admin::notification_types::update,
        )
        .middleware(gate("config.notification-types", Modify));
    route
        .delete(
            "/notification-types/{notification_type}",
            admin::notification_types::destroy,
        )
        .middleware(gate("config.notification-types", Full));

    route
        .get("/brand-colour", admin::brand_colour::edit)
        .middleware(gate("config.brand-colour", View));
    route
        .put("/brand-colour", admin::brand_colour::update)
        .middleware(gate("config.brand-colour", Modify));

    route
        .get("/branding", admin::branding::edit)
        .middleware(gate("config.site", View));
    route
        .put("/branding", admin::branding::update)
        .middleware(gate("config.site", Modify));

    route
        .get("/settings", admin::site_settings::edit)
        .middleware(gate("config.site", View));
    route
        .put("/settings", admin::site_settings::update)
        .middleware(gate("config.site", Modify));
    // Full for reading too: the whole configuration at once is an installer's view, not an
    // editor's.
    route
        .get("/settings/raw", admin::raw_config::edit)
        .middleware(gate("config.json", Full));
    route
        .put("/settings/raw", admin::raw_config::update)
        .middleware(gate("config.json", Full));
}
