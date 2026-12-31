//! What a person does in the data model editor, one small function for each thing: make a collection, add a field, add a
//! relation of a recipe, and read the SQL preview. The editor step strings them together.

use crate::driver::Admin;

/// Open the data model and make a collection through the dialog, after reading its SQL preview.
pub async fn new_collection(a: &Admin, name: &str) -> Result<String, String> {
    a.goto("/admin/model").await?;
    a.click("[data-testid=new-collection]").await?;
    // Nothing is typed yet: Create waits, and nothing is said at the fields.
    let waiting: bool = a
        .eval("document.querySelector('[data-testid=collection-create]').disabled")
        .await?;
    if !waiting || a.count("[data-testid=collection-modal] .error-text").await != 0 {
        return Err("an empty new collection can be created, or scolds before a key is typed".into());
    }
    a.type_into("[data-testid=collection-name]", name).await?;
    a.wait_until(
        "Create once the key is right",
        "!document.querySelector('[data-testid=collection-create]').disabled",
    )
    .await?;
    // The SQL is behind Advanced.
    if a.count("[data-testid=collection-preview]").await != 0
        && a.eval::<bool>("!!document.querySelector('[data-testid=collection-preview]')?.offsetParent").await?
    {
        return Err("the SQL preview is shown without Advanced being opened".into());
    }
    a.click("[data-testid=collection-advanced]").await?;
    a.click("[data-testid=collection-preview]").await?;
    a.wait("[data-testid=sql-preview]").await?;
    let sql = a.text("[data-testid=sql-preview]").await?;
    if !sql.contains(&format!("CREATE TABLE \"{name}\"")) {
        return Err(format!("the preview of {name} says: {sql}"));
    }
    a.click("[data-testid=collection-create]").await?;
    a.wait("[data-testid=fields-table]").await?;
    Ok(sql)
}

/// On the page of the open collection: add a plain field through the dialog.
pub async fn new_field(a: &Admin, name: &str, kind: &str) -> Result<(), String> {
    fill_field(a, name, kind).await?;
    finish_field(a, name).await
}

/// On the page of the open collection: open the dialog of a plain field and type its name and kind. Nothing is saved yet.
pub async fn fill_field(a: &Admin, name: &str, kind: &str) -> Result<(), String> {
    a.click("[data-testid=new-field]").await?;
    a.type_into("[data-testid=field-name]", name).await?;
    if kind != "string" {
        a.choose("[data-testid=field-type]", kind).await?;
    }
    Ok(())
}

/// Save the open field dialog and wait until the field is in the list of the collection.
pub async fn finish_field(a: &Admin, name: &str) -> Result<(), String> {
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await?;
    a.wait_until(
        "the field in the list",
        &format!("[...document.querySelectorAll('[data-testid=field-row]')].some(r => r.dataset.id === '{name}')"),
    )
    .await
}

/// The label of the Choices box of the open field dialog (a text or JSON field has one): the text a person reads above the box.
pub async fn choices_label(a: &Admin) -> Result<String, String> {
    a.eval::<String>(
        "(() => { const box = document.querySelector('[data-testid=field-choices]'); \
         const label = box && box.closest('.field') ? box.closest('.field').querySelector('label') : null; \
         return label ? label.textContent.trim() : ''; })()",
    )
    .await
}

/// On the page of the open collection: open the dialog for a relation of a recipe and fill its form. Returns the sentence
/// the dialog says and the SQL its preview shows.
pub async fn relation(
    a: &Admin,
    recipe: &str,
    related: &str,
    extra: Option<(&str, &str)>,
) -> Result<(String, String), String> {
    a.click("[data-testid=new-field]").await?;
    a.choose("[data-testid=field-type]", recipe).await?;
    a.choose("[data-testid=relation-target]", related).await?;
    if let Some((testid, value)) = extra {
        a.type_into(&format!("[data-testid={testid}]"), value)
            .await?;
    }
    a.wait("[data-testid=relation-sketch] [data-testid=relation-diagram]")
        .await?;
    let said = a.text("[data-testid=relation-sentence]").await?;
    a.click("[data-testid=field-preview]").await?;
    a.wait("[data-testid=sql-preview]").await?;
    let sql = a.text("[data-testid=sql-preview]").await?;
    Ok((said, sql))
}

/// Save the open field dialog and wait for its toast.
pub async fn save(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=field-save]").await?;
    a.wait_toast("Field saved").await
}
