//! The relation views of the admin (issue #197): the components gallery draws, for every relation recipe of the registry, the
//! form that defines a relation and its diagram (choosing another collection redraws the diagram), and the relations card of a
//! collection draws the diagram of each relation it is given, with the sentence a screen reader hears.

use crate::driver::Admin;
use crate::report::Report;
use headla::libs::core::model::recipes;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("relation-view", 380)];

/// The sentence of the first diagram inside `scope`.
async fn sentence(a: &Admin, scope: &str) -> String {
    a.text_attr(
        &format!("{scope} [data-testid=relation-diagram]"),
        "data-sentence",
    )
    .await
    .unwrap_or_default()
}

/// The values the open list of the form offers.
const OFFERED: &str =
    "[...document.querySelectorAll('.popover [role=option]')].map(o => o.dataset.value)";

/// One kind in the gallery: its form and diagram are there, and choosing another target redraws the diagram.
async fn kind_in_gallery(a: &Admin, id: &str) -> Result<String, String> {
    let scope = format!("[data-testid=relation-demo-{id}]");
    let select = format!("[data-testid=relation-target-{id}]");
    a.wait(&scope).await?;
    a.wait(&select).await?;
    let before = sentence(a, &scope).await;
    if before.is_empty() {
        return Err(format!("the diagram of {id} says nothing"));
    }
    a.click(&select).await?;
    a.wait(".popover [role=option]").await?;
    let offered: Vec<String> = a.eval(OFFERED).await?;
    a.press("Escape").await?;
    let other = offered
        .iter()
        .find(|v| !v.is_empty() && !before.contains(v.as_str()))
        .ok_or(format!(
            "the form of {id} offers no other collection: {offered:?}"
        ))?
        .clone();
    a.choose(&select, &other).await?;
    a.wait_until(
        "the diagram to follow the form",
        &format!("(document.querySelector('{scope} [data-testid=relation-diagram]')?.dataset.sentence || '').includes('{other}')"),
    )
    .await?;
    Ok(format!(
        "{id}: \"{before}\", then \"{}\" after choosing {other}",
        sentence(a, &scope).await
    ))
}

/// The relations card of the articles draws the diagram of the relation to the authors.
async fn card(a: &Admin) -> Result<String, String> {
    a.goto("/admin/model/articles").await?;
    a.wait("[data-testid=relation-diagrams]").await?;
    let all: Vec<String> = a
        .eval("[...document.querySelectorAll('[data-testid=relation-diagrams] [data-testid=relation-diagram]')].map(d => d.dataset.sentence)")
        .await?;
    if !all
        .iter()
        .any(|s| s == "articles.author points to authors.id")
    {
        return Err(format!("the relations card draws {all:?}"));
    }
    let said: String = a
        .eval("document.querySelector('[data-testid=relation-diagrams] [data-testid=relation-diagram]').getAttribute('aria-label')")
        .await?;
    Ok(format!(
        "the relations card of the articles draws {} diagram(s), read aloud as \"{said}\"",
        all.len()
    ))
}

async fn run(a: &Admin) -> Result<String, String> {
    a.goto("/admin/components").await?;
    a.wait("[data-testid=gallery-relations]").await?;
    let mut done = vec![];
    for id in recipes::shared().ids() {
        done.push(kind_in_gallery(a, id).await?);
    }
    Ok(format!("{}; {}", done.join("; "), card(a).await?))
}

pub(crate) async fn relation_view(a: &Admin, r: &mut Report) {
    match run(a).await {
        Ok(d) => r.record(
            "relation-view",
            true,
            format!("the gallery draws the form and the diagram of every relation recipe of the registry ({d})"),
        ),
        Err(e) => r.record("relation-view", false, format!("{e} (at {})", a.path().await)),
    }
}
