//! The two views of the library: a grid of thumbnails and a list with the facts of each file. Each file is one button (a target of 44 pixels or
//! more on a phone), and the one that is chosen says so with `aria-pressed`.

use super::size::human;
use super::AssetImage;
use crate::components::icons::lucide::Lucide;
use crate::components::MomentText;
use crate::i18n::{dates, env, t};
use dioxus::prelude::*;
use headla_wire::files::File;

/// Which icon stands for a file that is not a picture.
fn kind_icon(file: &File) -> &'static str {
    match file.file_type.as_str() {
        "application/pdf" | "text/plain" | "text/csv" => "file-text",
        _ => "file",
    }
}

/// The picture of a file, or the icon of its kind.
#[component]
pub fn Thumb(file: File, #[props(default = 240)] width: u32) -> Element {
    if file.is_image() {
        rsx! { AssetImage { id: file.id, alt: String::new(), width } }
    } else {
        rsx! { span { class: "asset-kind", Lucide { name: kind_icon(&file).to_string(), size: 28 } } }
    }
}

/// The thumbnails, each with its title.
#[component]
pub fn Grid(files: Vec<File>, selected: Option<i64>, on_pick: EventHandler<i64>) -> Element {
    rsx! {
        ul { class: "media-grid", "aria-label": t!("files-library-list-of-files"), "data-testid": "media-grid",
            for f in files.iter().cloned() {
                li { key: "{f.id}", class: "media-card",
                    button {
                        class: if selected == Some(f.id) { "media-tile selected" } else { "media-tile" },
                        r#type: "button",
                        "aria-pressed": "{selected == Some(f.id)}",
                        "data-testid": "file-{f.id}",
                        onclick: move |_| on_pick.call(f.id),
                        span { class: "media-thumb", Thumb { file: f.clone() } }
                        span { class: "media-name", "{f.label()}" }
                    }
                }
            }
        }
    }
}

/// How big a picture is: `640 × 480`, or nothing for a file that has no size in pixels.
pub fn dimensions(file: &File) -> String {
    match (file.width, file.height) {
        (Some(w), Some(h)) => t!("files-library-pixels", width = w, height = h),
        _ => String::new(),
    }
}

/// A moment in the reader's format.
pub fn moment(s: &str) -> String {
    dates::time(s, &env()).unwrap_or_else(|| s.to_string())
}

/// The files as a table: a small picture, the name, the type, the size, the pixels and when it was added.
#[component]
pub fn List(files: Vec<File>, selected: Option<i64>, on_pick: EventHandler<i64>) -> Element {
    rsx! {
        div { class: "table-wrap",
            table { class: "table media-list", "aria-label": t!("files-library-list-of-files"), "data-testid": "media-list",
                thead { tr {
                    th { scope: "col", span { class: "sr-only", {t!("files-library-preview")} } }
                    th { scope: "col", {t!("common-name")} }
                    th { scope: "col", {t!("common-type")} }
                    th { scope: "col", {t!("files-library-size")} }
                    th { scope: "col", {t!("files-library-dimensions")} }
                    th { scope: "col", {t!("files-library-added")} }
                } }
                tbody {
                    for f in files.iter().cloned() {
                        tr { key: "{f.id}", class: if selected == Some(f.id) { "selected" } else { "" },
                            td { class: "media-mini", Thumb { file: f.clone(), width: 80 } }
                            td {
                                button {
                                    class: "media-link", r#type: "button", "aria-pressed": "{selected == Some(f.id)}", "data-testid": "file-{f.id}",
                                    onclick: move |_| on_pick.call(f.id),
                                    "{f.label()}"
                                }
                            }
                            td { "{f.file_type}" }
                            td { "{human(f.size)}" }
                            td { "{dimensions(&f)}" }
                            td { MomentText { first: moment(f.date_created.as_deref().unwrap_or_default()) } }
                        }
                    }
                }
            }
        }
    }
}
