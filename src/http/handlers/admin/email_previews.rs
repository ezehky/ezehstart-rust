use laravel::inertia;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{email_campaigns, email_content};
use crate::models::{EmailSection, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PreviewForm {
    #[validate(max_length(255))]
    subject: Option<String>,
    #[validate(max_length(500))]
    preview_text: Option<String>,
    #[validate(required, max_length(2000000))]
    content: String,
    #[validate(required, max_length(5000))]
    design: String,
    #[validate(exists(EmailSection::id))]
    footer_section_id: Option<u64>,
}

/// The editor's unsaved content as the reader would get it, handed back in the flash so the
/// page can show it in a frame without a reload.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<PreviewForm>().await?;
    let content = match email_content::parse_content(&form.content) {
        Ok(content) => content,
        Err(message) => invalid!(content => message),
    };
    let design = match email_content::parse_design(&form.design) {
        Ok(design) => design,
        Err(message) => invalid!(design => message),
    };

    let html = email_campaigns::preview(
        &admin,
        form.subject.as_deref().unwrap_or_default(),
        form.preview_text.as_deref(),
        &content,
        &design,
        form.footer_section_id,
    )
    .await?;
    inertia::flash("preview", serde_json::json!({ "html": html }))?;

    Ok(Redirect::back())
}
