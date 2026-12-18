use laravel::prelude::*;

use crate::models::PolicyType;

/// Every public page worth a crawl. Each legal page renders whether or not a version is
/// published, so each is listed.
pub async fn show() -> Response {
    let mut urls = vec![(laravel::url::to("/"), "1.0")];
    urls.extend(PolicyType::ALL.map(|policy_type| (laravel::url::to(&policy_type.path()), "0.3")));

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

    body.with_header("content-type", "application/xml; charset=utf-8")
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
