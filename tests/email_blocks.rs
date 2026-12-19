use app::actions::email_render::{self, Email, Reader, Resources, Variables};
use app::actions::email_templates;
use app::mail::{SystemMail, Welcome};
use app::models::{
    Align, Block, Branding, CardLayout, Category, EmailContent, EmailDesign, EmailTemplate, GateAccess, IconVariant,
    Image, ImageUsage, LogoVariant, Post, PostsMode, Role, SiteConfig, SocialHandle, SocialLink, SocialPlatform,
    SocialSource, SocialStyle, SystemEmail, User,
};
use laravel::db::Json;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(key: &str, access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([(key.to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn render(blocks: Vec<Block>) -> laravel::Result<String> {
    let content = EmailContent { blocks };
    let resources = Resources::load(&[&content]).await?;
    let variables = Variables::new(&SiteConfig::load().await?, &Reader::default())?;

    Ok(email_render::render(
        &Email {
            subject: "Hi",
            preview_text: None,
            content: &content,
            design: &EmailDesign::default(),
            footer: None,
        },
        &resources,
        &variables,
    )
    .html)
}

fn posts(mode: PostsMode, category_id: Option<u64>, layout: CardLayout) -> Block {
    Block::Posts {
        mode,
        post_id: None,
        category_id,
        tag_id: None,
        limit: 3,
        layout,
        show_image: false,
        show_excerpt: false,
        show_date: false,
        button_text: "Read on".to_owned(),
    }
}

#[laravel::test]
async fn a_posts_block_can_keep_to_one_category(_app: Application) -> laravel::Result<()> {
    let news = Category::factory().create().await?;
    let in_news = Post::factory().live().create().await?;
    in_news.categories().sync(vec![news.id]).await?;
    let elsewhere = Post::factory().live().create().await?;
    let draft = Post::factory().create().await?;
    draft.categories().sync(vec![news.id]).await?;

    let html = render(vec![posts(PostsMode::Category, Some(news.id), CardLayout::Grid2)]).await?;

    assert!(html.contains(&in_news.title));
    assert!(!html.contains(&elsewhere.title));
    assert!(!html.contains(&draft.title));
    assert!(html.contains("Read on &rarr;"));

    // A category block with no category picked yet renders as nothing rather than everything.
    let html = render(vec![posts(PostsMode::Category, None, CardLayout::List)]).await?;
    assert!(!html.contains(&in_news.title));

    Ok(())
}

#[laravel::test]
async fn related_posts_leave_out_the_post_they_follow(_app: Application) -> laravel::Result<()> {
    let news = Category::factory().create().await?;
    let source = Post::factory().live().create().await?;
    let sibling = Post::factory().live().create().await?;
    source.categories().sync(vec![news.id]).await?;
    sibling.categories().sync(vec![news.id]).await?;

    let html = render(vec![Block::Related {
        post_id: Some(source.id),
        limit: 3,
        heading: String::new(),
        layout: CardLayout::Grid3,
        show_image: false,
        show_excerpt: false,
        show_date: false,
        button_text: String::new(),
    }])
    .await?;

    assert!(html.contains("You may also like"));
    assert!(html.contains(&sibling.title));
    assert!(!html.contains(&source.title));

    Ok(())
}

#[laravel::test]
async fn logo_and_social_blocks_read_the_branding(_app: Application) -> laravel::Result<()> {
    let logo = Image::factory().create().await?;
    let mut config = SiteConfig::load().await?;
    config.branding = Branding {
        logo: Some(logo.id),
        socials: vec![SocialHandle {
            platform: SocialPlatform::Instagram,
            handle: "@ezeh".to_owned(),
        }],
        ..Branding::default()
    };
    config.save().await?;

    let html = render(vec![
        Block::Logo {
            variant: LogoVariant::Logo,
            width: 120,
            align: Align::Center,
            link_url: String::new(),
        },
        Block::Logo {
            variant: LogoVariant::LogoDark,
            width: 120,
            align: Align::Center,
            link_url: String::new(),
        },
        Block::Socials {
            source: SocialSource::Site,
            links: Vec::new(),
            style: SocialStyle::Icons,
            variant: IconVariant::White,
            size: 24,
            align: Align::Center,
        },
        Block::Socials {
            source: SocialSource::Custom,
            links: vec![SocialLink {
                platform: None,
                label: "Our shop".to_owned(),
                url: "https://shop.example.com".to_owned(),
            }],
            style: SocialStyle::Icons,
            variant: IconVariant::Colour,
            size: 24,
            align: Align::Center,
        },
    ])
    .await?;

    assert!(html.contains(&logo.url().await?));
    assert_eq!(html.matches("<img").count(), 2, "the unset dark logo draws nothing");
    assert!(html.contains("https://instagram.com/ezeh"));
    assert!(html.contains("/images/socials/instagram-white.png"));
    assert!(html.contains("Our shop"));

    Ok(())
}

#[laravel::test]
async fn branding_records_its_pictures_and_needs_the_site_gate(app: Application) -> laravel::Result<()> {
    let viewer = admin_with("config.site", GateAccess::View).await?;
    let editor = admin_with("config.site", GateAccess::Modify).await?;
    let logo = Image::factory().create().await?;
    let form = json!({ "logo": logo.id, "socials": [{ "platform": "x", "handle": "@ezeh" }] });

    app.put("/app-splash/branding")
        .acting_as(&viewer)
        .json(form.clone())
        .await
        .assert_forbidden();
    app.put("/app-splash/branding")
        .acting_as(&editor)
        .json(form)
        .await
        .assert_redirect();

    let branding = SiteConfig::load().await?.branding;
    assert_eq!(branding.logo, Some(logo.id));
    assert_eq!(branding.socials[0].url(), "https://x.com/ezeh");
    assert!(
        ImageUsage::first_where(ImageUsage::image_id.eq(logo.id) & ImageUsage::usable_type.eq(Branding::USAGE_TYPE))
            .await?
            .is_some()
    );

    Ok(())
}

async fn welcome_template(blocks: Vec<Block>) -> laravel::Result<EmailTemplate> {
    create!(EmailTemplate {
        name: "Welcome",
        system_email: Some(SystemEmail::Welcome),
        content: Json(EmailContent { blocks }),
        design: Json(EmailDesign::default()),
    })
    .await
}

fn register() -> [(&'static str, &'static str); 5] {
    [
        ("name", "Jane Doe"),
        ("email", "jane@example.com"),
        ("password", "secret123"),
        ("password_confirmation", "secret123"),
        ("agreed_to_terms", "1"),
    ]
}

#[laravel::test]
async fn a_template_on_the_welcome_slot_replaces_the_welcome_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    welcome_template(vec![Block::Paragraph {
        html: "<p>Hello {{user.first_name}}, your code is {{welcome.code}}.</p>".to_owned(),
        align: Align::Left,
        color: None,
    }])
    .await?;

    app.post("/register").form(register()).await.assert_redirect();
    let subject = format!("Welcome to {}", SiteConfig::load().await?.general.name);

    mail.assert_not_sent::<Welcome>();
    mail.assert_sent_where::<SystemMail>(|sent| {
        let html = sent.html().unwrap_or_default();
        sent.has_to("jane@example.com")
            && sent.subject() == subject
            && html.contains("Hello Jane, your code is ")
            && !html.contains("{{welcome.code}}")
            && sent.mailable().slot == SystemEmail::Welcome
    });

    Ok(())
}

#[laravel::test]
async fn an_empty_design_on_a_slot_still_sends_the_built_in_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    welcome_template(Vec::new()).await?;

    app.post("/register").form(register()).await.assert_redirect();

    mail.assert_sent::<Welcome>();
    mail.assert_not_sent::<SystemMail>();

    Ok(())
}

#[laravel::test]
async fn a_slot_has_one_template(app: Application) -> laravel::Result<()> {
    let admin = admin_with("marketing.templates", GateAccess::Full).await?;
    welcome_template(Vec::new()).await?;

    app.post("/app-splash/email-templates")
        .acting_as(&admin)
        .json(json!({
            "name": "Another welcome",
            "system_email": "welcome",
            "content": json!({ "blocks": [] }).to_string(),
            "design": serde_json::to_string(&EmailDesign::default()).unwrap(),
        }))
        .await
        .assert_invalid(&["system_email"]);

    assert!(
        email_templates::system_mail(SystemEmail::InactivityReminder, &admin, &[])
            .await?
            .is_none()
    );

    Ok(())
}
