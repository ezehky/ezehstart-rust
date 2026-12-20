//! The contact form's back end: keep the enquiry, then tell somebody about it.
//!
//! In that order, and the second step may fail. An enquiry is the one thing a visitor can't be
//! asked to send again, so the row is written before any mail is tried, and a mail error is
//! reported against the row rather than shown as a failure that didn't happen.
//!
//! The sender is kept once per address. An application sent without a CV takes the one sent
//! last time; the form never says what is on file, so typing somebody's address in tells a
//! visitor nothing about them.

use laravel::http::UploadedFile;
use laravel::mail;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::storage;

use crate::mail::EnquiryReceived;
use crate::models::{CareerOpening, Enquirer, Enquiry, EnquiryType, SiteConfig};

/// Generous for a person, tight for a script.
const MAX_PER_HOUR: u32 = 5;
/// Private: a CV is personal data that only the enquiries screen hands out.
pub const CV_DISK: &str = "local";
const CV_FOLDER: &str = "enquiries/cv";

pub struct Submission {
    pub name: String,
    pub email: String,
    pub company: Option<String>,
    pub enquiry_type: EnquiryType,
    pub career_opening_id: Option<u64>,
    pub cv_url: Option<String>,
    pub cv_file: Option<UploadedFile>,
    pub description: String,
}

/// Seconds until this address may send again, or `None` while it still may.
pub async fn throttled(ip: &str) -> laravel::Result<Option<u64>> {
    Ok(rate_limit::check(&throttle_key(ip), limit())
        .await?
        .err()
        .map(|error| error.retry_after().as_secs().max(1)))
}

pub async fn submit(submission: Submission, ip: &str) -> laravel::Result<Enquiry> {
    rate_limit::hit(&throttle_key(ip), limit()).await?;

    let kind = submission.enquiry_type;
    // Re-read rather than trusted from the form: a role closed while the page sat open isn't
    // attached...
    let career_opening_id = match (kind.asks_for_role(), submission.career_opening_id) {
        (true, Some(id)) => CareerOpening::query()
            .filter(CareerOpening::id.eq(id) & CareerOpening::active())
            .first()
            .await?
            .map(|opening| opening.id),
        _ => None,
    };

    // Stored under a random name before the row is written, so the row never points at a file
    // that isn't there. The applicant's own name for it is only kept for the download...
    let (mut cv_path, mut cv_name) = match (kind.asks_for_role(), &submission.cv_file) {
        (true, Some(file)) => (
            Some(file.store(CV_FOLDER).disk(CV_DISK).await?),
            Some(file.client_name().chars().take(180).collect::<String>()),
        ),
        _ => (None, None),
    };
    let mut cv_url = submission
        .cv_url
        .filter(|_| kind.asks_for_role())
        .map(|url| url.trim().to_owned())
        .filter(|url| !url.is_empty());

    let mut enquirer = enquirer(&submission.email, &submission.name).await?;
    let mut replaced = None;
    if kind.asks_for_role() {
        if cv_path.is_some() && enquirer.cv_path != cv_path {
            replaced = enquirer.cv_path.clone();
        }
        cv_path = cv_path.or_else(|| enquirer.cv_path.clone());
        cv_name = cv_name.or_else(|| enquirer.cv_name.clone());
        cv_url = cv_url.or_else(|| enquirer.cv_url.clone());

        update!(enquirer {
            cv_path: cv_path.clone(),
            cv_name: cv_name.clone(),
            cv_url: cv_url.clone(),
        })
        .await?;
    }

    let enquiry = create!(Enquiry {
        enquirer_id: enquirer.id,
        career_opening_id,
        cv_name: cv_path.as_ref().and(cv_name),
        cv_path,
        cv_url,
        company: submission
            .company
            .filter(|_| !kind.asks_for_role())
            .map(|company| company.trim().to_owned())
            .filter(|company| !company.is_empty()),
        description: submission.description.trim(),
        ip_address: Some(ip.to_owned()),
        enquiry_type: kind,
    })
    .await?;

    // The CV this one replaced goes only once nothing points at it: an earlier application
    // keeps the file it was sent with...
    prune_cv(replaced.as_deref()).await?;
    notify(&enquiry, &enquirer).await;

    Ok(enquiry)
}

/// Tell the site's contact address. The enquiry is already safe whatever happens here.
pub async fn notify(enquiry: &Enquiry, enquirer: &Enquirer) -> bool {
    let sent = async || -> laravel::Result<bool> {
        let config = SiteConfig::load().await?;
        let recipient = config.general.email.trim().to_owned();
        if recipient.is_empty() {
            tracing::warn!(
                enquiry = enquiry.id,
                "enquiry stored without a notice: no contact address is set"
            );
            return Ok(false);
        }
        let role = match enquiry.career_opening_id {
            Some(id) => CareerOpening::find(id).await?.map(|opening| opening.title),
            None => None,
        };

        mail::to(recipient.as_str())
            .send(EnquiryReceived {
                app_name: config.general.name,
                name: enquirer.name.clone(),
                email: enquirer.email.clone(),
                kind: enquiry.enquiry_type.label().to_owned(),
                company: enquiry.company.clone(),
                role,
                cv_url: enquiry.cv_url.clone(),
                has_cv_file: enquiry.has_cv_file(),
                description: enquiry.description.clone(),
                url: laravel::url::to(&format!("/app-splash/enquiries/{}", enquiry.id)).to_string(),
            })
            .await?;
        update!(Enquiry::query().filter(Enquiry::id.eq(enquiry.id)) {
            notified_at: Some(laravel::now()),
        })
        .await?;

        Ok(true)
    };

    match sent().await {
        Ok(sent) => sent,
        Err(error) => {
            laravel::report(error);
            false
        }
    }
}

/// Delete an enquiry and, once nothing else needs it, its CV. The person goes with their last
/// enquiry: an address and a CV kept for nobody's enquiry are kept for no reason.
pub async fn delete(enquiry: Enquiry) -> laravel::Result<()> {
    let enquirer = Enquirer::find(enquiry.enquirer_id).await?;
    let mut paths = vec![enquiry.cv_path.clone()];
    enquiry.delete().await?;

    if let Some(enquirer) = enquirer
        && !Enquiry::query()
            .filter(Enquiry::enquirer_id.eq(enquirer.id))
            .exists()
            .await?
    {
        paths.push(enquirer.cv_path.clone());
        enquirer.delete().await?;
    }

    let mut seen = Vec::new();
    for path in paths.into_iter().flatten() {
        if !seen.contains(&path) {
            prune_cv(Some(&path)).await?;
            seen.push(path);
        }
    }

    Ok(())
}

/// The sender behind an address, made the first time it writes and given its latest name
/// after. Compared lower-cased: two spellings of one inbox are one person.
async fn enquirer(email: &str, name: &str) -> laravel::Result<Enquirer> {
    let email = email.trim().to_lowercase();
    let name = name.trim();

    let mut enquirer = Enquirer::first_or_create(
        Enquirer::email.eq(&email),
        create!(Enquirer {
            name: name,
            email: &email,
        }),
    )
    .await?;
    if enquirer.name != name {
        update!(enquirer { name: name }).await?;
    }

    Ok(enquirer)
}

/// Remove a CV once no enquiry and no enquirer points at it.
async fn prune_cv(path: Option<&str>) -> laravel::Result<()> {
    let Some(path) = path else {
        return Ok(());
    };
    let in_use = Enquiry::query().filter(Enquiry::cv_path.eq(path)).exists().await?
        || Enquirer::query().filter(Enquirer::cv_path.eq(path)).exists().await?;
    if !in_use {
        storage::disk(CV_DISK)?.delete(path).await?;
    }

    Ok(())
}

fn throttle_key(ip: &str) -> String {
    format!("enquiry:{ip}")
}

fn limit() -> Limit {
    Limit::per(MAX_PER_HOUR, 1.hours())
}
