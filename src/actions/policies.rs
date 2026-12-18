use laravel::db;
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::stream::TryStreamExt;
use serde::Serialize;

use crate::actions::account_deletion::format_date;
use crate::mail::PolicyUpdated;
use crate::models::{Policy, PolicyStatus, PolicyType, SiteConfig, User, UserConsent, UserStatus, UserType};

/// The version of a policy in force, if any.
pub async fn current(policy_type: PolicyType) -> laravel::Result<Option<Policy>> {
    Policy::query()
        .filter(Policy::policy_type.eq(policy_type) & Policy::is_live())
        .order_by(Policy::effective_at.desc())
        .order_by(Policy::id.desc())
        .first()
        .await
}

/// An earlier version stays readable, because a consent record points at it. A draft never is.
pub async fn version(policy_type: PolicyType, version: &str) -> laravel::Result<Option<Policy>> {
    Policy::query()
        .filter(
            Policy::policy_type.eq(policy_type) & Policy::version.eq(version) & Policy::status.ne(PolicyStatus::Draft),
        )
        .first()
        .await
}

/// Every policy in force that an account has to accept.
pub async fn requiring_consent() -> laravel::Result<Vec<Policy>> {
    let mut policies = Vec::new();

    for policy_type in PolicyType::ALL {
        if let Some(policy) = current(policy_type).await?.filter(|policy| policy.requires_consent) {
            policies.push(policy);
        }
    }

    Ok(policies)
}

/// The policies in force a member hasn't accepted: non-empty again after a new version is published.
pub async fn outstanding_for(user: &User) -> laravel::Result<Vec<Policy>> {
    let accepted: Vec<u64> = UserConsent::query()
        .filter(UserConsent::user_id.eq(user.id))
        .get()
        .await?
        .into_iter()
        .map(|consent| consent.policy_id)
        .collect();

    Ok(requiring_consent()
        .await?
        .into_iter()
        .filter(|policy| !accepted.contains(&policy.id))
        .collect())
}

/// Record acceptance of each policy, once: the unique pair makes a repeat a no-op.
pub async fn accept(user: &User, policies: &[Policy], request: &Request) -> laravel::Result<()> {
    let user_agent: Option<String> = request
        .header("user-agent")
        .map(|agent| agent.chars().take(500).collect());

    for policy in policies {
        db::table("user_consents")
            .insert_or_ignore([db::values! {
                user_id: user.id,
                policy_id: policy.id,
                accepted_at: laravel::now().timestamp(),
                ip_address: request.ip().to_string(),
                user_agent: user_agent.clone(),
            }])
            .await?;
    }

    Ok(())
}

/// Whole numbers only: a point release invites the idea that a small change needs no fresh consent.
pub async fn next_version(policy_type: PolicyType) -> laravel::Result<String> {
    let latest = Policy::query()
        .filter(Policy::policy_type.eq(policy_type))
        .order_by(Policy::id.desc())
        .first()
        .await?;

    Ok(match latest {
        Some(policy) => {
            let major = policy
                .version
                .split('.')
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .unwrap_or(0);
            format!("{}.0", major + 1)
        }
        None => "1.0".to_owned(),
    })
}

/// Put a draft in force now and archive the version it replaces.
pub async fn publish(policy: &mut Policy) -> laravel::Result<()> {
    let superseded = current(policy.policy_type).await?;

    db::transaction(async |_| {
        update!(policy {
            status: PolicyStatus::Published,
            effective_at: laravel::now().timestamp(),
        })
        .await?;

        if let Some(mut superseded) = superseded {
            update!(superseded {
                status: PolicyStatus::Archived
            })
            .await?;
        }

        Ok(())
    })
    .await
}

/// Who hears of a published policy: every active member. A change to the terms is a notice
/// about the service itself, so no email preference is consulted.
fn recipients() -> db::Builder {
    db::table("users")
        .filter(db::col("user_type").eq(UserType::User))
        .filter(db::col("status").eq(UserStatus::Active))
        .filter(db::col("deleted_at").is_null())
}

/// Hand the notice to a queued job, so the admin isn't kept waiting on a long member list.
/// Returns how many it is going to.
pub async fn email_members(policy: &Policy) -> laravel::Result<u64> {
    let count = recipients().count().await?;

    NotifyMembersOfPolicy { policy_id: policy.id }.dispatch().await?;

    Ok(count)
}

/// One queued email per member, so a bad address costs nobody else theirs.
#[derive(Queueable)]
pub struct NotifyMembersOfPolicy {
    pub policy_id: u64,
}

#[job]
impl NotifyMembersOfPolicy {
    async fn handle(self) -> laravel::Result<()> {
        let policy = Policy::find_or_fail(self.policy_id).await?;
        let app_name = SiteConfig::load().await?.general.name;
        let url = laravel::url::to(&policy.url());
        let date = format_date(policy.effective_at.unwrap_or_else(|| laravel::now().timestamp()));
        let mut pages = recipients().chunk_by_id::<User>(200, "id");

        while let Some(members) = pages.try_next().await? {
            for member in members {
                let notice = PolicyUpdated {
                    app_name: app_name.clone(),
                    name: member.name.clone(),
                    title: policy.title.clone(),
                    intro: policy.intro.clone(),
                    date: date.clone(),
                    url: url.clone(),
                };

                if let Err(error) = mail::to(&member).queue(notice).await {
                    tracing::error!(policy = policy.id, user = member.id, %error, "policy notice failed to queue");
                }
            }
        }

        Ok(())
    }
}

/// One linkable part of a policy: everything from one level-2 heading to the next.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    pub id: String,
    /// None for content before the first heading: it renders, but stays out of the contents list...
    pub title: Option<String>,
    pub html: String,
}

/// Split a policy body at its level-2 headings. A heading may carry its own anchor as
/// `5. Refunds {#refunds}`, which keeps /terms#refunds working after the heading is reworded.
pub fn sections(html: &str) -> Vec<Section> {
    let mut sections = Vec::new();
    let mut rest = html.trim();

    let preamble = match find_heading(rest) {
        Some((start, _, _)) => &rest[..start],
        None => rest,
    };

    if !preamble.trim().is_empty() {
        sections.push(Section {
            id: "introduction".to_owned(),
            title: None,
            html: preamble.trim().to_owned(),
        });
    }

    let mut index = 0;

    while let Some((_, inner, end)) = find_heading(rest) {
        let heading = super::rich_text::text(&rest[inner.0..inner.1]);
        rest = &rest[end..];

        let body_end = find_heading(rest).map_or(rest.len(), |(start, _, _)| start);
        let (title, anchor) = split_anchor(&heading);

        sections.push(Section {
            id: anchor.unwrap_or_else(|| slug(&title, index)),
            title: Some(title),
            html: rest[..body_end].trim().to_owned(),
        });

        rest = &rest[body_end..];
        index += 1;
    }

    deduplicate(sections)
}

/// The next `<h2 ...>...</h2>`: where it starts, its inner span, and where it ends.
fn find_heading(html: &str) -> Option<(usize, (usize, usize), usize)> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;

    loop {
        let start = from + lower[from..].find("<h2")?;
        let next = lower.as_bytes().get(start + 3).copied();

        if matches!(next, Some(b'>' | b' ' | b'\t' | b'\n' | b'/')) {
            let open_end = start + lower[start..].find('>')? + 1;
            let close = open_end + lower[open_end..].find("</h2>")?;

            return Some((start, (open_end, close), close + "</h2>".len()));
        }

        from = start + 3;
    }
}

fn split_anchor(heading: &str) -> (String, Option<String>) {
    if let Some(open) = heading.rfind("{#")
        && heading.ends_with('}')
    {
        let anchor = &heading[open + 2..heading.len() - 1];

        if !anchor.is_empty() && anchor.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return (heading[..open].trim().to_owned(), Some(anchor.to_owned()));
        }
    }

    (heading.to_owned(), None)
}

/// Leading numbering is dropped, so renumbering the sections doesn't move the anchors.
fn slug(title: &str, index: usize) -> String {
    let unnumbered = title
        .trim_start()
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .trim_start_matches(['.', ')'])
        .trim_start();
    let unnumbered = if unnumbered.len() == title.trim_start().len() {
        title
    } else {
        unnumbered
    };

    match unnumbered.slug() {
        slug if slug.is_empty() => format!("section-{}", index + 1),
        slug => slug,
    }
}

/// Two sections sharing an anchor would send every deep link to the first of them.
fn deduplicate(mut sections: Vec<Section>) -> Vec<Section> {
    let mut seen: std::collections::HashMap<String, usize> = Default::default();

    for section in &mut sections {
        let count = seen.entry(section.id.clone()).or_insert(0);
        *count += 1;

        if *count > 1 {
            section.id = format!("{}-{}", section.id, count);
        }
    }

    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_splits_at_its_headings_with_stable_anchors() {
        let sections = sections(
            "<p>Welcome.</p><h2>1. What we collect</h2><p>Email.</p><h2 class=\"x\">Refunds &amp; returns {#refunds}</h2><p>Ask.</p><h2>1. What we collect</h2>",
        );

        assert_eq!(sections.len(), 4);
        assert_eq!(sections[0].title, None);
        assert_eq!(sections[1].id, "what-we-collect");
        assert_eq!(sections[1].html, "<p>Email.</p>");
        assert_eq!(sections[2].id, "refunds");
        assert_eq!(sections[2].title.as_deref(), Some("Refunds & returns"));
        assert_eq!(sections[3].id, "what-we-collect-2");
    }
}
