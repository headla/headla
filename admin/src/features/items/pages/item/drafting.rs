//! "Save as draft" on the item page (issue #26): what the form changed is saved as the draft of the item, which stays as it is; the form goes back to
//! showing the item as it is live, and the notice of the draft appears.

use super::values::payload;
use super::Editing;
use crate::app::state::{AppState, CollectionInfo};
use crate::features::items::versions;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::items::Item;
use serde_json::Value;
use std::collections::HashMap;

/// The fields whose text in the form differs from the text the form was loaded with: what a draft holds.
pub fn changed_fields(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    initial: &HashMap<String, String>,
) -> Result<Item, String> {
    let changed = super::changes::changed(info, form, initial);
    let mut all = payload(info, form, false, &changed)?;
    all.0.retain(|key, _| changed.contains(key));
    Ok(all)
}

pub fn save_draft(st: AppState, info: CollectionInfo, ed: Editing) {
    let Editing {
        mut error,
        mut busy,
        item_id,
        mut form,
        initial,
        mut seen_draft,
        ..
    } = ed;
    let Some(id) = *item_id.peek() else { return };
    if *busy.peek() {
        return;
    }
    let body = match changed_fields(&info, &form.peek(), &initial.peek()) {
        Ok(b) if b.0.is_empty() => {
            error.set(t!("items-item-nothing-to-save-as-draft"));
            return;
        }
        Ok(b) => Value::Object(b.0),
        Err(e) => {
            error.set(e);
            return;
        }
    };
    busy.set(true);
    error.set(String::new());
    spawn(async move {
        let result = versions::api::save_draft(st, &info.name, id, &body).await;
        busy.set(false);
        match result {
            Ok(saved) => {
                let seen = seen_draft.peek().clone().unwrap_or_default();
                seen_draft.set(Some(seen.after_save(&body, &saved)));
                st.notify(t!("items-item-draft-saved"), false);
                form.set(initial.peek().clone());
                st.bump();
            }
            Err(e) => error.set(e),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::super::seen_draft::use_seen_in_panel;
    use super::super::use_editing;
    use super::*;
    use crate::api::fake;
    use crate::components::press_then;
    use crate::features::items::versions::Seen;
    use headla_core::Key;
    use headla_wire::versions::Draft;
    use serde_json::json;

    fn info() -> CollectionInfo {
        CollectionInfo::of_text("posts", &["title", "slug"])
    }

    fn form(title: &str, slug: &str) -> HashMap<String, String> {
        HashMap::from([
            ("title".to_string(), title.to_string()),
            ("slug".to_string(), slug.to_string()),
        ])
    }

    #[test]
    fn a_draft_holds_only_the_fields_the_form_changed() {
        let changed = changed_fields(&info(), &form("New", "same"), &form("Old", "same")).unwrap();
        let keys: Vec<&String> = changed.0.keys().collect();
        assert_eq!(keys, ["title"]);
        let none = changed_fields(&info(), &form("Old", "same"), &form("Old", "same")).unwrap();
        assert!(none.0.is_empty());
    }

    /// A page of the item 1, which has shown the version 2 of its draft and whose title was changed in the form, with the button that saves a draft.
    fn page() -> Element {
        let st = use_context_provider(AppState::for_test);
        let mut ed = use_editing(Some(Key::Number(1)));
        use_hook(|| {
            ed.initial.set(form("Old", "same"));
            ed.form.set(form("New", "same"));
            ed.seen_draft.set(Some(Seen::of(Some(version(2)))));
        });
        use_seen_in_panel(st, ed);
        rsx! {
            button { onclick: move |_| save_draft(st, info(), ed) }
            if !(ed.error)().is_empty() { p { "{ed.error}" } }
        }
    }

    fn version(version: i64) -> Draft {
        Draft {
            version,
            ..Draft::default()
        }
    }

    // Closest test: the one above, about what is sent; this is about the save and what the right panel takes for seen (issue #1936). A save that
    // succeeds tells it with a message, whose timer needs a browser: the self-test step `draft-changed` saves one.
    #[test]
    fn a_refused_save_is_told_and_the_panel_keeps_the_draft_that_was_seen() {
        fake::asked();
        fake::answer(409, json!({"code": "STATE_CONFLICT", "detail": "Not now."}));
        let after = press_then(page, 0, || {
            consume_context::<AppState>().seen_draft.peek().clone()
        });
        let asked = fake::asked().into_iter();
        let asked: Vec<_> = asked.map(|a| (a.method, a.path, a.body)).collect();
        let sent = Some(json!({"title": "New"}));
        let want = ("PATCH".into(), "/items/posts/1/draft".into(), sent);
        assert_eq!(asked, [want]);
        let (drawn, seen) = after.expect("the button answers a click");
        assert!(drawn.says("Not now."), "{:?}", drawn.texts);
        assert_eq!(seen, Some(Seen::of(Some(version(2)))));
    }
}
