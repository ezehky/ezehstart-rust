use std::collections::HashMap;

use laravel::db::{self, seeder, values};
use laravel::model::create;

use crate::actions::{blog, currencies};
use crate::models::{
    Country, Currency, GateAccess, GateMap, NotificationKind, NotificationType, RATE_SCALE, Role, User, UserType,
    full_gates,
};

/// The roles and the first administrator. Matches on natural keys, so running it again
/// refreshes rather than doubles.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let super_admin = Role::update_or_create(
        Role::slug.eq(Role::SUPER_ADMIN),
        create!(Role {
            name: "Super Admin",
            description: "Every gate at full access. Protected, so there is always somewhere for the last administrator to stand.",
            gates: full_gates(),
            is_protected: true,
            ..
        }),
    )
    .await?;

    // Ordinary, so it can be renamed or re-gated; only the slug is fixed, because the blog reads
    // it to hold an author to their own posts. Created once, so access taken away stays away...
    if Role::first_where(Role::slug.eq(blog::AUTHOR_ROLE)).await?.is_none() {
        create!(Role {
            name: "Author",
            slug: blog::AUTHOR_ROLE,
            description: "Writes and edits their own blog posts.",
            gates: GateMap::from([
                ("content.blogs".to_owned(), GateAccess::Create),
                ("content.image-library".to_owned(), GateAccess::Create),
            ]),
            ..
        })
        .await?;
    }

    // Only into an empty table: once an administrator has set rates, a re-seed leaves them be...
    if !Currency::query().exists().await? {
        for (name, code, symbol, rate, is_active) in [
            ("Nigerian Naira", "NGN", "₦", "1", true),
            ("US Dollar", "USD", "$", "0.00065", true),
            ("British Pound", "GBP", "£", "0.00049", true),
            ("Euro", "EUR", "€", "0.00057", true),
            ("Ghanaian Cedi", "GHS", "₵", "0.0078", true),
            ("Kenyan Shilling", "KES", "KSh", "0.084", false),
            ("South African Rand", "ZAR", "R", "0.012", false),
            ("Canadian Dollar", "CAD", "C$", "0.00089", false),
            ("Indian Rupee", "INR", "₹", "0.054", false),
            ("UAE Dirham", "AED", "د.إ", "0.0024", false),
        ] {
            create!(Currency {
                name,
                code,
                symbol,
                rate: currencies::parse_rate(rate).unwrap_or(RATE_SCALE),
                is_default: code == "NGN",
                is_active,
                ..
            })
            .await?;
        }
    }

    // Created once by slug: a title, order or switch an administrator changed stays changed...
    for (order, kind) in NotificationKind::ALL.into_iter().enumerate() {
        NotificationType::first_or_create(
            NotificationType::slug.eq(kind.slug()),
            create!(NotificationType {
                slug: kind.slug(),
                title: kind.title(),
                description: kind.description(),
                flow_order: order as u32,
                ..
            }),
        )
        .await?;
    }

    // Change these credentials before this becomes a real project...
    let admin = User::first_or_create(
        User::email.eq("admin@example.test"),
        create!(User {
            name: "Administrator",
            password: "password",
            user_type: UserType::Admin,
            email_verified_at: laravel::now(),
            ..
        }),
    )
    .await?;

    admin.roles().attach_missing([&super_admin]).await?;

    countries().await?;

    Ok(())
}

#[derive(serde::Deserialize)]
struct SeedCountry {
    name: String,
    iso2: String,
    iso3: Option<String>,
    phone_code: Option<String>,
    currency: Option<String>,
    currency_symbol: Option<String>,
    flag: Option<String>,
}

#[derive(serde::Deserialize)]
struct SeedRegion {
    country: String,
    name: String,
}

/// Countries and their regions, from files in the repository rather than a download, so a
/// first install works with no network. Refresh them from the dr5hn countries-states-cities
/// dataset. Countries are matched on iso2 and regions on (country, name), and neither touches
/// `is_active`, so a place an administrator switched off stays off through the next deploy.
#[seeder(without_events)]
pub async fn countries() -> laravel::Result<()> {
    let countries: Vec<SeedCountry> = serde_json::from_str(include_str!("../data/countries.json"))?;
    let regions: Vec<SeedRegion> = serde_json::from_str(include_str!("../data/regions.json"))?;
    let now = laravel::now();

    for chunk in countries.chunks(200) {
        let rows: Vec<_> = chunk
            .iter()
            .map(|country| {
                values! {
                    name: &country.name,
                    iso2: &country.iso2,
                    iso3: &country.iso3,
                    phone_code: &country.phone_code,
                    currency: &country.currency,
                    currency_symbol: &country.currency_symbol,
                    flag: &country.flag,
                    created_at: now.clone(),
                    updated_at: now.clone(),
                }
            })
            .collect();

        db::table("countries")
            .upsert(
                rows,
                ["iso2"],
                [
                    "name",
                    "iso3",
                    "phone_code",
                    "currency",
                    "currency_symbol",
                    "flag",
                    "updated_at",
                ],
            )
            .await?;
    }

    let ids: HashMap<String, u64> = Country::query()
        .get()
        .await?
        .into_iter()
        .map(|country| (country.iso2, country.id))
        .collect();

    let rows: Vec<_> = regions
        .iter()
        .filter_map(|region| {
            let country_id = *ids.get(&region.country)?;
            Some(values! { country_id: country_id, name: &region.name, created_at: now.clone(), updated_at: now.clone() })
        })
        .collect();

    for chunk in rows.chunks(1000) {
        db::table("regions").insert_or_ignore(chunk.to_vec()).await?;
    }

    Ok(())
}
