use laravel::prelude::*;

use crate::actions::blog;
use crate::models::{PolicyType, Post};

/// Every public page worth a crawl. Each legal page renders whether or not a version is
/// published, so each is listed; posts only once they are live.
pub async fn show() -> laravel::Result<Response> {
    let mut urls = vec![
        (laravel::url::to("/"), "1.0"),
        (laravel::url::to("/blog"), "0.8"),
        (laravel::url::to("/careers"), "0.6"),
        (laravel::url::to("/contact"), "0.6"),
    ];
    urls.extend(PolicyType::ALL.map(|policy_type| (laravel::url::to(&policy_type.path()), "0.3")));

    let slugs: Vec<String> = blog::published().pluck(Post::slug).await?;
    urls.extend(
        slugs
            .iter()
            .map(|slug| (laravel::url::to(&format!("/blog/{slug}")), "0.6")),
    );

    let entries: String = urls
        .iter()
        .map(|(loc, priority)| {
            format!(
                "  <url><loc>{}</loc><priority>{priority}</priority></url>\n",
                escape(loc)
            )
        })
        .collect();

    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n{entries}</urlset>\n"
    );

    Ok(body
        .with_header("content-type", "application/xml; charset=utf-8")
        .into_response())
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
