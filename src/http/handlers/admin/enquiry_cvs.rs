use laravel::prelude::*;
use laravel::storage::{self, FileResponse};

use crate::actions::enquiries::CV_DISK;
use crate::models::Enquiry;

/// The attached CV, handed out only from here: the disk is private, so a gate guards every copy.
pub async fn show(enquiry: Enquiry) -> laravel::Result<FileResponse> {
    let path = enquiry.cv_path.or_abort(404)?;
    let name = enquiry.cv_name.unwrap_or_else(|| "cv".to_owned());

    Ok(storage::disk(CV_DISK)?.download(&path)?.name(&name))
}
