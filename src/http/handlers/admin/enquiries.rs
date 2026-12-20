use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::enquiries;
use crate::http::handlers::admin::accounts;
use crate::models::{ActivityAction, ActivityLog, Enquirer, Enquiry, EnquiryStatus, EnquiryType, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

pub(crate) const COLUMNS: &[Column] = &[
    Column::new("name", "From").locked(),
    Column::new("type", "About"),
    Column::new("role", "Role"),
    Column::new("status", "Status").sortable(),
    Column::new("created_at", "Received").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    status: Option<EnquiryStatus>,
    #[serde(rename = "type")]
    kind: Option<EnquiryType>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StatusChange {
    #[validate(required)]
    status: EnquiryStatus,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("enquiries", COLUMNS, state, &admin);
    let enquiries = table
        .apply(listing(&filters), "created_at")
        .with((Enquiry::enquirer, Enquiry::career_opening))
        .paginate(20)
        .await?
        .with_query_string()
        .map(|enquiry| row(&enquiry));

    let by_status = |status| Enquiry::query().filter(Enquiry::status.eq(status));
    let metrics = json!({
        "new": by_status(EnquiryStatus::New).count().await?,
        "in_review": by_status(EnquiryStatus::InReview).count().await?,
        "closed": by_status(EnquiryStatus::Closed).count().await?,
        "recent": Enquiry::query()
            .filter(Enquiry::created_at.ge(laravel::now() - 30.days()))
            .count()
            .await?,
    });

    Ok(inertia::render(
        "admin/enquiries/Index",
        props! {
            enquiries,
            filters,
            metrics,
            types => EnquiryType::ALL.iter().map(|kind| json!({ "value": kind, "label": kind.label() })).collect::<Vec<_>>(),
            table => table.props(),
        },
    ))
}

pub async fn show(enquiry: Enquiry) -> laravel::Result<Page> {
    let enquirer = Enquirer::find(enquiry.enquirer_id).await?.or_abort(404)?;
    let role = match enquiry.career_opening_id {
        Some(id) => crate::models::CareerOpening::find(id)
            .await?
            .map(|opening| opening.title),
        None => None,
    };
    // Everything else this address has sent: an application often follows a question.
    let earlier = Enquiry::query()
        .filter(Enquiry::enquirer_id.eq(enquirer.id) & Enquiry::id.ne(enquiry.id))
        .latest(Enquiry::created_at)
        .limit(20)
        .get()
        .await?
        .iter()
        .map(|other| {
            json!({
                "id": other.id,
                "type": other.enquiry_type.label(),
                "status": other.status,
                "created_at": other.created_at,
            })
        })
        .collect::<Vec<_>>();

    Ok(inertia::render(
        "admin/enquiries/Show",
        props! {
            enquiry => json!({
                "id": enquiry.id,
                "name": enquirer.name,
                "email": enquirer.email,
                "type": enquiry.enquiry_type.label(),
                "role": role,
                "company": enquiry.company,
                "cv_url": enquiry.cv_url,
                "cv_name": enquiry.cv_name,
                "has_cv_file": enquiry.has_cv_file(),
                "description": enquiry.description,
                "ip_address": enquiry.ip_address,
                "notified_at": enquiry.notified_at,
                "status": enquiry.status,
                "created_at": enquiry.created_at,
            }),
            earlier,
            statuses => [EnquiryStatus::New, EnquiryStatus::InReview, EnquiryStatus::Closed]
                .iter()
                .map(|status| json!({ "value": status, "label": status.label() }))
                .collect::<Vec<_>>(),
        },
    ))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut enquiry: Enquiry,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<StatusChange>().await?;
    let original = enquiry.status;
    if original == form.status {
        return Ok(Redirect::back());
    }

    update!(enquiry { status: form.status }).await?;

    ActivityLog::entry(
        ActivityAction::EnquiryUpdate,
        format!(
            "Marked enquiry #{} as {}.",
            enquiry.id,
            form.status.label().to_lowercase()
        ),
    )
    .by(&admin)
    .on("enquiry", enquiry.id)
    .changes(json!({ "status": original }), json!({ "status": form.status }))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", format!("Marked as {}.", form.status.label().to_lowercase())))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    enquiry: Enquiry,
    request: Request,
) -> laravel::Result<Redirect> {
    let id = enquiry.id;
    let from = Enquirer::find(enquiry.enquirer_id)
        .await?
        .map_or_else(|| "an unknown sender".to_owned(), |enquirer| enquirer.email);
    enquiries::delete(enquiry).await?;

    ActivityLog::entry(
        ActivityAction::EnquiryDelete,
        format!("Deleted enquiry #{id} from {from}."),
    )
    .by(&admin)
    .on("enquiry", id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::to("/app-splash/enquiries").with("status", "The enquiry was deleted."))
}

pub async fn export(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    Query(options): Query<ExportOptions>,
    request: Request,
) -> laravel::Result<Download> {
    let table = Table::new("enquiries", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let enquiries = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .with((Enquiry::enquirer, Enquiry::career_opening))
        .get()
        .await?;

    let rows = enquiries
        .iter()
        .map(|enquiry| columns.iter().map(|column| cell(enquiry, column.key)).collect())
        .collect();

    tables::export(&admin, &request, "enquiries", &columns, rows, options.format).await
}

pub(crate) fn listing(filters: &Filters) -> Builder<Enquiry> {
    let mut query = Enquiry::query();

    if let Some(search) = accounts::search_term(filters.search.as_deref()) {
        query = query.filter(
            Enquiry::enquirer.exists_where(Enquirer::name.contains(search) | Enquirer::email.contains(search))
                | Enquiry::description.contains(search),
        );
    }
    if let Some(status) = filters.status {
        query = query.filter(Enquiry::status.eq(status));
    }
    if let Some(kind) = filters.kind {
        query = query.filter(Enquiry::enquiry_type.eq(kind));
    }

    query
}

fn sender(enquiry: &Enquiry) -> Option<&Enquirer> {
    enquiry.enquirer.try_loaded()
}

fn role(enquiry: &Enquiry) -> Option<String> {
    enquiry
        .career_opening
        .try_loaded()
        .and_then(|opening| opening.as_ref())
        .map(|opening| opening.title.clone())
}

fn row(enquiry: &Enquiry) -> Value {
    json!({
        "id": enquiry.id,
        "name": sender(enquiry).map(|enquirer| enquirer.name.clone()),
        "email": sender(enquiry).map(|enquirer| enquirer.email.clone()),
        "type": enquiry.enquiry_type.label(),
        "role": role(enquiry),
        "has_cv": enquiry.has_cv_file() || enquiry.cv_url.is_some(),
        "status": enquiry.status,
        "created_at": enquiry.created_at,
    })
}

fn cell(enquiry: &Enquiry, column: &str) -> String {
    match column {
        "name" => sender(enquiry)
            .map(|enquirer| format!("{} <{}>", enquirer.name, enquirer.email))
            .unwrap_or_default(),
        "type" => enquiry.enquiry_type.label().to_owned(),
        "role" => role(enquiry).unwrap_or_default(),
        "status" => enquiry.status.label().to_owned(),
        "created_at" => tables::date(Some(enquiry.created_at)),
        _ => String::new(),
    }
}
