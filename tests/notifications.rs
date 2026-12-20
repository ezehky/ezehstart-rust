use app::actions::ledger::{self, NewTransaction};
use app::actions::notifications;
use app::events::{PaymentNeedsReview, PaymentSucceeded};
use app::models::{
    CampaignAudience, EmailCampaign, GateAccess, Notification, NotificationKind, NotificationPreference,
    NotificationTopic, NotificationType, Role, TransactionGroup, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let gates = gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect();
    let role = Role::factory().with_gates(gates).create().await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn shipped(kind: NotificationKind) -> laravel::Result<NotificationType> {
    create!(NotificationType {
        slug: kind.slug(),
        title: kind.title(),
    })
    .await
}

async fn entries_for(user: &User) -> laravel::Result<Vec<Notification>> {
    Notification::query()
        .filter(Notification::user_id.eq(user.id))
        .get()
        .await
}

#[laravel::test]
async fn a_confirmed_payment_reaches_the_bell_unless_billing_is_switched_off(_app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let quiet = User::factory().create().await?;
    let billing = shipped(NotificationKind::Billing).await?;
    create!(NotificationPreference {
        user_id: quiet.id,
        notification_type_id: billing.id,
        enabled: false,
    })
    .await?;

    for user in [&member, &quiet] {
        let payment = ledger::record(&NewTransaction::credit(
            user.id,
            TransactionGroup::Deposit,
            250_000,
            "Card",
        ))
        .await?;
        PaymentSucceeded {
            transaction_id: payment.id,
        }
        .dispatch()
        .await?;
    }

    let entries = entries_for(&member).await?;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].topic, NotificationTopic::PaymentConfirmed.key());
    assert!(entries[0].message.contains("NGN 2500.00"));
    assert_eq!(entries[0].url.as_deref(), Some("/app/transactions"));
    assert!(entries_for(&quiet).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_type_switched_off_silences_everybody(_app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut security = shipped(NotificationKind::Security).await?;
    create!(NotificationPreference {
        user_id: member.id,
        notification_type_id: security.id,
        enabled: true,
    })
    .await?;
    laravel::model::update!(security { is_active: false }).await?;

    notifications::security_alert(&member, "Your password was changed.").await;

    assert!(entries_for(&member).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_review_goes_only_to_admins_who_reach_the_transactions(_app: Application) -> laravel::Result<()> {
    let finance = admin_with(&[("finance.transactions", GateAccess::View)]).await?;
    let editor = admin_with(&[("content.blogs", GateAccess::Full)]).await?;
    let member = User::factory().create().await?;
    let payment = ledger::record(&NewTransaction::credit(
        member.id,
        TransactionGroup::Deposit,
        1_000,
        "Card",
    ))
    .await?;

    PaymentNeedsReview {
        transaction_id: payment.id,
        reason: "Paid short".to_owned(),
    }
    .dispatch()
    .await?;

    let entries = entries_for(&finance).await?;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].topic, NotificationTopic::PaymentReview.key());
    assert!(entries[0].message.ends_with("Paid short"));
    assert!(entries_for(&editor).await?.is_empty());
    assert!(entries_for(&member).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn changing_the_password_leaves_a_security_alert(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("current_password", "password"),
            ("password", "new-password-42"),
            ("password_confirmation", "new-password-42"),
        ])
        .await
        .assert_redirect();

    let entries = entries_for(&member).await?;
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].topic, NotificationTopic::SecurityAlert.key());
    assert_eq!(entries[0].url.as_deref(), Some("/app/security"));

    Ok(())
}

#[laravel::test]
async fn the_bell_counts_unread_and_lists_entries_only_when_opened(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    Notification::factory().owned_by(&member).create().await?;
    Notification::factory().read().owned_by(&member).create().await?;
    Notification::factory().create().await?;

    let page = app.get("/app").acting_as(&member).await.assert_inertia();
    page.equals("notifications", json!({ "unread": 1, "waiting": 0 }))
        .missing("notificationFeed");

    page.reload_only(&["notificationFeed"])
        .await
        .has_count("notificationFeed.entries", 2)
        .has_count("notificationFeed.waiting", 0);

    Ok(())
}

#[laravel::test]
async fn an_admin_bell_counts_the_queues_their_gates_reach(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("dashboard", GateAccess::View), ("users.admins", GateAccess::View)]).await?;
    User::factory().admin().create().await?;

    app.get("/app-splash")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("notifications.waiting", 1);

    Ok(())
}

#[laravel::test]
async fn opening_an_entry_reads_it_and_follows_its_link(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mine = Notification::factory()
        .owned_by(&member)
        .state(|n, _| n.url(Some("/app/transactions".to_owned())))
        .create()
        .await?;
    let theirs = Notification::factory().create().await?;

    app.post(format!("/app/notifications/{}/read", mine.id))
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/transactions");
    assert!(mine.fresh().await?.unwrap().read_at.is_some());

    app.post(format!("/app/notifications/{}/read", theirs.id))
        .acting_as(&member)
        .await
        .assert_not_found();
    assert!(theirs.fresh().await?.unwrap().read_at.is_none());

    Ok(())
}

#[laravel::test]
async fn all_entries_are_marked_read_or_cleared_together(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    Notification::factory().owned_by(&member).count(3).create().await?;
    let other = Notification::factory().create().await?;

    app.put("/app/notifications").acting_as(&member).await.assert_redirect();
    assert_eq!(notifications::unread_count(&member).await?, 0);

    app.delete("/app/notifications")
        .acting_as(&member)
        .await
        .assert_redirect();
    assert!(entries_for(&member).await?.is_empty());
    assert!(other.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_member_sets_their_switches_and_an_opt_in_type_starts_off(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let billing = shipped(NotificationKind::Billing).await?;
    let offers = create!(NotificationType {
        slug: "offers",
        title: "Offers",
        enabled_by_default: false,
    })
    .await?;
    create!(NotificationType {
        slug: "retired",
        title: "Retired",
        is_active: false,
    })
    .await?;

    app.get("/app/notification-preferences")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("account/Notifications")
        .has_count("types", 2)
        .first("types", |row| {
            row.equals("id", billing.id).equals("enabled", true).etc()
        });

    app.put("/app/notification-preferences")
        .acting_as(&member)
        .json(json!({ "enabled": [offers.id] }))
        .await
        .assert_redirect();

    assert!(!notifications::accepts(member.id, &billing).await?);
    assert!(notifications::accepts(member.id, &offers).await?);

    Ok(())
}

#[laravel::test]
async fn an_admin_adds_a_type_and_cannot_delete_a_built_in_one(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("config.notification-types", GateAccess::Full)]).await?;
    let security = shipped(NotificationKind::Security).await?;

    app.post("/app-splash/notification-types")
        .acting_as(&admin)
        .json(json!({ "title": "Product news", "is_active": true }))
        .await
        .assert_redirect();

    let news = NotificationType::first_where(NotificationType::slug.eq("product-news"))
        .await?
        .unwrap();
    assert!(!news.enabled_by_default);
    app.assert_database_has(
        "activity_logs",
        json!({ "action": "notification_type_create", "loggable_id": news.id }),
    )
    .await;

    app.delete(format!("/app-splash/notification-types/{}", security.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(security.fresh().await?.is_some());

    app.delete(format!("/app-splash/notification-types/{}", news.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(news.fresh().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn deleting_a_type_needs_full_access(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("config.notification-types", GateAccess::Create)]).await?;
    let offers = NotificationType::factory().create().await?;

    app.delete(format!("/app-splash/notification-types/{}", offers.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_campaign_to_a_type_reaches_only_the_members_who_opted_in(_app: Application) -> laravel::Result<()> {
    let offers = create!(NotificationType {
        slug: "offers",
        title: "Offers",
        enabled_by_default: false,
    })
    .await?;
    let keen = User::factory().create().await?;
    User::factory().create().await?;
    create!(NotificationPreference {
        user_id: keen.id,
        notification_type_id: offers.id,
        enabled: true,
    })
    .await?;
    let campaign = EmailCampaign::factory()
        .state(move |campaign, _| {
            campaign
                .audience(CampaignAudience::NotificationType)
                .notification_type_id(Some(offers.id))
        })
        .create()
        .await?;

    let audience = app::actions::email_campaigns::audience(&campaign).await?;

    assert_eq!(audience, vec![(keen.email.clone(), Some(keen.id))]);

    Ok(())
}
