use app::actions::{email_campaigns, newsletter};
use app::mail::CampaignMail;
use app::models::{
    ActivityAction, ActivityLog, Block, CampaignAudience, CampaignStatus, EmailCampaign, EmailCampaignRecipient,
    EmailContent, EmailDesign, EmailSection, EmailSectionType, EmailTemplate, GateAccess, Recurrence, Role, SiteConfig,
    User,
};
use laravel::db::Json;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn sender() -> laravel::Result<String> {
    Ok(email_campaigns::sender_options(&SiteConfig::load().await?).remove(0).0)
}

fn content(html: &str) -> String {
    json!({ "blocks": [{ "type": "paragraph", "data": { "html": html } }] }).to_string()
}

async fn campaign_form() -> laravel::Result<serde_json::Value> {
    Ok(json!({
        "name": "Spring news",
        "subject": "Hello {{user.first_name | default: \"friend\"}}",
        "from_name": "Ezeh Start",
        "from_email": sender().await?,
        "content": content("<p>Hi {{user.first_name | default: \"friend\"}}</p><script>alert(1)</script>"),
        "design": serde_json::to_string(&EmailDesign::default()).unwrap(),
        "audience": "newsletter",
    }))
}

#[laravel::test]
async fn campaigns_need_their_gate(app: Application) -> laravel::Result<()> {
    let stranger = admin_with(&[("marketing.templates", GateAccess::Full)]).await?;
    let viewer = admin_with(&[("marketing.campaigns", GateAccess::View)]).await?;

    app.get("/app-splash/campaigns")
        .acting_as(&stranger)
        .await
        .assert_forbidden();
    app.get("/app-splash/campaigns")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/campaigns/Index");
    app.post("/app-splash/campaigns")
        .acting_as(&viewer)
        .json(campaign_form().await?)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn saving_cleans_the_content_and_checks_the_sender(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("marketing.campaigns", GateAccess::Create)]).await?;

    let mut form = campaign_form().await?;
    form["from_email"] = json!("ceo@somebody-else.example");
    app.post("/app-splash/campaigns")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_invalid(&["from_email"]);

    let mut form = campaign_form().await?;
    form["content"] = json!("not json");
    app.post("/app-splash/campaigns")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_invalid(&["content"]);

    app.post("/app-splash/campaigns")
        .acting_as(&admin)
        .json(campaign_form().await?)
        .await
        .assert_redirect();

    let campaign = EmailCampaign::query().first().await?.expect("a campaign");
    let Block::Paragraph { html, .. } = &campaign.content.0.blocks[0] else {
        panic!("a paragraph");
    };
    assert!(!html.contains("script"));
    assert_eq!(campaign.status, CampaignStatus::Draft);
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::EmailCampaignCreate))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn the_sweep_mails_each_subscriber_once_and_skips_anybody_who_opted_out(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = admin_with(&[("marketing.campaigns", GateAccess::Full)]).await?;
    newsletter::subscribe("ada@example.com", None).await?;
    newsletter::subscribe("gone@example.com", None).await?;
    newsletter::opt_out("gone@example.com").await?;

    app.post("/app-splash/campaigns")
        .acting_as(&admin)
        .json(campaign_form().await?)
        .await
        .assert_redirect();
    let campaign = EmailCampaign::query().first().await?.expect("a campaign");

    app.post(format!("/app-splash/campaigns/{}/schedule", campaign.id))
        .acting_as(&admin)
        .json(json!({}))
        .await
        .assert_redirect();
    assert_eq!(
        EmailCampaign::find(campaign.id).await?.unwrap().status,
        CampaignStatus::Scheduled
    );

    let counts = email_campaigns::sweep(false).await?;
    assert_eq!((counts.started, counts.queued, counts.finished), (1, 1, 1));
    email_campaigns::sweep(false).await?;

    mail.assert_queued_times::<CampaignMail>(1);
    mail.assert_queued_where::<CampaignMail>(|queued| {
        queued.has_to("ada@example.com")
            && queued.subject() == "Hello friend"
            && queued.mailable().unsubscribe_url.contains("/newsletter/unsubscribe/")
    });

    let campaign = EmailCampaign::find(campaign.id).await?.unwrap();
    assert_eq!(campaign.status, CampaignStatus::Sent);
    assert!(campaign.sent_at.is_some());
    assert_eq!(
        EmailCampaignRecipient::query()
            .filter(EmailCampaignRecipient::email_campaign_id.eq(campaign.id))
            .count()
            .await?,
        1
    );

    Ok(())
}

#[laravel::test]
async fn members_are_greeted_by_name(_app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut member = User::factory().create().await?;
    update!(member { name: "Ada Lovelace" }).await?;
    let mut campaign = EmailCampaign::factory().create().await?;
    update!(campaign {
        audience: CampaignAudience::Members,
        status: CampaignStatus::Scheduled,
        scheduled_at: Some(laravel::now().timestamp()),
    })
    .await?;

    email_campaigns::sweep(false).await?;

    mail.assert_queued_where::<CampaignMail>(|queued| {
        queued.has_to(member.email.as_str()) && queued.mailable().html.contains("Hello Ada.")
    });

    Ok(())
}

#[laravel::test]
async fn a_repeating_campaign_schedules_its_next_run_until_it_ends(_app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    newsletter::subscribe("ada@example.com", None).await?;
    let now = laravel::now().timestamp();
    let mut campaign = EmailCampaign::factory().create().await?;
    update!(campaign {
        status: CampaignStatus::Scheduled,
        scheduled_at: Some(now),
        recurrence: Recurrence::Weekly,
    })
    .await?;

    email_campaigns::sweep(false).await?;

    let next = EmailCampaign::query()
        .filter(EmailCampaign::recurs_from_id.eq(campaign.id))
        .first()
        .await?
        .expect("the next run");
    assert_eq!(next.status, CampaignStatus::Scheduled);
    assert_eq!(next.scheduled_at.unwrap().as_second() - now.as_second(), 7 * 86_400);

    // A series that ends before its next run stops.
    let mut last = EmailCampaign::factory().create().await?;
    update!(last {
        status: CampaignStatus::Sent,
        scheduled_at: Some(now),
        recurrence: Recurrence::Daily,
        recurrence_ends_at: Some(now),
    })
    .await?;
    assert!(email_campaigns::next_occurrence(&last).await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_test_goes_straight_out_and_is_logged(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = admin_with(&[("marketing.campaigns", GateAccess::Modify)]).await?;
    let campaign = EmailCampaign::factory().create().await?;

    app.post(format!("/app-splash/campaigns/{}/tests", campaign.id))
        .acting_as(&admin)
        .json(json!({ "emails": "qa@example.com" }))
        .await
        .assert_redirect();

    mail.assert_sent_where::<CampaignMail>(|sent| {
        sent.has_to("qa@example.com") && sent.subject().starts_with("[Test]")
    });
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::EmailCampaignTest))
            .await?
            .is_some()
    );
    assert_eq!(
        EmailCampaign::find(campaign.id).await?.unwrap().status,
        CampaignStatus::Draft
    );

    Ok(())
}

#[laravel::test]
async fn a_sent_campaign_is_a_record(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("marketing.campaigns", GateAccess::Full)]).await?;
    let mut campaign = EmailCampaign::factory().create().await?;
    update!(campaign {
        status: CampaignStatus::Sent
    })
    .await?;

    app.put(format!("/app-splash/campaigns/{}", campaign.id))
        .acting_as(&admin)
        .json(campaign_form().await?)
        .await
        .assert_invalid(&["name"]);
    app.get(format!("/app-splash/campaigns/{}/edit", campaign.id))
        .acting_as(&admin)
        .await
        .assert_redirect_to(format!("/app-splash/campaigns/{}", campaign.id));

    Ok(())
}

#[laravel::test]
async fn a_campaign_copies_its_template(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[
        ("marketing.campaigns", GateAccess::Full),
        ("marketing.templates", GateAccess::Full),
    ])
    .await?;
    let template = create!(EmailTemplate {
        name: "Monthly",
        content: Json(EmailContent::default()),
        design: Json(EmailDesign {
            brand: "#ff0000".to_owned(),
            ..EmailDesign::default()
        }),
    })
    .await?;

    app.get(format!("/app-splash/campaigns/create?template={}", template.id))
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_inertia()
        .equals("campaign.design.brand", json!("#ff0000"));

    let mut form = campaign_form().await?;
    form["email_template_id"] = json!(template.id);
    app.post("/app-splash/campaigns")
        .acting_as(&admin)
        .json(form)
        .await
        .assert_redirect();

    assert_eq!(EmailTemplate::find(template.id).await?.unwrap().used_count, 1);

    Ok(())
}

#[laravel::test]
async fn each_kind_of_section_has_one_default(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("marketing.templates", GateAccess::Full)]).await?;
    let section = |name: &str| {
        json!({
            "name": name,
            "section_type": "footer",
            "content": content("<p>Thanks for reading</p>"),
            "is_default": true,
        })
    };

    app.post("/app-splash/email-sections")
        .acting_as(&admin)
        .json(section("First"))
        .await
        .assert_redirect();
    app.post("/app-splash/email-sections")
        .acting_as(&admin)
        .json(section("Second"))
        .await
        .assert_redirect();

    let defaults: Vec<String> = EmailSection::query()
        .filter(EmailSection::section_type.eq(EmailSectionType::Footer) & EmailSection::is_default.eq(true))
        .pluck(EmailSection::name)
        .await?;
    assert_eq!(defaults, vec!["Second".to_owned()]);

    Ok(())
}

#[laravel::test]
async fn a_bulk_delete_leaves_a_sending_campaign_alone(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("marketing.campaigns", GateAccess::Full)]).await?;
    let draft = EmailCampaign::factory().create().await?;
    let sending = EmailCampaign::factory().create().await?;
    update!(EmailCampaign::query().filter(EmailCampaign::id.eq(sending.id)) {
        status: CampaignStatus::Sending,
    })
    .await?;

    app.delete(format!(
        "/app-splash/campaigns/selection?ids={},{}",
        draft.id, sending.id
    ))
    .acting_as(&admin)
    .await
    .assert_redirect()
    .assert_session_has("status", "Deleted 1 campaign(s).");

    assert!(EmailCampaign::find(draft.id).await?.is_none());
    assert!(EmailCampaign::find(sending.id).await?.is_some());

    Ok(())
}
