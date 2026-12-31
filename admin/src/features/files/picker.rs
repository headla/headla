//! Choosing a file for a field (issue #3): the file now chosen with its picture and name, a button that opens the media library in a dialog (search,
//! the newest files, and the drop zone to upload one on the spot), and a button to remove it. The value is the key of the file, as text.

use super::api as files_api;
use super::upload::Uploader;
use super::views::{Grid, Thumb};
use crate::app::state::AppState;
use crate::components::{ErrorAlert, Loader, Modal};
use crate::i18n::t;
use dioxus::prelude::*;

/// What an empty list says: with no search, that there is nothing yet and what to do (upload one above); with a search, that nothing matches.
fn empty_text(search: &str, images_only: bool) -> String {
    match (search.trim().is_empty(), images_only) {
        (false, _) => t!("files-library-no-match"),
        (true, true) => t!("files-picker-empty-images"),
        (true, false) => t!("files-picker-empty"),
    }
}

/// The dialog: pick one of the newest files, search for another, or upload one (a single file that is uploaded is chosen at once).
#[component]
fn Chooser(
    images_only: bool,
    limit: usize,
    on_pick: EventHandler<i64>,
    on_close: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let mut search = use_signal(String::new);
    let mut refresh = use_signal(|| 0u32);
    let found = use_resource(move || async move {
        let _ = refresh();
        // The answer carries the search it belongs to: the empty text follows the shown list, not the box (a cleared search keeps the old list
        // until its request ends).
        let asked = search();
        files_api::page(st, &asked, images_only, limit, 0)
            .await
            .map(|(files, total)| (asked, files, total))
    });
    let accept = if images_only {
        "image/*".to_string()
    } else {
        String::new()
    };
    let state = found.read().clone();
    let listing = match state {
        Some(Ok((asked, files, _))) if files.is_empty() => {
            rsx! { p { class: "dimmed", "data-testid": "file-chooser-empty", {empty_text(&asked, images_only)} } }
        }
        Some(Ok((_, files, _))) => {
            rsx! { Grid { files, selected: None, on_pick: move |id| on_pick.call(id) } }
        }
        Some(Err(e)) => rsx! { ErrorAlert { text: e } },
        None => rsx! { Loader {} },
    };
    rsx! {
        Modal { title: if images_only { t!("files-picker-title-image") } else { t!("files-picker-title") }, on_close, testid: "file-chooser",
            Uploader {
                accept,
                on_done: move |ids: Vec<i64>| match ids.as_slice() {
                    [one] => on_pick.call(*one),
                    _ => refresh += 1,
                },
            }
            div { class: "media-toolbar",
                input {
                    class: "input", r#type: "search", value: "{search()}", "data-testid": "file-chooser-search",
                    "aria-label": t!("files-library-search"), placeholder: t!("files-library-search-placeholder"),
                    oninput: move |e| search.set(e.value()),
                }
            }
            div { class: "file-choices", {listing} }
        }
    }
}

/// The file a field holds, and the buttons to choose another or remove it. `testid` names the field: its choose button is `{testid}-input`
/// (the label of the field is for it).
#[component]
pub fn FilePicker(
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    #[props(default)] images_only: bool,
    #[props(default)] disabled: bool,
    #[props(default)] required: bool,
    #[props(default = 24)] limit: usize,
) -> Element {
    let st = use_context::<AppState>();
    let mut open = use_signal(|| false);
    let id = value.trim().parse::<i64>().ok();
    let current = use_resource(use_reactive!(|(id,)| async move {
        match id {
            Some(id) => files_api::get(st, id).await.map(Some),
            None => Ok(None),
        }
    }));
    let state = current.read().clone();
    let (thumb, name) = match (&state, id) {
        (Some(Ok(Some(file))), _) => (
            rsx! { Thumb { file: file.clone(), width: 160 } },
            file.label().to_string(),
        ),
        (_, Some(id)) => (rsx! {}, format!("#{id}")),
        _ => (rsx! {}, t!("files-picker-none")),
    };
    let choose = match (images_only, id.is_some()) {
        (true, false) => t!("files-picker-choose-image"),
        (true, true) => t!("files-picker-change-image"),
        (false, false) => t!("files-picker-choose"),
        (false, true) => t!("files-picker-change"),
    };
    rsx! {
        div { class: "file-field", "data-testid": "{testid}",
            if id.is_some() { span { class: "media-thumb", {thumb} } }
            // With no file the name is a hint ("No file chosen"), marked so that what the field holds reads as nothing.
            span { class: "file-field-name", "data-testid": "{testid}-name", "data-placeholder": if id.is_none() { Some("true") } else { None }, "{name}" }
            div { class: "file-field-actions",
                button {
                    id: "{testid}-input", class: "btn btn-default", r#type: "button", disabled, "data-testid": "{testid}-choose",
                    onclick: move |_| open.set(true),
                    "{choose}"
                }
                if id.is_some() && !required {
                    button {
                        class: "btn btn-default", r#type: "button", disabled, "data-testid": "{testid}-remove",
                        onclick: move |_| onchange.call(String::new()),
                        {t!("files-picker-remove")}
                    }
                }
            }
        }
        if open() {
            Chooser {
                images_only,
                limit,
                on_pick: move |picked: i64| {
                    open.set(false);
                    onchange.call(picked.to_string());
                },
                on_close: move |_| open.set(false),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_list_says_what_to_do_and_a_search_with_no_match_says_so() {
        let none = empty_text("", false);
        assert!(
            none.contains("No files yet") && none.contains("Upload one"),
            "{none}"
        );
        assert!(empty_text("  ", true).contains("No pictures yet"));
        assert_eq!(empty_text("cat", false), t!("files-library-no-match"));
        assert_eq!(empty_text("cat", true), t!("files-library-no-match"));
    }

    /// Every language says that the file uploaded here is chosen at once, and none still tells the editor to pick it from the list.
    #[test]
    fn the_empty_texts_say_an_uploaded_file_is_chosen_at_once() {
        let said = |tag: &str, key: &str| {
            let c =
                crate::i18n::languages::catalogue(tag).and_then(|c| c.get(key).map(str::to_string));
            c.unwrap_or_default()
        };
        for key in ["files-picker-empty", "files-picker-empty-images"] {
            let en = said("en", key);
            assert!(
                en.contains("it is chosen at once") && !en.contains("pick it here"),
                "{en}"
            );
            let ar = said("ar", key);
            assert!(ar.contains("فورًا") && !ar.contains("من هنا"), "{ar}");
        }
        assert_eq!(said("en", "files-picker-title-image"), "Choose a picture");
        assert_eq!(said("en", "files-picker-title"), "Choose a file");
    }
}
