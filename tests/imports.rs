use app::models::{ActivityAction, ActivityLog, Category, Faq, GateAccess, Role, Tag, User};
use laravel::http::client::Attachment;
use laravel::testing::prelude::*;

async fn admin_with(gate: &str, access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([(gate.to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

fn csv(text: &str) -> Attachment {
    Attachment::from_data(text.as_bytes().to_vec(), "import.csv")
}

#[laravel::test]
async fn tags_import_once_and_name_the_lines_they_skip(app: Application) -> laravel::Result<()> {
    let admin = admin_with("content.tags", GateAccess::Create).await?;

    app.post("/app-splash/tags/import")
        .acting_as(&admin)
        .attach("file", csv("Name\nRust\n\n  \nLaravel\nrust\n,\n"))
        .await
        .assert_redirect()
        .assert_session_has("status", "Imported 2 tags, 1 already there.");
    app.post("/app-splash/tags/import")
        .acting_as(&admin)
        .attach("file", csv("name,notes\nRust,again\n\"\",blank name\n"))
        .await
        .assert_redirect()
        .assert_session_has("status", "Imported 0 tags, 1 already there, 1 skipped.");

    assert_eq!(Tag::query().count().await?, 2);
    assert_eq!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq(ActivityAction::Import))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn a_file_without_the_columns_it_needs_is_refused_whole(app: Application) -> laravel::Result<()> {
    let admin = admin_with("content.tags", GateAccess::Create).await?;

    app.post("/app-splash/tags/import")
        .acting_as(&admin)
        .attach("file", csv("title\nRust\n"))
        .await
        .assert_invalid(&["file"]);
    app.post("/app-splash/tags/import")
        .acting_as(&admin)
        .attach("file", Attachment::from_data(b"MZ\x90\x00".to_vec(), "tags.exe"))
        .await
        .assert_invalid(&["file"]);
    app.post("/app-splash/tags/import")
        .acting_as(&admin_with("content.tags", GateAccess::Modify).await?)
        .attach("file", csv("name\nRust\n"))
        .await
        .assert_forbidden();

    assert_eq!(Tag::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn categories_import_with_their_parents(app: Application) -> laravel::Result<()> {
    let admin = admin_with("content.categories", GateAccess::Create).await?;

    app.post("/app-splash/categories/import")
        .acting_as(&admin)
        .attach(
            "file",
            csv("Name,Description,Order,Parent\nGuides,How-tos,2,\nRust guides,,1,Guides\nOrphans,,,Nowhere\n"),
        )
        .await
        .assert_redirect();

    let guides = Category::first_where(Category::name.eq("Guides")).await?.unwrap();
    let child = Category::first_where(Category::name.eq("Rust guides")).await?.unwrap();
    let orphan = Category::first_where(Category::name.eq("Orphans")).await?.unwrap();
    assert_eq!(guides.description.as_deref(), Some("How-tos"));
    assert_eq!(guides.flow_order, 2);
    assert_eq!(child.parent_id, Some(guides.id));
    assert_eq!(orphan.parent_id, None);

    Ok(())
}

#[laravel::test]
async fn faq_answers_are_read_as_markdown_and_cleaned(app: Application) -> laravel::Result<()> {
    let admin = admin_with("static.faqs", GateAccess::Create).await?;

    app.post("/app-splash/faqs/import")
        .acting_as(&admin)
        .attach(
            "file",
            csv("question,answer\nHow do I pay?,\"Use **any card**.<script>alert(1)</script>\"\nNo answer?,\n"),
        )
        .await
        .assert_redirect()
        .assert_session_has("status", "Imported 1 questions, 1 skipped.");

    let faq = Faq::query().first().await?.unwrap();
    assert!(faq.answer.contains("<strong>any card</strong>"));
    assert!(!faq.answer.contains("script"));

    Ok(())
}

#[laravel::test]
async fn an_excel_workbook_imports_from_its_first_sheet(app: Application) -> laravel::Result<()> {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write(0, 0, "Name").unwrap();
    sheet.write(1, 0, "Rust").unwrap();
    sheet.write(2, 0, 2026).unwrap();
    workbook.add_worksheet().write(0, 0, "notes").unwrap();
    let bytes = workbook.save_to_buffer().unwrap();

    app.post("/app-splash/tags/import")
        .acting_as(&admin_with("content.tags", GateAccess::Create).await?)
        .attach("file", Attachment::from_data(bytes, "tags.xlsx"))
        .await
        .assert_redirect()
        .assert_session_has("status", "Imported 2 tags.");

    let names: Vec<_> = Tag::query()
        .order_by(Tag::id)
        .get()
        .await?
        .into_iter()
        .map(|tag| tag.name)
        .collect();
    assert_eq!(names, ["Rust", "2026"]);

    Ok(())
}
