//! Where outgoing mail goes. Every email is sent through the `site` mailer, which reads the
//! provider picked on Email settings > Delivery at send time, so a change there applies to the
//! next email without a restart. A provider missing its `.env` keys is never used: mail goes to
//! the log until it's ready, so nothing is lost and nothing leaves the server by accident.
//!
//! Resend and Brevo are called over plain HTTP, the way the payment vendors are; SMTP covers
//! every other service. The transports only translate: what to send was settled by the mailable.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use laravel::http::client;
use laravel::mail::{self, Address, Email, Message, SentMessage, Transport};
use laravel::prelude::*;
use serde_json::{Map, Value, json};

use crate::config::services::MailKeys;
use crate::models::{MailProvider, Sender, SiteConfig};

pub const MAILER: &str = "site";

pub fn keys() -> MailKeys {
    laravel::config().section::<MailKeys>().clone()
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}

/// The `.env` entries a provider needs and doesn't have.
pub fn missing_env(provider: MailProvider) -> Vec<&'static str> {
    let keys = keys();
    let required: Vec<(&'static str, bool)> = match provider {
        MailProvider::Log => Vec::new(),
        MailProvider::Resend => vec![("RESEND_API_KEY", filled(&keys.resend_key).is_some())],
        MailProvider::Brevo => vec![("BREVO_API_KEY", filled(&keys.brevo_key).is_some())],
        MailProvider::Smtp => vec![
            ("MAIL_HOST", filled(&keys.smtp_host).is_some()),
            ("MAIL_PORT", keys.smtp_port.is_some()),
        ],
    };

    required
        .into_iter()
        .filter(|(_, present)| !present)
        .map(|(name, _)| name)
        .collect()
}

/// Worth naming on the screen, though a provider works without them.
pub fn optional_env(provider: MailProvider) -> &'static [&'static str] {
    match provider {
        MailProvider::Smtp => &["MAIL_USERNAME", "MAIL_PASSWORD", "MAIL_SCHEME"],
        _ => &[],
    }
}

pub fn is_ready(provider: MailProvider) -> bool {
    missing_env(provider).is_empty()
}

/// What mail actually goes through: the pick, or the log while the pick is missing its keys.
pub fn active(config: &SiteConfig) -> MailProvider {
    let picked = config.mail.provider;

    if is_ready(picked) { picked } else { MailProvider::Log }
}

pub fn is_email(value: &str) -> bool {
    let value = value.trim();

    match value.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !value
                    .chars()
                    .any(|c| c.is_whitespace() || c == '<' || c == '>' || c == ',')
                && !domain.contains('@')
        }
        None => false,
    }
}

/// The bare domain of the custom sender, from the address the Sender tab stores.
pub fn custom_domain(config: &SiteConfig) -> Option<String> {
    let from = config.mail.custom.from.trim();
    let domain = from
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    (!domain.is_empty() && domain.contains('.')).then_some(domain)
}

/// Who an email comes from and where replies go, once the Sender tab has had its say.
///
/// Only an email left on MAIL_FROM_ADDRESS takes the site's sender: one whose mailable named its
/// own (a campaign's chosen sender, say) keeps it.
pub fn envelope(config: &SiteConfig, email: &Email) -> (Address, Vec<Address>) {
    let fallback = &laravel::config().mail.from;
    let sender = &config.mail.sender;

    if !email.from().email().eq_ignore_ascii_case(fallback.email()) {
        return (email.from().clone(), email.reply_to().to_vec());
    }

    let name = non_empty(&sender.from_name)
        .or_else(|| non_empty(&config.general.name))
        .or(fallback.name())
        .map(str::to_owned);
    let from = match is_email(&sender.from) {
        true => with_name(Address::new(sender.from.trim()), name.clone()),
        false => with_name(Address::new(fallback.email()), name.clone()),
    };

    let mut reply_to = email.reply_to().to_vec();
    if reply_to.is_empty()
        && let Some(address) = reply_address(sender, name)
    {
        reply_to.push(address);
    }

    (from, reply_to)
}

fn reply_address(sender: &Sender, from_name: Option<String>) -> Option<Address> {
    is_email(&sender.reply_to).then(|| {
        let name = non_empty(&sender.reply_to_name).map(str::to_owned).or(from_name);

        with_name(Address::new(sender.reply_to.trim()), name)
    })
}

fn non_empty(value: &str) -> Option<&str> {
    Some(value.trim()).filter(|value| !value.is_empty())
}

fn with_name(address: Address, name: Option<String>) -> Address {
    match name {
        Some(name) => address.with_name(name),
        None => address,
    }
}

/// The mailer every email goes through; see the module notes.
pub struct SiteTransport;

impl Transport for SiteTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        // A site whose settings can't be read still sends; it just can't know a provider was picked.
        let config = SiteConfig::load().await.unwrap_or_default();

        deliver(&config, active(&config), email).await
    }
}

pub async fn deliver(config: &SiteConfig, provider: MailProvider, email: &Email) -> laravel::Result<SentMessage> {
    let (from, reply_to) = envelope(config, email);

    match provider {
        MailProvider::Log => Ok(log(&from, email)),
        MailProvider::Resend => resend(&from, &reply_to, email).await,
        MailProvider::Brevo => brevo(&from, &reply_to, email).await,
        MailProvider::Smtp => smtp(&from, &reply_to, email).await,
    }
}

/// Sent, not queued, through the provider being looked at rather than the saved one, so an
/// admin can try a provider before switching to it. The error is the provider's own answer.
pub async fn send_test(config: &SiteConfig, provider: MailProvider, to: &str) -> Result<(), String> {
    let missing = missing_env(provider);
    if !missing.is_empty() {
        return Err(format!("Missing in .env: {}.", missing.join(", ")));
    }

    let site = non_empty(&config.general.name).unwrap_or("the site").to_owned();
    let message = Message::new()
        .to(to)
        .subject(format!("Test email via {}", provider.label()))
        .text(format!(
            "This is a test from {site}, sent through {}. If it arrived, email is set up.",
            provider.label()
        ));
    let email = mail::render(message).map_err(|error| error.to_string())?;

    deliver(config, provider, &email)
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn formatted(address: &Address) -> String {
    match address.name().filter(|name| !name.is_empty()) {
        Some(name) => format!("{name} <{}>", address.email()),
        None => address.email().to_owned(),
    }
}

fn log(from: &Address, email: &Email) -> SentMessage {
    let to: Vec<String> = email.to().iter().map(formatted).collect();

    tracing::info!(
        target: "mail",
        from = %formatted(from),
        to = %to.join(", "),
        subject = email.subject(),
        text = email.text().unwrap_or_default(),
        "Mail written to the log",
    );
    tracing::debug!(target: "mail", html = email.html().unwrap_or_default(), "Mail HTML");

    SentMessage::new(email.id())
}

struct Part {
    name: String,
    content: Vec<u8>,
    mime_type: String,
    content_id: Option<String>,
}

async fn attachments(email: &Email) -> laravel::Result<Vec<Part>> {
    let mut parts = Vec::new();

    for attachment in email.attachments() {
        parts.push(Part {
            name: attachment.file_name().to_owned(),
            content: attachment.bytes().await?.to_vec(),
            mime_type: attachment.mime_type().to_owned(),
            content_id: attachment.content_id().map(str::to_owned),
        });
    }

    Ok(parts)
}

fn custom_headers(email: &Email) -> Option<Value> {
    let headers: Map<String, Value> = email
        .headers()
        .iter()
        .map(|(name, value)| (name.clone(), Value::String(value.clone())))
        .collect();

    (!headers.is_empty()).then_some(Value::Object(headers))
}

/// Drops what is empty, so a provider never sees a null where it expects a field or nothing.
fn compact(payload: Value) -> Value {
    match payload {
        Value::Object(fields) => Value::Object(
            fields
                .into_iter()
                .filter(|(_, value)| match value {
                    Value::Null => false,
                    Value::String(text) => !text.is_empty(),
                    Value::Array(items) => !items.is_empty(),
                    _ => true,
                })
                .collect(),
        ),
        other => other,
    }
}

fn refused(provider: MailProvider, response: &client::Response) -> laravel::Error {
    let body: Value = response.json().unwrap_or_default();
    let message = [&body["message"], &body["error"]["message"], &body["error"]]
        .into_iter()
        .find_map(|value| value.as_str().filter(|message| !message.is_empty()))
        .map(str::to_owned)
        .unwrap_or_else(|| response.text().chars().take(300).collect());

    laravel::Error::msg(format!(
        "{} refused the email ({}): {message}",
        provider.label(),
        response.status().as_u16()
    ))
}

async fn resend(from: &Address, reply_to: &[Address], email: &Email) -> laravel::Result<SentMessage> {
    let list = |addresses: &[Address]| addresses.iter().map(formatted).collect::<Vec<_>>();
    let files: Vec<Value> = attachments(email)
        .await?
        .into_iter()
        .map(|file| {
            compact(json!({
                "filename": file.name,
                "content": STANDARD.encode(&file.content),
                "content_type": file.mime_type,
                "content_id": file.content_id,
            }))
        })
        .collect();
    let tags: Vec<Value> = email
        .tags()
        .iter()
        .map(|(name, value)| json!({ "name": name, "value": value }))
        .collect();

    let payload = compact(json!({
        "from": formatted(from),
        "to": list(email.to()),
        "cc": list(email.cc()),
        "bcc": list(email.bcc()),
        "reply_to": list(reply_to),
        "subject": email.subject(),
        "html": email.html(),
        "text": email.text(),
        "headers": custom_headers(email),
        "attachments": files,
        "tags": tags,
    }));

    let response = client::post("https://api.resend.com/emails")
        .token(filled(&keys().resend_key).unwrap_or_default())
        .accept_json()
        .header("Idempotency-Key", email.id())
        .timeout(20.seconds())
        .json(payload)
        .await?;

    if !response.successful() {
        return Err(refused(MailProvider::Resend, &response));
    }

    let body: Value = response.json().unwrap_or_default();

    Ok(SentMessage::new(body["id"].as_str().unwrap_or(email.id())))
}

async fn brevo(from: &Address, reply_to: &[Address], email: &Email) -> laravel::Result<SentMessage> {
    // Brevo rejects a null name, so a nameless address goes as the address alone.
    let person = |address: &Address| match address.name().filter(|name| !name.is_empty()) {
        Some(name) => json!({ "email": address.email(), "name": name }),
        None => json!({ "email": address.email() }),
    };
    let people = |addresses: &[Address]| addresses.iter().map(person).collect::<Vec<_>>();
    let files: Vec<Value> = attachments(email)
        .await?
        .into_iter()
        .map(|file| json!({ "name": file.name, "content": STANDARD.encode(&file.content) }))
        .collect();

    let payload = compact(json!({
        "sender": person(from),
        "to": people(email.to()),
        "cc": people(email.cc()),
        "bcc": people(email.bcc()),
        // Brevo takes one reply-to.
        "replyTo": reply_to.first().map(person),
        "subject": email.subject(),
        "htmlContent": email.html(),
        "textContent": email.text(),
        "headers": custom_headers(email),
        "attachment": files,
    }));

    let response = client::post("https://api.brevo.com/v3/smtp/email")
        .header("api-key", filled(&keys().brevo_key).unwrap_or_default())
        .accept_json()
        .timeout(20.seconds())
        .json(payload)
        .await?;

    if !response.successful() {
        return Err(refused(MailProvider::Brevo, &response));
    }

    let body: Value = response.json().unwrap_or_default();

    Ok(SentMessage::new(body["messageId"].as_str().unwrap_or(email.id())))
}

fn mailbox(address: &Address) -> laravel::Result<lettre::message::Mailbox> {
    let email = address
        .email()
        .parse::<lettre::Address>()
        .map_err(|error| laravel::Error::msg(format!("{} is not an address SMTP accepts: {error}", address.email())))?;

    Ok(lettre::message::Mailbox::new(
        address.name().filter(|name| !name.is_empty()).map(str::to_owned),
        email,
    ))
}

fn smtp_message(
    from: &Address,
    reply_to: &[Address],
    email: &Email,
    files: Vec<Part>,
) -> laravel::Result<lettre::Message> {
    use lettre::message::header::{ContentType, HeaderName, HeaderValue};
    use lettre::message::{Attachment, MultiPart, SinglePart};

    let domain = from.email().rsplit('@').next().unwrap_or("localhost");
    let mut builder = lettre::Message::builder()
        .from(mailbox(from)?)
        .subject(email.subject())
        .message_id(Some(format!("<{}@{domain}>", email.id())));

    for address in email.to() {
        builder = builder.to(mailbox(address)?);
    }
    for address in email.cc() {
        builder = builder.cc(mailbox(address)?);
    }
    for address in email.bcc() {
        builder = builder.bcc(mailbox(address)?);
    }
    for address in reply_to {
        builder = builder.reply_to(mailbox(address)?);
    }
    for (name, value) in email.headers() {
        let name =
            HeaderName::new_from_ascii(name.clone()).map_err(|_| laravel::Error::msg(format!("Bad header {name}")))?;
        builder = builder.raw_header(HeaderValue::new(name, value.clone()));
    }

    let mut body = MultiPart::alternative().singlepart(SinglePart::plain(email.text().unwrap_or_default().to_owned()));
    if let Some(html) = email.html() {
        body = body.singlepart(SinglePart::html(html.to_owned()));
    }

    let mut parts = MultiPart::mixed().multipart(body);
    for file in files {
        let content_type = ContentType::parse(&file.mime_type)
            .unwrap_or_else(|_| ContentType::parse("application/octet-stream").unwrap());
        let attachment = match file.content_id {
            Some(id) => Attachment::new_inline(id),
            None => Attachment::new(file.name),
        };
        parts = parts.singlepart(attachment.body(file.content, content_type));
    }

    builder
        .multipart(parts)
        .map_err(|error| laravel::Error::msg(format!("The email could not be built for SMTP: {error}")))
}

async fn smtp(from: &Address, reply_to: &[Address], email: &Email) -> laravel::Result<SentMessage> {
    use lettre::transport::smtp::authentication::Credentials;
    use lettre::transport::smtp::client::{Tls, TlsParameters};
    use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

    let keys = keys();
    let host = filled(&keys.smtp_host).unwrap_or_default().to_owned();
    let port = keys.smtp_port.unwrap_or(587);
    let implicit = port == 465 || filled(&keys.smtp_scheme).is_some_and(|scheme| scheme.eq_ignore_ascii_case("smtps"));

    let message = smtp_message(from, reply_to, email, attachments(email).await?)?;
    let tls = TlsParameters::new(host.clone())
        .map_err(|error| laravel::Error::msg(format!("SMTP could not set up TLS for {host}: {error}")))?;

    let mut transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host)
        .port(port)
        .tls(if implicit {
            Tls::Wrapper(tls)
        } else {
            Tls::Opportunistic(tls)
        })
        .timeout(Some(Duration::from_secs(20)));
    if let Some(username) = filled(&keys.smtp_username) {
        transport = transport.credentials(Credentials::new(
            username.to_owned(),
            keys.smtp_password.clone().unwrap_or_default(),
        ));
    }

    transport
        .build()
        .send(message)
        .await
        .map_err(|error| laravel::Error::msg(format!("SMTP refused the email: {error}")))?;

    Ok(SentMessage::new(email.id()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_loosely() {
        assert!(is_email("hello@example.com"));
        assert!(!is_email("hello@example"));
        assert!(!is_email("hello example@x.com"));
        assert!(!is_email("@example.com"));
    }

    #[test]
    fn the_custom_domain_is_read_from_a_url() {
        let mut config = SiteConfig::default();
        config.mail.custom.from = "https://www.Example.com/path".to_owned();

        assert_eq!(custom_domain(&config).as_deref(), Some("example.com"));
    }
}
