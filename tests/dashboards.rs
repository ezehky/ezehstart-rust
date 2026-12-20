use app::actions::ledger::{self, NewTransaction};
use app::models::{
    ActivityAction, ActivityLog, GateAccess, Role, TransactionGroup, TransactionStatus, User, UserProfile,
};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::civil;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn sign_ups_are_counted_a_month_with_empty_months_kept(app: Application) -> laravel::Result<()> {
    app.travel_to(civil::date(2026, 10, 15).at(12, 0, 0, 0).in_tz("UTC")?);
    User::factory().create().await?;
    let mut gone = User::factory().create().await?;
    update!(gone {
        deleted_at: Some(laravel::now().timestamp())
    })
    .await?;

    app.travel_to(civil::date(2026, 12, 10).at(12, 0, 0, 0).in_tz("UTC")?);
    let admin = admin_with(&[("dashboard", GateAccess::View)]).await?;
    User::factory().count(2).create().await?;

    app.get("/app-splash")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/Dashboard")
        .has_count("signups", 6)
        .equals("signups.0.period", "2026-07")
        .equals("signups.3.label", "Oct 2026")
        // The anonymized account is history, not a sign-up.
        .equals("signups.3.total", 1)
        .equals("signups.4.total", 0)
        .equals("signups.5.total", 3)
        .equals("metrics.0.key", "accounts")
        .equals("metrics.0.value", 4)
        .equals("metrics.1.trend.5.total", 2)
        .equals("metrics.2.trend.5.total", 1);

    Ok(())
}

#[laravel::test]
async fn the_queue_shows_only_what_the_admins_gates_reach(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    ledger::record(&NewTransaction {
        status: TransactionStatus::Queued,
        ..NewTransaction::credit(member.id, TransactionGroup::Deposit, 50_000, "Bank transfer")
    })
    .await?;
    // No role at all, so the admins screen can't be reached from their sidebar.
    User::factory().admin().create().await?;

    let finance = admin_with(&[
        ("dashboard", GateAccess::View),
        ("finance.transactions", GateAccess::View),
    ])
    .await?;
    let viewer = admin_with(&[("dashboard", GateAccess::View)]).await?;
    let people = admin_with(&[("dashboard", GateAccess::View), ("users.admins", GateAccess::View)]).await?;

    app.get("/app-splash")
        .acting_as(&finance)
        .await
        .assert_inertia()
        .has_count("pending", 1)
        .equals("pending.0.key", "queued-transactions")
        .equals("pending.0.href", "/app-splash/transactions?status=queued");

    app.get("/app-splash")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("pending", 0);

    app.get("/app-splash")
        .acting_as(&people)
        .await
        .assert_inertia()
        .has_count("pending", 1)
        .equals("pending.0.key", "stranded-admins")
        .equals(
            "pending.0.message",
            "1 admin account can't reach anything until a live role is assigned.",
        );

    Ok(())
}

#[laravel::test]
async fn a_member_sees_what_is_left_to_set_up_and_their_own_activity(app: Application) -> laravel::Result<()> {
    let mut member = User::factory().unverified().create().await?;
    let other = User::factory().create().await?;
    ActivityLog::entry(ActivityAction::ProfileUpdate, "Updated their profile.")
        .by(&member)
        .save()
        .await?;
    ActivityLog::entry(ActivityAction::ProfileUpdate, "Someone else's change.")
        .by(&other)
        .save()
        .await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("member/Dashboard")
        .equals("overview.completion", 0)
        .equals("overview.verified", false)
        .equals("nextSteps.0.key", "verify-email")
        .equals("nextSteps.1.key", "complete-profile")
        .has_count("recentActivity", 1)
        .equals("recentActivity.0.description", "Updated their profile.");

    update!(member {
        email_verified_at: Some(laravel::now().timestamp()),
        avatar: Some("avatars/me.png".to_owned()),
        phone_number: Some("+2348000000000".to_owned()),
    })
    .await?;
    create!(UserProfile {
        user_id: member.id,
        gender: Some("female".to_owned()),
        bio: Some("Builds things.".to_owned()),
    })
    .await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("overview.completion", 100)
        .has_count("nextSteps", 0);

    Ok(())
}
