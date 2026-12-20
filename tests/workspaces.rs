use app::models::{GateAccess, Role, SiteConfig, SocialProvider, User, full_gates};
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/app").await.assert_redirect_to("/login");
    app.get("/app-splash").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn each_type_reaches_only_its_own_workspace(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let admin = User::factory().admin().create().await?;

    app.get("/app").acting_as(&member).await.assert_ok();
    app.get("/app-splash").acting_as(&member).await.assert_not_found();
    app.get("/app").acting_as(&admin).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_suspended_account_is_signed_out(app: Application) -> laravel::Result<()> {
    let member = User::factory().suspended().create().await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn strict_verification_holds_an_unverified_member_back(app: Application) -> laravel::Result<()> {
    let member = User::factory().unverified().create().await?;

    app.get("/app").acting_as(&member).await.assert_ok();

    let mut config = SiteConfig::load().await?;
    config.email.verification_strict = true;
    config.save().await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_redirect_to("/email/verify");

    Ok(())
}

#[laravel::test]
async fn admin_screens_follow_the_gates(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let viewer = Role::factory()
        .with_gates(
            [
                ("dashboard".to_owned(), GateAccess::View),
                ("users.roles".to_owned(), GateAccess::View),
            ]
            .into(),
        )
        .create()
        .await?;

    app.get("/app-splash").acting_as(&admin).await.assert_forbidden();

    admin.roles().attach(&viewer).await?;

    app.get("/app-splash").acting_as(&admin).await.assert_ok();
    app.get("/app-splash/roles").acting_as(&admin).await.assert_ok();
    app.get("/app-splash/roles/create")
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.get("/app-splash/members")
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn members_update_their_profile(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.put("/app/profile")
        .acting_as(&member)
        .form([("name", "New Name"), ("city", "Lagos"), ("bio", "Hello")])
        .await
        .assert_redirect();

    app.assert_database_has("users", json!({ "id": member.id, "name": "New Name" }))
        .await;
    app.assert_database_has("user_profiles", json!({ "user_id": member.id, "city": "Lagos" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_password_change_refuses_recent_passwords(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("current_password", "password"),
            ("password", "second123"),
            ("password_confirmation", "second123"),
        ])
        .await
        .assert_valid(&["password", "current_password"]);

    let member = member.fresh().await?.unwrap();

    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("current_password", "second123"),
            ("password", "password1"),
            ("password_confirmation", "password1"),
        ])
        .await
        .assert_valid(&["password"]);

    let member = member.fresh().await?.unwrap();

    // "password" itself was the first one, still inside the default depth of three...
    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("current_password", "password1"),
            ("password", "second123"),
            ("password_confirmation", "second123"),
        ])
        .await
        .assert_invalid_messages(&[("password", "haven't used before")]);

    Ok(())
}

async fn super_admin() -> laravel::Result<(User, Role)> {
    let admin = User::factory().admin().create().await?;
    let role = laravel::model::create!(Role::factory() { gates: full_gates(), is_protected: true }).await?;

    admin.roles().attach(&role).await?;

    Ok((admin, role))
}

#[laravel::test]
async fn admins_create_and_edit_roles(app: Application) -> laravel::Result<()> {
    let (admin, _) = super_admin().await?;

    app.post("/app-splash/roles")
        .acting_as(&admin)
        .form([
            ("name", "Support Desk"),
            ("gates[users.members]", "view"),
            ("gates[made.up]", "full"),
        ])
        .await
        .assert_redirect_to("/app-splash/roles");

    let role = Role::first_where(Role::slug.eq("support-desk"))
        .await?
        .expect("role created");

    assert_eq!(role.gate_map().get("users.members"), Some(&GateAccess::View));
    assert!(!role.gate_map().contains_key("made.up"));
    app.assert_database_has("activity_logs", json!({ "action": "role_create", "user_id": admin.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn protected_roles_cannot_be_deleted_or_left_empty(app: Application) -> laravel::Result<()> {
    let (admin, role) = super_admin().await?;

    app.delete(format!("/app-splash/roles/{}", role.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    app.put(format!("/app-splash/admins/{}/roles", admin.id))
        .acting_as(&admin)
        .form([("role_ids", "")])
        .await
        .assert_invalid(&["role_ids"]);

    app.assert_model_exists(&role).await;

    Ok(())
}

#[laravel::test]
async fn site_settings_are_saved(app: Application) -> laravel::Result<()> {
    let (admin, _) = super_admin().await?;

    app.put("/app-splash/settings")
        .acting_as(&admin)
        .form([
            ("name", "Ezeh Start"),
            ("timezone", "Africa/Lagos"),
            ("login_max_attempts", "3"),
            ("login_decay_seconds", "120"),
            ("password_history", "5"),
            ("activity_log_retention_days", "180"),
            ("verification_strict", "1"),
            ("unverified_notice_days", "2"),
            ("unverified_delete_days", "5"),
            ("account_deletion", "1"),
            ("account_deletion_days", "14"),
            ("inactivity_reminder_days", "30"),
            ("user_image_limit", "0"),
            ("user_video_limit", "5"),
            ("max_image_size", "4096"),
            ("social_sign_in", "1"),
            ("social_providers[]", "github"),
        ])
        .await
        .assert_redirect();

    let config = SiteConfig::load().await?;

    assert_eq!(config.uploads.image_limit(), None);
    assert_eq!(config.uploads.video_limit(), Some(5));
    assert_eq!(config.uploads.max_image_kilobytes(), 4096);
    assert!(!config.uploads.convert_to_webp);

    assert_eq!(config.general.name, "Ezeh Start");
    assert!(!config.security.registration);
    assert_eq!(config.security.login_max_attempts, 3);
    assert_eq!(config.security.activity_log_retention(), Some(180));
    assert!(config.security.social_sign_in);
    assert_eq!(
        config.security.social_providers_off,
        [SocialProvider::Google, SocialProvider::Facebook],
        "a provider left unticked is switched off"
    );
    assert!(config.accounts.deletion);
    assert_eq!(config.accounts.deletion_days, 14);
    assert!(!config.accounts.anonymize_after_deletion);
    assert!(
        !config.email.verification_strict,
        "strict without verification is meaningless"
    );

    Ok(())
}

#[laravel::test]
async fn every_screen_renders_its_page(app: Application) -> laravel::Result<()> {
    let (admin, role) = super_admin().await?;
    let member = User::factory().unverified().create().await?;

    for (url, component) in [
        ("/app-splash", "admin/Dashboard"),
        ("/app-splash/members", "admin/members/Index"),
        ("/app-splash/admins", "admin/admins/Index"),
        ("/app-splash/roles", "admin/roles/Index"),
        ("/app-splash/roles/create", "admin/roles/Form"),
        ("/app-splash/activity", "admin/activity/Index"),
        ("/app-splash/deleted-accounts", "admin/deleted-accounts/Index"),
        ("/app-splash/settings", "admin/SiteSettings"),
        ("/app-splash/settings/raw", "admin/RawConfig"),
        ("/app-splash/enquiries", "admin/enquiries/Index"),
        ("/app-splash/careers", "admin/Careers"),
        ("/app-splash/subaccounts", "admin/Subaccounts"),
        ("/app-splash/email-delivery", "admin/email/Delivery"),
        ("/app-splash/email-senders", "admin/email/Senders"),
        ("/app-splash/newsletter", "admin/Newsletter"),
        ("/app-splash/announcements", "admin/Announcements"),
        ("/app-splash/campaigns", "admin/campaigns/Index"),
        ("/app-splash/campaigns/create", "admin/campaigns/Edit"),
        ("/app-splash/brand-colour", "admin/BrandColour"),
        ("/app-splash/email-templates", "admin/campaigns/Templates"),
        ("/app-splash/email-templates/create", "admin/campaigns/TemplateEdit"),
        ("/app-splash/email-sections", "admin/campaigns/Sections"),
        ("/app-splash/email-sections/create", "admin/campaigns/SectionEdit"),
        ("/app-splash/branding", "admin/Branding"),
        ("/app-splash/profile", "account/Profile"),
        ("/app-splash/security", "account/Security"),
    ] {
        app.get(url)
            .acting_as(&admin)
            .await
            .assert_inertia()
            .component(component);
    }

    app.get(format!("/app-splash/roles/{}/edit", role.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/roles/Form");

    for (url, component) in [
        ("/app", "member/Dashboard"),
        ("/app/profile", "account/Profile"),
        ("/app/security", "account/Security"),
        ("/email/verify", "auth/VerifyEmail"),
    ] {
        app.get(url)
            .acting_as(&member)
            .await
            .assert_inertia()
            .component(component);
    }

    for (url, component) in [
        ("/register", "auth/Register"),
        ("/forgot-password", "auth/ForgotPassword"),
        ("/reset-password?email=a@b.c", "auth/ResetPassword"),
    ] {
        app.get(url).await.assert_inertia().component(component);
    }

    Ok(())
}

#[laravel::test]
async fn the_raw_configuration_is_read_back_into_typed_settings(app: Application) -> laravel::Result<()> {
    let (admin, _) = super_admin().await?;
    let mut raw = serde_json::to_value(SiteConfig::load().await?)?;
    raw["general"]["name"] = serde_json::json!("Raw Start");

    app.put("/app-splash/settings/raw")
        .acting_as(&admin)
        .form([("config", raw.to_string())])
        .await
        .assert_redirect();
    assert_eq!(SiteConfig::load().await?.general.name, "Raw Start");

    raw["security"]["login_max_attempts"] = serde_json::json!("lots");
    app.put("/app-splash/settings/raw")
        .acting_as(&admin)
        .form([("config", raw.to_string())])
        .await
        .assert_invalid(&["config"]);
    app.put("/app-splash/settings/raw")
        .acting_as(&admin)
        .form([("config", "{ not json")])
        .await
        .assert_invalid(&["config"]);
    assert_eq!(SiteConfig::load().await?.security.login_max_attempts, 5);

    Ok(())
}
