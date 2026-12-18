use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::rich_text;
use crate::models::{ActivityAction, ActivityLog, Faq, FaqType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FaqForm {
    #[serde(default)]
    faq_type: FaqType,
    #[validate(required, max_length(255))]
    question: String,
    #[validate(required, max_length(20000))]
    answer: String,
    #[serde(default)]
    is_active: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let faqs = Faq::query().order_by(Faq::flow_order).order_by(Faq::id).get().await?;
    let groups: Vec<_> = FaqType::ALL
        .into_iter()
        .map(|faq_type| json!({ "value": faq_type, "title": faq_type.title(), "description": faq_type.description() }))
        .collect();

    Ok(inertia::render("admin/faqs/Index", props! { faqs, groups }))
}

/// A new question goes to the end of its group.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<FaqForm>().await?;
    let last = Faq::query()
        .filter(Faq::faq_type.eq(form.faq_type))
        .order_by(Faq::flow_order.desc())
        .first()
        .await?;

    let faq = create!(Faq {
        faq_type: form.faq_type,
        question: &form.question,
        answer: rich_text::sanitize(&form.answer),
        flow_order: last.map_or(0, |faq| faq.flow_order + 1),
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::FaqCreate,
        format!("Added the question “{}”.", faq.label()),
    )
    .by(&admin)
    .on("faq", faq.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Question added."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut faq: Faq,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<FaqForm>().await?;
    let original = json!({ "question": faq.question, "answer": faq.answer, "is_active": faq.is_active });

    update!(faq {
        question: &form.question,
        answer: rich_text::sanitize(&form.answer),
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::FaqUpdate,
        format!("Updated the question “{}”.", faq.label()),
    )
    .by(&admin)
    .on("faq", faq.id)
    .changes(
        original,
        json!({ "question": faq.question, "answer": faq.answer, "is_active": faq.is_active }),
    )
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Question saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    faq: Faq,
    request: Request,
) -> laravel::Result<Redirect> {
    let (label, id) = (faq.label(), faq.id);
    faq.delete().await?;

    ActivityLog::entry(ActivityAction::FaqDelete, format!("Deleted the question “{label}”."))
        .by(&admin)
        .on("faq", id)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Question deleted."))
}
