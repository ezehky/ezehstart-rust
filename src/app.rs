use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::validation::PasswordRule;
use laravel::{Application, inertia, model};

use crate::actions::mail_delivery::{self, SiteTransport};
use crate::actions::social_accounts;
use crate::http::middleware::HandleInertiaRequests;
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        // Every email goes through the provider picked on Email settings > Delivery...
        .with_config(|config, _| {
            config
                .mail
                .add_mailer(mail_delivery::MAILER, MailerConfig::custom(mail_delivery::MAILER));
            config.mail.default = mail_delivery::MAILER.to_owned();
        })
        .with_services(|app| {
            app.instance(PasswordRule::min(8).letters().numbers());
            app.mail()
                .extend(mail_delivery::MAILER, async |_app, _mailer| Ok(SiteTransport));
            app.social().extend("facebook", |_| social_accounts::Facebook);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests));
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
