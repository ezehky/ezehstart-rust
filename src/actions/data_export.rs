//! Everything an account holder is entitled to a copy of, as one JSON document: the companion
//! to account deletion. One nested document rather than a spreadsheet, because an account is
//! several shapes at once (a profile, a ledger, a consent history, two library indexes).
//!
//! What is left out is as much the point: the password hash and its history, the two-factor
//! secret and recovery codes, passkey credentials, remember tokens and the admin gate map are
//! about the account without belonging to the person, and in a file that leaves the site they
//! only widen what one lost copy costs.

use std::collections::BTreeMap;

use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::{currencies, ledger, media_folders, notifications};
use crate::models::{
    ActivityAction, ActivityLog, Country, Currency, Image, NewsletterSubscriber, Notification, NotificationType,
    Passkey, Policy, Region, SiteConfig, Subscription, SubscriptionPlan, Transaction, User, UserConnectedAccount,
    UserConsent, UserProfile, UserTwoFactor, Video,
};

/// Audit entries the document carries. An old account holds thousands, and the file has to be
/// one somebody can open; the cap is stated in it, so nobody takes a cut list for the whole.
pub const ACTIVITY_LIMIT: u64 = 500;

pub async fn build(user: &User) -> laravel::Result<Value> {
    let config = SiteConfig::load().await?;

    Ok(json!({
        "export": {
            "generated_at": laravel::now(),
            "site": config.general.name,
            "notice": "Security material (your password and its history, your two-factor secret and recovery codes, and your passkey credentials) is deliberately not included.",
        },
        "account": account(user).await?,
        "profile": profile(user).await?,
        "security": security(user).await?,
        "consents": consents(user).await?,
        "notification_settings": notification_settings(user).await?,
        "notifications": user_notifications(user).await?,
        "newsletter": newsletter(user).await?,
        "subscriptions": subscriptions(user).await?,
        "transactions": transactions(user).await?,
        "images": images(user).await?,
        "videos": videos(user).await?,
        "activity": activity(user).await?,
    }))
}

/// What the page promises the file holds, counted from the same tables the document reads.
pub async fn contents(user: &User) -> laravel::Result<Vec<(&'static str, u64)>> {
    Ok(vec![
        ("Account and profile", 1),
        ("Policy agreements", user.consents().count().await?),
        ("Notifications", own_notifications(user).count().await?),
        (
            "Subscriptions",
            Subscription::query()
                .filter(Subscription::user_id.eq(user.id))
                .count()
                .await?,
        ),
        ("Transactions", user.transactions().count().await?),
        ("Images", user.images().count().await?),
        ("Videos", user.videos().count().await?),
        ("Activity entries", user.activity_logs().count().await?),
    ])
}

/// The site, the account and the day it was taken, so two copies never share a name.
pub fn filename(user: &User, site: &str) -> String {
    format!(
        "{}-{}.json",
        media_folders::slug(&format!("{site} {} data", user.name)),
        laravel::time::today()
    )
}

/// The file, pretty-printed: the person opening it is a person.
pub async fn download(user: &User, request: &Request) -> laravel::Result<String> {
    let document = build(user).await?;

    ActivityLog::entry(ActivityAction::DataExport, "Downloaded a copy of their data.")
        .by(user)
        .from(request)
        .save()
        .await?;

    Ok(serde_json::to_string_pretty(&document)?)
}

async fn account(user: &User) -> laravel::Result<Value> {
    let currency = match user.currency_id {
        Some(id) => Currency::find(id).await?.map(|currency| currency.code),
        None => None,
    };

    Ok(json!({
        "name": user.name,
        "email": user.email,
        "phone_number": user.phone_number,
        "timezone": user.timezone,
        "display_currency": currency,
        "workspace": user.user_type,
        "status": user.status,
        "email_verified_at": user.email_verified_at,
        "last_seen_at": user.last_seen_at,
        "joined_at": user.created_at,
        "deletion_requested_at": user.deletion_requested_at,
        "deletion_scheduled_at": user.deletion_scheduled_at,
    }))
}

async fn profile(user: &User) -> laravel::Result<Option<Value>> {
    let Some(profile) = UserProfile::first_where(UserProfile::user_id.eq(user.id)).await? else {
        return Ok(None);
    };
    let country = match profile.country_id {
        Some(id) => Country::find(id).await?.map(|country| country.name),
        None => None,
    };
    let region = match profile.region_id {
        Some(id) => Region::find(id).await?.map(|region| region.name),
        None => None,
    };

    Ok(Some({
        json!({
            "gender": profile.gender,
            "country": country,
            "region": region,
            "city": profile.city,
            "work": profile.work,
            "bio": profile.bio,
        })
    }))
}

/// Which ways in the account has, never the material behind them.
async fn security(user: &User) -> laravel::Result<Value> {
    let two_factor = UserTwoFactor::first_where(UserTwoFactor::user_id.eq(user.id)).await?;
    let passkeys: Vec<Value> = Passkey::query()
        .filter(Passkey::user_id.eq(user.id))
        .latest(Passkey::created_at)
        .get()
        .await?
        .into_iter()
        .map(|passkey| json!({ "name": passkey.name, "added_at": passkey.created_at, "last_used_at": passkey.last_used_at }))
        .collect();
    let connected_accounts: Vec<Value> = UserConnectedAccount::query()
        .filter(UserConnectedAccount::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|connection| {
            json!({
                "provider": connection.provider.label(),
                "nickname": connection.nickname,
                "email": connection.email,
                "connected_at": connection.created_at,
                "last_used_at": connection.last_used_at,
            })
        })
        .collect();

    Ok(json!({
        "two_factor_enabled": two_factor.as_ref().is_some_and(UserTwoFactor::is_confirmed),
        "passkeys": passkeys,
        "connected_accounts": connected_accounts,
    }))
}

/// The IP address and browser are kept: they are the evidence the consent was given, and what
/// was recorded about somebody is part of what they are owed.
async fn consents(user: &User) -> laravel::Result<Vec<Value>> {
    let consents = UserConsent::query()
        .filter(UserConsent::user_id.eq(user.id))
        .latest(UserConsent::accepted_at)
        .get()
        .await?;
    let policy_ids: Vec<u64> = consents.iter().map(|consent| consent.policy_id).collect();
    let policies: BTreeMap<u64, Policy> = match policy_ids.is_empty() {
        true => BTreeMap::new(),
        false => Policy::query()
            .filter(Policy::id.is_in(policy_ids))
            .get()
            .await?
            .into_iter()
            .map(|policy| (policy.id, policy))
            .collect(),
    };

    Ok(consents
        .into_iter()
        .map(|consent| {
            let policy = policies.get(&consent.policy_id);
            json!({
                "policy": policy.map(|policy| policy.title.clone()),
                "version": policy.map(|policy| policy.version.clone()),
                "accepted_at": consent.accepted_at,
                "ip_address": consent.ip_address,
                "user_agent": consent.user_agent,
            })
        })
        .collect())
}

/// Every type on offer with the switch as it stands, default included, rather than only the
/// rows an account happened to save.
async fn notification_settings(user: &User) -> laravel::Result<Vec<Value>> {
    let mut settings = Vec::new();

    for notification_type in NotificationType::offered().await? {
        settings.push(json!({
            "type": notification_type.title,
            "enabled": notifications::accepts(user.id, &notification_type).await?,
        }));
    }

    Ok(settings)
}

async fn user_notifications(user: &User) -> laravel::Result<Vec<Value>> {
    Ok(own_notifications(user)
        .latest(Notification::created_at)
        .get()
        .await?
        .into_iter()
        .map(|notification| {
            json!({
                "topic": notification.topic,
                "message": notification.message,
                "read_at": notification.read_at,
                "created_at": notification.created_at,
            })
        })
        .collect())
}

/// The list is kept by address, so a sign-up made before the account existed counts too.
async fn newsletter(user: &User) -> laravel::Result<Option<Value>> {
    let subscriber = NewsletterSubscriber::query()
        .filter(NewsletterSubscriber::user_id.eq(user.id) | NewsletterSubscriber::email.eq(&user.email))
        .first()
        .await?;

    Ok(subscriber.map(|subscriber| {
        json!({
            "email": subscriber.email,
            "subscribed": subscriber.subscribed(),
            "signed_up_at": subscriber.created_at,
            "unsubscribed_at": subscriber.unsubscribed_at,
        })
    }))
}

async fn subscriptions(user: &User) -> laravel::Result<Vec<Value>> {
    let mut rows = Vec::new();

    for subscription in Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .latest(Subscription::created_at)
        .get()
        .await?
    {
        let plan = SubscriptionPlan::find(subscription.subscription_plan_id).await?;
        rows.push(json!({
            "plan": plan.map(|plan| plan.name),
            "status": subscription.status,
            "trial": subscription.is_trial(),
            "amount": ledger::money(subscription.amount as i64),
            "currency": subscription.currency,
            "billing_interval": subscription.billing_interval,
            "current_period_ends_at": subscription.current_period_ends_at,
            "cancelled_at": subscription.cancelled_at,
            "ended_at": subscription.ended_at,
            "started_at": subscription.created_at,
        }));
    }

    Ok(rows)
}

/// Plain amounts in the currency the ledger is kept in, never a formatted string with a symbol.
async fn transactions(user: &User) -> laravel::Result<Vec<Value>> {
    let currency = currencies::default_code().await?;

    Ok(Transaction::query()
        .filter(Transaction::user_id.eq(user.id))
        .latest(Transaction::created_at)
        .get()
        .await?
        .into_iter()
        .map(|transaction| {
            json!({
                "reference": transaction.reference,
                "type": transaction.transaction_type,
                "group": transaction.transaction_group,
                "wallet": transaction.transaction_wallet,
                "via": transaction.via,
                "amount": ledger::money(transaction.amount as i64),
                "currency": currency,
                "status": transaction.status,
                "description": transaction.description,
                "created_at": transaction.created_at,
            })
        })
        .collect())
}

/// The record of each upload, not the file: the holder already has those.
async fn images(user: &User) -> laravel::Result<Vec<Value>> {
    let mut rows = Vec::new();

    for image in Image::query()
        .filter(Image::user_id.eq(user.id))
        .latest(Image::created_at)
        .get()
        .await?
    {
        rows.push(json!({
            "title": image.title,
            "url": image.url().await?,
            "alt_text": image.alt_text,
            "visibility": image.visibility,
            "bytes": image.size,
            "uploaded_at": image.created_at,
        }));
    }

    Ok(rows)
}

/// A video is the provider and its id; the player address is rebuilt from the pair.
async fn videos(user: &User) -> laravel::Result<Vec<Value>> {
    Ok(Video::query()
        .filter(Video::user_id.eq(user.id))
        .latest(Video::created_at)
        .get()
        .await?
        .into_iter()
        .map(|video| {
            json!({
                "title": video.title,
                "provider": video.provider.label(),
                "video_id": video.video_id,
                "description": video.description,
                "visibility": video.visibility,
                "added_at": video.created_at,
            })
        })
        .collect())
}

async fn activity(user: &User) -> laravel::Result<Value> {
    let total = user.activity_logs().count().await?;
    let entries: Vec<Value> = ActivityLog::query()
        .filter(ActivityLog::user_id.eq(user.id))
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .limit(ACTIVITY_LIMIT)
        .get()
        .await?
        .into_iter()
        .map(|entry| {
            json!({
                "action": entry.action,
                "description": entry.description,
                "ip_address": entry.ip_address,
                "at": entry.created_at,
            })
        })
        .collect();

    Ok(json!({
        "total_entries": total,
        "included": entries.len(),
        "note": (total > ACTIVITY_LIMIT).then(|| format!("Showing the most recent {ACTIVITY_LIMIT} of {total} entries.")),
        "entries": entries,
    }))
}

fn own_notifications(user: &User) -> laravel::db::Builder<Notification> {
    Notification::query().filter(Notification::user_id.eq(user.id))
}
