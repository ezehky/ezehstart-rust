use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::site::contact;
use crate::models::{CareerDepartment, SiteConfig};

#[laravel::query]
pub struct DepartmentFilter {
    #[validate(max_length(40))]
    department: Option<String>,
}

/// The open roles. The filter only offers departments with a role open, and a department from
/// the link that has none is dropped rather than shown as an empty list.
pub async fn show(Query(filter): Query<DepartmentFilter>) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    head::merge(
        Head::new()
            .title("Careers")
            .description(format!("Open roles at {}, and how to apply.", config.general.name)),
    );

    let openings = contact::openings().await?;
    let departments: Vec<CareerDepartment> = CareerDepartment::ALL
        .into_iter()
        .filter(|department| openings.iter().any(|opening| opening.department == *department))
        .collect();
    let department = filter
        .department
        .and_then(|value| serde_json::from_value::<CareerDepartment>(json!(value)).ok())
        .filter(|department| departments.contains(department));

    Ok(inertia::render(
        "site/Careers",
        props! {
            openings => openings
                .iter()
                .filter(|opening| department.is_none_or(|department| opening.department == department))
                .map(|opening| json!({
                    "id": opening.id,
                    "slug": opening.slug,
                    "title": opening.title,
                    "department": opening.department.label(),
                    "team": opening.team,
                    "location": opening.location,
                    "employment_type": opening.employment_type.label(),
                    "summary": opening.summary,
                }))
                .collect::<Vec<_>>(),
            departments => departments
                .iter()
                .map(|department| json!({ "value": department, "label": department.label() }))
                .collect::<Vec<_>>(),
            department,
        },
    ))
}
