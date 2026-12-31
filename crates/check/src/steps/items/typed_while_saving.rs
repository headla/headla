//! Issue #1470: text typed in the item form while a save runs was not sent, so it is a change after the save, whichever way it was saved: Save
//! and "Save and add another" stay on the item then, and a second save stores the text. The closest step, `unsaved-changes` (`unsaved.rs`), saves with Ctrl+S and types nothing meanwhile; its file is almost full.

use crate::driver::Admin;
use crate::steps::model::rename::api;
use crate::target::Target;
use serde_json::{json, Value};

crate::steps::auto_step!("typed-while-saving", 397, |c, r| {
    if let Some(admin) = c.admin {
        let fails: Vec<String> = around(admin, c.target).await.err().into_iter().collect();
        r.record_fails("typed-while-saving", &fails, "text typed in the item form while a save runs (Ctrl+S, Save, Save and add another) stays there as an unsaved change, and the next save stores it");
    }
});

const TITLE: &str = "[data-testid=field-title]";
const SAVE: &str = "[data-testid=save]";
const CTRL_S: &str = "(document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 's', ctrlKey: true, bubbles: true, cancelable: true })), true)";
const CHIP: &str = "document.querySelector('[data-testid=save-state]')?.innerText.trim()";

/// The check on an article of its own, which goes afterwards.
async fn around(a: &Admin, t: &Target) -> Result<(), String> {
    let token = t.admin_token().await?;
    let new = json!({"title": "Typed", "slug": "selftest-typed-while-saving"});
    let made = api(t, &token, "POST", "/items/articles", new).await;
    let id = made.data()["id"].as_i64().ok_or_else(|| format!("no article: {}", made.text))?;
    let path = format!("/items/articles/{id}");
    let done = run(a, t, &token, &path).await;
    let gone = api(t, &token, "DELETE", &path, Value::Null).await.status;
    done?;
    if gone == 204 { Ok(()) } else { Err(format!("the article could not be removed: {gone}")) }
}

async fn stored(t: &Target, token: &str, path: &str) -> String {
    let item = api(t, token, "GET", path, Value::Null).await;
    item.data()["title"].as_str().unwrap_or_default().to_string()
}

/// The three ways to save, and what each does when nothing was typed meanwhile.
const WAYS: [&str; 3] = ["Ctrl+S", "Save", "Save and add another"];

async fn save(a: &Admin, way: &str) -> Result<(), String> {
    match way {
        "Ctrl+S" => a.eval::<bool>(CTRL_S).await.map(|_| ()),
        "Save" => a.click(SAVE).await,
        _ => a.pick_from_menu("[data-testid=save-more]", "[data-testid=save-another]").await.map(|_| ()),
    }
}

/// Save " first" with `way` and type " second" while it runs: the page stays on the article, which has that text left to save.
async fn typed_meanwhile(a: &Admin, t: &Target, token: &str, (path, way): (&str, &str)) -> Result<(), String> {
    let page = path.replace("/items/", "/admin/content/");
    a.goto(&page).await?;
    a.wait_until("the title", &format!("!!document.querySelector('{TITLE}')?.value")).await?;
    a.select_all(TITLE).await?;
    a.type_keys("Typed first").await?;
    let mut held = a.hold(path).await?;
    save(a, way).await?;
    if !a.one_held(&mut held).await {
        return Err("no request was sent".into());
    }
    a.click(TITLE).await?;
    a.press("End").await?;
    a.type_keys(" second").await?;
    a.let_go(held).await;
    a.wait_toast("Article saved").await?;
    a.wait_until("the text typed meanwhile as a change", &format!("{CHIP} === '1 unsaved change'")).await?;
    a.settled().await?;
    let first = stored(t, token, path).await;
    let shown: String = a.eval(&format!("document.querySelector('{TITLE}')?.value ?? 'no form'")).await?;
    if (first.as_str(), shown.as_str(), a.path().await) != ("Typed first", "Typed first second", page) {
        return Err(format!("the save stored {first:?} and the form says {shown:?} at {}", a.path().await));
    }
    Ok(())
}

async fn run(a: &Admin, t: &Target, token: &str, path: &str) -> Result<(), String> {
    for way in WAYS {
        typed_meanwhile(a, t, token, (path, way)).await.map_err(|e| format!("{way}: {e}"))?;
        a.eval::<bool>(CTRL_S).await?;
        a.wait_until("nothing left to save", &format!("{CHIP} === 'Saved'")).await?;
        match stored(t, token, path).await.as_str() {
            "Typed first second" => {}
            other => return Err(format!("{way}: the second save stored {other:?}")),
        }
    }
    Ok(())
}
