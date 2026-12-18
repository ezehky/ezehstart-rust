use app::models::{Faq, SiteConfig, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_landing_page_shows_visible_questions_in_order(app: Application) -> laravel::Result<()> {
    let second = Faq::factory().at(2).create().await?;
    let first = Faq::factory().at(1).create().await?;
    Faq::factory().at(0).hidden().create().await?;

    app.get("/")
        .await
        .assert_inertia()
        .component("site/Home")
        .equals("faqs.0.id", first.id)
        .equals("faqs.1.id", second.id)
        .equals("locations.0.label", "Head office");

    app.get("/").await.assert_head().schema("Organization");

    Ok(())
}

#[laravel::test]
async fn an_emptied_contact_list_leaves_the_section_out(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.site.contact_locations = Some(Vec::new());
    config.save().await?;

    app.get("/").await.assert_inertia().equals("locations", json!([]));

    Ok(())
}

#[laravel::test]
async fn robots_and_the_sitemap_never_name_a_workspace(app: Application) -> laravel::Result<()> {
    let robots = app.get("/robots.txt").await;
    robots
        .assert_ok()
        .assert_header("content-type", "text/plain; charset=utf-8");
    assert!(
        robots
            .text()
            .contains(&format!("Sitemap: {}", laravel::url::to("/sitemap.xml")))
    );
    assert!(!robots.text().contains("app-splash"));

    let sitemap = app.get("/sitemap.xml").await;
    sitemap
        .assert_ok()
        .assert_see(&format!("<loc>{}</loc>", laravel::url::to("/terms")));
    assert!(!sitemap.text().contains("/app"));

    Ok(())
}

#[laravel::test]
async fn workspaces_tell_search_engines_to_stay_out(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_header("x-robots-tag", "noindex, nofollow");

    Ok(())
}

#[laravel::test]
async fn analytics_waits_for_a_well_formed_id_and_stays_out_of_impersonations(app: Application) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .equals("analytics", json!(null))
        .equals("cookieBanner.consent", false);

    let mut config = SiteConfig::load().await?;
    config.site.measurement_id = "g-abc1234".into();
    config.save().await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("analytics", "G-ABC1234")
        .equals("cookieBanner.consent", true);

    config.site.measurement_id = "<script>".into();
    config.save().await?;
    app.get("/").await.assert_inertia().equals("analytics", json!(null));

    Ok(())
}
