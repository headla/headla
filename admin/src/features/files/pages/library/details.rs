//! The details of one file: a large picture, the facts, the title, name, description and the fields the project added to change, and the
//! download and the removal.

use crate::api::binary;
use crate::app::state::AppState;
use crate::components::{icons, Confirm, TextField, Textarea};
use crate::features::files::size::human;
use crate::features::files::views::{dimensions, moment};
use crate::features::files::{api as files_api, AssetImage};
use crate::features::items::{use_part, PartFields};
use crate::i18n::{isolate, t};
use crate::platform::blob;
use dioxus::prelude::*;
use headla_core::files::{is_own_field, name::fitting_name, COLLECTION};
use headla_core::Key;
use headla_wire::files::{File, FileChange};

/// The facts as a list of terms and what they say.
fn facts(file: &File) -> Vec<(String, String)> {
    let mut rows = vec![
        (t!("common-type"), file.file_type.clone()),
        (t!("files-library-size"), human(file.size)),
    ];
    let pixels = dimensions(file);
    if !pixels.is_empty() {
        rows.push((t!("files-library-dimensions"), pixels));
    }
    if let Some(added) = file.date_created.as_deref() {
        rows.push((t!("files-library-added"), isolate(&moment(added))));
    }
    rows
}

/// What the form changes: only what differs from the file.
fn changes(file: &File, (title, name, description): (&str, &str, &str)) -> Option<FileChange> {
    let differs = |now: &str, was: Option<&str>| now.trim() != was.unwrap_or_default();
    let change = FileChange {
        title: differs(title, file.title.as_deref()).then(|| title.trim().to_string()),
        filename: differs(name, Some(&file.filename)).then(|| name.trim().to_string()),
        description: differs(description, file.description.as_deref())
            .then(|| description.trim().to_string()),
        ..FileChange::default()
    };
    (change != FileChange::default()).then_some(change)
}

/// The name the bytes of `file` are saved under: it fits their type as the server sent it (issue #1494), as a file kept before that rule may have
/// another ending.
fn saved_as(file: &File, content_type: &str) -> String {
    fitting_name(&file.filename, &[content_type, &file.file_type])
}

/// Fetch the bytes with the token and offer them as a download.
fn download(st: AppState, file: &File) {
    let file = file.clone();
    let id = file.id;
    spawn(async move {
        match binary::asset(st, &format!("/assets/{id}?download")).await {
            Ok(asset) => {
                let name = saved_as(&file, &asset.content_type);
                blob::save(&name, &asset.bytes, &asset.content_type);
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[component]
pub fn Details(
    file: File,
    on_close: EventHandler<()>,
    on_changed: EventHandler<()>,
    on_removed: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let mut title = use_signal(|| file.title.clone().unwrap_or_default());
    let mut name = use_signal(|| file.filename.clone());
    let mut description = use_signal(|| file.description.clone().unwrap_or_default());
    let mut confirming = use_signal(|| false);
    let id = file.id;
    let added = use_part(COLLECTION, Key::from(id), |f| !is_own_field(f));
    let pending = changes(&file, (&title(), &name(), &description()));
    let can_save = (pending.is_some() || added.changed()) && !name().trim().is_empty();
    let save = {
        let (pending, added) = (pending.clone(), added.clone());
        move |_| {
            let Some(sent) = added.sending() else {
                return;
            };
            let mut change = pending.clone().unwrap_or_default();
            change.added = sent.values.clone();
            let added = added.clone();
            spawn(async move {
                match files_api::change(st, id, &change).await {
                    Ok(kept) => {
                        // The server may have cleaned the name or added an ending; what was typed meanwhile stays.
                        if change.filename.as_deref() == Some(name().trim()) {
                            name.set(kept.filename);
                        }
                        added.saved(st, sent);
                        st.notify(t!("files-details-saved"), false);
                        on_changed.call(());
                    }
                    Err(e) => added.refused(&e),
                }
            });
        }
    };
    let take_away = move |_| {
        confirming.set(false);
        spawn(async move {
            match files_api::remove(st, id).await {
                Ok(()) => {
                    st.notify(t!("files-details-deleted"), false);
                    on_removed.call(());
                }
                Err(e) => st.notify(e, true),
            }
        });
    };
    let for_download = file.clone();
    rsx! {
        aside { class: "media-details", "aria-label": t!("common-details"), "data-testid": "media-details",
            div { class: "media-details-head",
                h2 { "{file.label()}" }
                button {
                    class: "btn btn-subtle icon-btn", r#type: "button", "data-testid": "media-details-close",
                    "aria-label": t!("files-details-close"),
                    onclick: move |_| on_close.call(()),
                    {icons::icon("x", 16)}
                }
            }
            if file.is_image() {
                div { class: "media-preview",
                    AssetImage { key: "{file.id}", id: file.id, alt: file.label().to_string(), width: 640, testid: "media-preview" }
                }
            }
            dl { class: "media-facts",
                for (term, what) in facts(&file) {
                    div { key: "{term}", dt { "{term}" } dd { "{what}" } }
                }
            }
            TextField { label: t!("files-details-title-field"), value: title(), placeholder: t!("files-details-title-hint"), oninput: move |v| title.set(v), testid: "media-title" }
            TextField { label: t!("files-details-filename"), value: name(), required: true, placeholder: t!("files-details-filename-hint"), oninput: move |v| name.set(v), testid: "media-filename" }
            div { class: "field",
                label { class: "label", r#for: "media-description", {t!("common-description")} }
                Textarea { id: "media-description", value: description(), placeholder: t!("files-details-description-hint"), oninput: move |v| description.set(v), testid: "media-description" }
            }
            PartFields { part: added.clone() }
            if !added.error().is_empty() { div { class: "alert alert-error", role: "alert", "{added.error()}" } }
            div { class: "media-actions",
                button { class: "btn btn-filled", r#type: "button", disabled: !can_save, "data-testid": "media-save", onclick: save, {t!("common-save")} }
                button { class: "btn btn-default", r#type: "button", "data-testid": "media-download", onclick: move |_| download(st, &for_download),
                    {icons::icon("download", 16)} {t!("files-details-download")}
                }
                button { class: "btn btn-danger", r#type: "button", "data-testid": "media-delete", onclick: move |_| confirming.set(true),
                    {icons::icon("trash", 16)} {t!("common-delete")}
                }
            }
            if confirming() {
                Confirm {
                    title: t!("files-details-delete-title"),
                    text: t!("files-details-delete-text", name = crate::i18n::isolate(file.label())),
                    confirm_label: t!("common-delete"),
                    on_confirm: take_away,
                    on_close: move |_| confirming.set(false),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> File {
        File {
            id: 1,
            filename: "a.png".into(),
            title: Some("A".into()),
            file_type: "image/png".into(),
            size: 2048,
            width: Some(8),
            height: Some(4),
            ..File::default()
        }
    }

    #[test]
    fn only_what_differs_is_sent_and_nothing_when_nothing_does() {
        let f = file();
        assert_eq!(changes(&f, ("A", "a.png", "")), None);
        assert_eq!(
            changes(&f, (" A ", "a.png", "  ")),
            None,
            "spaces are not a change"
        );
        let c = changes(&f, ("B", "a.png", "words")).unwrap();
        assert_eq!(
            (c.title.as_deref(), c.filename, c.description.as_deref()),
            (Some("B"), None, Some("words"))
        );
    }

    #[test]
    fn a_download_is_saved_under_a_name_that_fits_its_bytes() {
        let old = File {
            filename: "a.png.bat".into(),
            ..file()
        };
        assert_eq!(saved_as(&old, "text/plain"), "a.png.bat.txt");
        assert_eq!(
            saved_as(&file(), "application/octet-stream"),
            "a.png",
            "the type found at the upload"
        );
    }

    #[test]
    fn the_facts_leave_out_what_a_file_does_not_have() {
        let rows = facts(&file());
        let terms: Vec<&str> = rows.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(terms, ["Type", "Size", "Dimensions"]);
        assert_eq!(rows[1].1, "2.0 KB");
        assert_eq!(rows[2].1, "8 × 4 px");
    }
}
