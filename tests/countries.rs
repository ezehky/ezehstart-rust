use app::models::{Country, Region, User, UserProfile};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn the_seeder_loads_every_country_and_keeps_a_switch_through_a_reseed(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::countries).await;

    let mut nigeria = Country::first_where(Country::iso2.eq("NG"))
        .await?
        .expect("Nigeria seeded");
    assert_eq!(nigeria.dial_code().as_deref(), Some("+234"));
    assert!(
        Region::query()
            .filter(Region::country_id.eq(nigeria.id))
            .exists()
            .await?
    );
    let countries = Country::query().count().await?;
    let regions = Region::query().count().await?;

    update!(nigeria { is_active: false }).await?;
    app.seed(app::seeders::countries).await;

    assert_eq!(Country::query().count().await?, countries);
    assert_eq!(Region::query().count().await?, regions);
    assert!(!Country::find(nigeria.id).await?.expect("kept").is_active);

    Ok(())
}

async fn place(iso2: &str, name: &str, region: &str) -> laravel::Result<(Country, Region)> {
    let country = create!(Country {
        name,
        iso2,
        is_active: true
    })
    .await?;
    let region = create!(Region {
        country_id: country.id,
        name: region,
        is_active: true
    })
    .await?;

    Ok((country, region))
}

#[laravel::test]
async fn a_member_saves_where_they_live(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let (nigeria, lagos) = place("NG", "Nigeria", "Lagos").await?;
    let (_, accra) = place("GH", "Ghana", "Greater Accra").await?;

    app.put("/app/profile")
        .acting_as(&member)
        .form([
            ("name", "Ada"),
            ("country_id", &nigeria.id.to_string()),
            ("region_id", &accra.id.to_string()),
        ])
        .await
        .assert_invalid(&["region_id"]);

    app.put("/app/profile")
        .acting_as(&member)
        .form([
            ("name", "Ada"),
            ("country_id", &nigeria.id.to_string()),
            ("region_id", &lagos.id.to_string()),
        ])
        .await
        .assert_redirect();

    let profile = UserProfile::first_where(UserProfile::user_id.eq(member.id))
        .await?
        .expect("profile");
    assert_eq!(profile.country_id, Some(nigeria.id));
    assert_eq!(profile.region_id, Some(lagos.id));

    app.put("/app/profile")
        .acting_as(&member)
        .form([("name", "Ada"), ("country_id", ""), ("region_id", "")])
        .await
        .assert_redirect();
    app.assert_database_has("user_profiles", json!({ "user_id": member.id, "country_id": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_switched_off_country_is_not_offered(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let (nigeria, _) = place("NG", "Nigeria", "Lagos").await?;
    let (mut ghana, _) = place("GH", "Ghana", "Greater Accra").await?;
    update!(ghana { is_active: false }).await?;

    app.get(format!("/app/profile?country={}", nigeria.id))
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("account/Profile")
        .has_count("countries", 1)
        .has_count("regions", 1);

    app.put("/app/profile")
        .acting_as(&member)
        .form([("name", "Ada"), ("country_id", &ghana.id.to_string())])
        .await
        .assert_invalid(&["country_id"]);

    Ok(())
}
