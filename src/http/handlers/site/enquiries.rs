use laravel::http::UploadedFile;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{captcha, enquiries};
use crate::models::EnquiryType;

#[laravel::input]
#[validate(anyone)]
pub struct EnquiryForm {
    #[validate(required, max_length(150))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(190))]
    email: String,
    #[validate(max_length(150))]
    company: Option<String>,
    #[validate(required)]
    enquiry_type: EnquiryType,
    career_opening_id: Option<u64>,
    #[validate(url, max_length(500))]
    cv_url: Option<String>,
    #[validate(mimes("pdf", "doc", "docx"), max_kilobytes(5120))]
    cv_file: Option<UploadedFile>,
    #[validate(required, min_length(10), max_length(5000))]
    description: String,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let ip = request.ip().to_string();
    if let Some(seconds) = enquiries::throttled(&ip).await? {
        let minutes = seconds.div_ceil(60);
        invalid!(description => format!(
            "Too many enquiries from this connection. Please try again in {minutes} minute{}.",
            if minutes == 1 { "" } else { "s" }
        ));
    }

    let form = request.validate::<EnquiryForm>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;

    enquiries::submit(
        enquiries::Submission {
            name: form.name,
            email: form.email,
            company: form.company,
            enquiry_type: form.enquiry_type,
            career_opening_id: form.career_opening_id,
            cv_url: form.cv_url,
            cv_file: form.cv_file,
            description: form.description,
        },
        &ip,
    )
    .await?;

    Ok(Redirect::back().with("status", "Thank you. Your enquiry has been sent."))
}
