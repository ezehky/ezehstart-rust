use app::actions::brand_colour::{self, ANCHOR};
use app::models::{ActivityAction, ActivityLog, Brand, BrandPalette, GateAccess, Role, SiteConfig, User};
use laravel::testing::prelude::*;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("config.brand-colour".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn set_brand(palette: BrandPalette, primary: &str) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.brand = Brand {
        palette,
        primary: primary.to_owned(),
    };
    config.save().await
}

#[test]
fn every_scale_has_eleven_shades_with_the_chosen_colour_on_the_anchor() {
    for palette in BrandPalette::ALL {
        let Some(primary) = palette.primary() else { continue };
        let scale = brand_colour::scale(primary);

        assert_eq!(scale.iter().count(), 11);
        assert_eq!(scale.shade(ANCHOR), primary);
        assert!(
            scale
                .iter()
                .all(|(_, hex)| brand_colour::normalize(hex).as_deref() == Some(hex))
        );
    }
}

#[test]
fn shades_get_darker_along_the_scale() {
    let scale = brand_colour::scale("#1e40af");
    let contrasts: Vec<f64> = scale
        .iter()
        .map(|(_, hex)| brand_colour::contrast(hex, "#ffffff"))
        .collect();

    assert!(contrasts.windows(2).all(|pair| pair[0] < pair[1]), "{contrasts:?}");
}

#[test]
fn button_text_is_white_on_a_deep_colour_and_the_colour_s_own_deep_end_on_a_pale_one() {
    assert_eq!(brand_colour::foreground("#1e40af"), "#ffffff");
    assert_eq!(
        brand_colour::foreground("#fde68a"),
        brand_colour::scale("#fde68a").shade(900)
    );
}

#[test]
fn hexes_are_normalised() {
    assert_eq!(brand_colour::normalize(" #ABC ").as_deref(), Some("#aabbcc"));
    assert_eq!(brand_colour::normalize("1E40AF").as_deref(), Some("#1e40af"));
    assert_eq!(brand_colour::normalize("blue"), None);
    assert_eq!(brand_colour::normalize("#12345"), None);
}

#[laravel::test]
async fn the_compiled_teal_prints_nothing_over_the_stylesheet(app: Application) -> laravel::Result<()> {
    assert_eq!(brand_colour::styles(&SiteConfig::load().await?.brand), "");

    app.get("/").await.assert_ok().assert_dont_see("--color-brand-");

    Ok(())
}

#[laravel::test]
async fn the_root_view_prints_the_chosen_colour(app: Application) -> laravel::Result<()> {
    set_brand(BrandPalette::Rose, "").await?;

    app.get("/").await.assert_ok().assert_see("--color-brand-600:#e11d48");

    Ok(())
}

#[laravel::test]
async fn a_custom_colour_is_read_from_the_stored_hex_and_a_preset_from_code(_app: Application) -> laravel::Result<()> {
    set_brand(BrandPalette::Custom, "#1E40AF").await?;
    let styles = brand_colour::styles(&SiteConfig::load().await?.brand);
    assert!(styles.contains("--color-brand-600:#1e40af"));
    assert!(styles.contains("--primary-foreground:#ffffff"));

    // A preset ignores a stale stored copy.
    set_brand(BrandPalette::Violet, "#000000").await?;
    assert_eq!(SiteConfig::load().await?.brand.primary(), "#7c3aed");

    Ok(())
}

#[laravel::test]
async fn saving_needs_modify_access_and_is_logged(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let editor = admin_with(GateAccess::Modify).await?;

    app.get("/app-splash/brand-colour")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/BrandColour")
        .equals("preview.primary", "#0d9488");

    app.put("/app-splash/brand-colour")
        .acting_as(&viewer)
        .json(json!({ "palette": "indigo" }))
        .await
        .assert_forbidden();

    app.put("/app-splash/brand-colour")
        .acting_as(&editor)
        .json(json!({ "palette": "indigo", "primary": "#0d9488" }))
        .await
        .assert_redirect();

    let brand = SiteConfig::load().await?.brand;
    assert_eq!(brand.palette, BrandPalette::Indigo);
    assert_eq!(brand.primary, "#4f46e5");
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::SettingsUpdate))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn a_custom_colour_must_be_a_hex(app: Application) -> laravel::Result<()> {
    let editor = admin_with(GateAccess::Modify).await?;

    app.put("/app-splash/brand-colour")
        .acting_as(&editor)
        .json(json!({ "palette": "custom", "primary": "blue" }))
        .await
        .assert_invalid(&["primary"]);

    app.put("/app-splash/brand-colour")
        .acting_as(&editor)
        .json(json!({ "palette": "custom", "primary": "1E40AF" }))
        .await
        .assert_redirect();

    assert_eq!(SiteConfig::load().await?.brand.primary, "#1e40af");

    Ok(())
}

#[laravel::test]
async fn the_preview_follows_the_unsaved_choice(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;

    app.get("/app-splash/brand-colour?palette=custom&primary=%23fde68a")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .equals("preview.primary", "#fde68a")
        .equals("preview.foreground", brand_colour::scale("#fde68a").shade(900))
        .equals("brand.palette", "teal");

    Ok(())
}

#[laravel::test]
async fn new_email_designs_start_on_the_brand_colour(app: Application) -> laravel::Result<()> {
    set_brand(BrandPalette::Amber, "").await?;
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(
            [("marketing.templates".to_owned(), GateAccess::Create)]
                .into_iter()
                .collect(),
        )
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    app.get("/app-splash/email-templates/create")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("template.design.brand", "#d97706");

    Ok(())
}
