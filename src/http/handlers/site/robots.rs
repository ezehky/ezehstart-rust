use laravel::prelude::*;

/// Written by the app rather than kept in public/, so the sitemap line carries the full address.
/// It never names a workspace: a Disallow line is a public list of the paths worth looking at,
/// so the workspaces send a noindex header instead.
pub async fn show() -> Response {
    let body = format!(
        "User-agent: *\nAllow: /\n\nSitemap: {}\n",
        laravel::url::to("/sitemap.xml")
    );

    body.with_header("content-type", "text/plain; charset=utf-8")
}
