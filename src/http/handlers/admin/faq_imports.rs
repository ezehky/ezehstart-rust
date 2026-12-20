use laravel::model::create;
use laravel::prelude::*;

use crate::actions::imports::{self, ImportFile, Report, Row};
use crate::actions::rich_text;
use crate::models::{Faq, FaqType, User};

/// A `question` and an `answer` per row. The answer was typed in a spreadsheet, so it is read
/// as Markdown and stored the way the editor's output is. A `section` that names no group falls
/// back to General: a typo in a column nobody looks at shouldn't lose the question.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<ImportFile>().await?;
    let mut report = Report::default();

    for row in imports::read(&form.file, &["question", "answer"]).await? {
        report.record(row.line, import(&row).await?);
    }

    report.finish(&admin, &request, "questions").await
}

async fn import(row: &Row) -> laravel::Result<Result<bool, String>> {
    let (question, answer) = (row.get("question"), row.get("answer"));
    if question.is_empty() {
        return Ok(Err("the question is blank.".to_owned()));
    }
    if question.chars().count() > 255 {
        return Ok(Err("the question is longer than 255 characters.".to_owned()));
    }
    if answer.is_empty() {
        return Ok(Err("the answer is blank.".to_owned()));
    }

    let section = row
        .first_of(&["section", "faq_type"])
        .to_lowercase()
        .replace([' ', '-'], "_");
    let faq_type = serde_json::from_value::<FaqType>(serde_json::json!(section)).unwrap_or_default();
    let in_group = || Faq::query().filter(Faq::faq_type.eq(faq_type));
    if in_group().filter(Faq::question.eq(question)).exists().await? {
        return Ok(Ok(false));
    }
    let last = in_group().order_by(Faq::flow_order.desc()).first().await?;

    create!(Faq {
        faq_type,
        question: question,
        answer: rich_text::from_markdown(answer),
        flow_order: last.map_or(0, |faq| faq.flow_order + 1),
        is_active: true,
    })
    .await?;

    Ok(Ok(true))
}
