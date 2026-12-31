//! The unsaved-change guard: on a saved item, a value put in with the control and then a link to another page asks "Discard your
//! changes?"; Cancel keeps the value, Discard leaves.

use super::setup::COLLECTION;
use super::{Check, Field, Outcome};
use crate::target::Request;
use headla::libs::core::registry::Entry;
use serde_json::json;

pub struct Unsaved;

pub static ENTRY: Unsaved = Unsaved;

impl Entry for Unsaved {
    fn id(&self) -> &'static str {
        "unsaved"
    }

    fn order(&self) -> u16 {
        90
    }
}

const MODAL: &str = "[data-testid=confirm-modal]";
const AWAY: &str = "[data-testid=nav-authors]";

async fn guarded(f: &Field<'_>, id: &str) -> Result<(), String> {
    f.open_item(id).await?;
    f.put_first().await?;
    f.a.click(AWAY).await?;
    f.a.wait(MODAL).await.map_err(|_| "a link away with a changed value did not ask".to_string())?;
    f.a.click("[data-testid=confirm-no]").await?;
    f.a.wait_until("the question to close", &format!("!document.querySelector({MODAL:?})")).await?;
    f.shows(f.script.first.shown, "after Cancel on the question").await?;
    f.a.click(AWAY).await?;
    f.a.wait(MODAL).await?;
    f.a.click("[data-testid=confirm-yes]").await?;
    f.a.wait_until("the other page", "location.pathname === '/admin/content/authors'").await
}

impl Check for Unsaved {
    fn run<'a>(&'a self, f: &'a Field<'a>) -> Outcome<'a> {
        Box::pin(async move {
            let made = f
                .t
                .call(Request::new("POST", &format!("/items/{COLLECTION}")).token(Some(f.token)).body(json!({"name": "unsaved"})))
                .await;
            let id = super::page::id_of(&made.data()["id"]).ok_or_else(|| format!("could not make an item: {}", made.text))?;
            let done = guarded(f, &id).await;
            f.remove(&id).await;
            done?;
            Ok("a changed value asks before leaving; Cancel keeps it, Discard leaves".into())
        })
    }
}
