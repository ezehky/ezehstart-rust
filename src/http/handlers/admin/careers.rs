use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{ActivityAction, ActivityLog, CareerDepartment, CareerOpening, EmploymentType, Enquiry, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CareerForm {
    #[validate(required, max_length(150))]
    title: String,
    #[validate(required)]
    department: CareerDepartment,
    #[validate(max_length(100))]
    team: Option<String>,
    #[validate(required, max_length(120))]
    location: String,
    #[validate(required)]
    employment_type: EmploymentType,
    #[validate(required, max_length(600))]
    summary: String,
    #[serde(default)]
    is_active: bool,
}

/// Applications arrive as enquiries, so they are read under Enquiries; this screen only counts
/// them, which is also what makes a role with applications worth closing rather than deleting.
pub async fn index() -> laravel::Result<Page> {
    let mut openings = Vec::new();
    for opening in CareerOpening::query()
        .order_by(CareerOpening::flow_order)
        .order_by(CareerOpening::id)
        .get()
        .await?
    {
        let applications = Enquiry::query()
            .filter(Enquiry::career_opening_id.eq(opening.id))
            .count()
            .await?;
        openings.push(row(&opening, applications));
    }

    Ok(inertia::render(
        "admin/Careers",
        props! {
            openings,
            departments => CareerDepartment::ALL.iter().map(|d| json!({ "value": d, "label": d.label() })).collect::<Vec<_>>(),
            employmentTypes => EmploymentType::ALL.iter().map(|t| json!({ "value": t, "label": t.label() })).collect::<Vec<_>>(),
        },
    ))
}

/// A new role goes to the end, under a slug no other role holds.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CareerForm>().await?;
    let last = CareerOpening::query()
        .order_by(CareerOpening::flow_order.desc())
        .first()
        .await?;

    let opening = create!(CareerOpening {
        slug: unique_slug(&form.title).await?,
        title: form.title.trim(),
        department: form.department,
        team: clean(form.team),
        location: form.location.trim(),
        employment_type: form.employment_type,
        summary: form.summary.trim(),
        flow_order: last.map_or(0, |opening| opening.flow_order + 1),
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CareerCreate,
        format!("Added the role “{}”.", opening.title),
    )
    .by(&admin)
    .on("career_opening", opening.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Role added."))
}

/// The slug stays put when the title changes: it is the role's address, and Apply links
/// already shared keep working.
pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut career_opening: CareerOpening,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<CareerForm>().await?;
    let original = snapshot(&career_opening);

    update!(career_opening {
        title: form.title.trim(),
        department: form.department,
        team: clean(form.team),
        location: form.location.trim(),
        employment_type: form.employment_type,
        summary: form.summary.trim(),
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CareerUpdate,
        format!("Updated the role “{}”.", career_opening.title),
    )
    .by(&admin)
    .on("career_opening", career_opening.id)
    .changes(original, snapshot(&career_opening))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Role saved."))
}

/// Applications for the role are kept: the column is nulled, so they read as open applications.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    career_opening: CareerOpening,
    request: Request,
) -> laravel::Result<Redirect> {
    let (title, id) = (career_opening.title.clone(), career_opening.id);
    career_opening.delete().await?;

    ActivityLog::entry(ActivityAction::CareerDelete, format!("Deleted the role “{title}”."))
        .by(&admin)
        .on("career_opening", id)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Role deleted."))
}

async fn unique_slug(title: &str) -> laravel::Result<String> {
    let base = Some(title.slug())
        .filter(|slug| !slug.is_empty())
        .unwrap_or_else(|| "role".to_owned());
    let mut slug = base.clone();
    let mut suffix = 2;
    while CareerOpening::query()
        .filter(CareerOpening::slug.eq(&slug))
        .exists()
        .await?
    {
        slug = format!("{base}-{suffix}");
        suffix += 1;
    }

    Ok(slug)
}

fn clean(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn snapshot(opening: &CareerOpening) -> Value {
    json!({
        "title": opening.title,
        "department": opening.department,
        "team": opening.team,
        "location": opening.location,
        "employment_type": opening.employment_type,
        "summary": opening.summary,
        "is_active": opening.is_active,
    })
}

fn row(opening: &CareerOpening, applications: u64) -> Value {
    json!({
        "id": opening.id,
        "slug": opening.slug,
        "title": opening.title,
        "department": opening.department,
        "department_label": opening.department.label(),
        "team": opening.team,
        "location": opening.location,
        "employment_type": opening.employment_type,
        "employment_type_label": opening.employment_type.label(),
        "summary": opening.summary,
        "is_active": opening.is_active,
        "applications": applications,
    })
}
