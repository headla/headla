//! The media library: every file as thumbnails or as a list, a search, a drop zone to upload, and the details of the chosen file. What a person
//! sees follows their grants on the collection `files`: a person who may not read it gets the server's refusal; one who may not upload,
//! change or remove gets it when they try.

mod details;

use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::icons::lucide::Lucide;
use crate::components::{Alert, ErrorAlert, Loader, PageHead, Pagination};
use crate::features::files;
use crate::features::files::api::{self as files_api, PAGE};
use crate::features::files::upload::Uploader;
use crate::features::files::views::{Grid, List};
use crate::i18n::t;
use crate::platform::focus::focus_selector;
use crate::router::Route;
use details::Details;
use dioxus::prelude::*;
use headla_wire::files::File;

/// How the files are laid out.
#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    Grid,
    List,
}

/// The two buttons that switch the view; the one in use is pressed.
#[component]
fn Switch(view: Signal<View>) -> Element {
    let button = |this: View, icon: &'static str, label: String, testid: &'static str| {
        let mut view = view;
        rsx! {
            button {
                class: if view() == this { "btn btn-default icon-btn active" } else { "btn btn-default icon-btn" },
                r#type: "button", "aria-pressed": "{view() == this}", "aria-label": "{label}", "data-testid": testid,
                onclick: move |_| view.set(this),
                Lucide { name: icon.to_string(), size: 18 }
            }
        }
    };
    let (grid, list) = (
        button(
            View::Grid,
            "layout-grid",
            t!("files-library-grid"),
            "media-view-grid",
        ),
        button(
            View::List,
            "list",
            t!("files-library-list"),
            "media-view-list",
        ),
    );
    rsx! {
        div { class: "media-switch", role: "group", "aria-label": t!("files-library-view"), {grid} {list} }
    }
}

/// The page of files, or why there are none.
fn body(
    files: &[File],
    searching: bool,
    view: View,
    (selected, on_pick): (Option<i64>, EventHandler<i64>),
) -> Element {
    if files.is_empty() {
        let text = if searching {
            t!("files-library-no-match")
        } else {
            t!("files-library-empty")
        };
        return rsx! { p { class: "dimmed", "data-testid": "media-empty", "{text}" } };
    }
    match view {
        View::Grid => rsx! { Grid { files: files.to_vec(), selected, on_pick } },
        View::List => rsx! { List { files: files.to_vec(), selected, on_pick } },
    }
}

/// The file whose details are open, from the page of the list or, when it is not on it, the one the address asks for (`asked`, with why it could
/// not be read).
fn shown(
    files: &[File],
    selected: Option<i64>,
    asked: Option<(i64, Result<File, Refused>)>,
) -> (Option<File>, Option<Refused>) {
    let Some(id) = selected else {
        return (None, None);
    };
    if let Some(file) = files.iter().find(|f| f.id == id) {
        return (Some(file.clone()), None);
    }
    match asked.filter(|(of, _)| *of == id) {
        Some((_, Ok(file))) => (Some(file), None),
        Some((_, Err(why))) => (None, Some(why)),
        None => (None, None),
    }
}

/// Why the file of the address is not shown. One that is not there says what to do next, and closing the message goes to the library.
#[component]
fn NotShown(why: Refused) -> Element {
    let st = use_context::<AppState>();
    if why.code != headla_wire::answer::RESOURCE_NOT_FOUND {
        return rsx! { ErrorAlert { text: why.message } };
    }
    rsx! {
        Alert {
            color: "orange", icon: "triangle-exclamation-point", role: "status".to_string(), testid: "file-missing",
            title: t!("files-library-missing-title"),
            on_close: move |()| show(st, files::Route::Library),
            {t!("files-library-missing-text")}
        }
    }
}

/// Go to the page of a file, or to the library with no file open. The files stay where they are on the screen: the page is the same.
fn show(st: AppState, route: files::Route) {
    st.go_in_place(Route::Files(route));
}

/// The details of file `id` are closed: the address is that of the library again, so the same file can be opened from a link once more, and the
/// keyboard goes back to the button of the file.
fn close(st: AppState, id: i64) {
    focus_selector(&format!("[data-testid=file-{id}]"));
    show(st, files::Route::Library);
}

/// The library; `open` is the file whose details the address asks for (it may be on another page of the list). The address is the one place that
/// says which file is open: picking one and closing it change the address (issue #1470).
#[component]
pub fn LibraryPage(open: Option<i64>) -> Element {
    let st = use_context::<AppState>();
    let mut search = use_signal(String::new);
    let mut page = use_signal(|| 1usize);
    let mut refresh = use_signal(|| 0u32);
    let view = use_signal(|| View::Grid);
    let on_pick = use_callback(move |id| show(st, files::Route::File(id)));
    let asked = use_resource(use_reactive!(|open| {
        let _ = refresh();
        async move {
            match open {
                Some(id) => Some((id, files_api::get(st, id).await)),
                None => None,
            }
        }
    }));
    let found = use_resource(move || async move {
        let _ = ((st.version)(), refresh());
        files_api::page(st, &search(), false, PAGE, (page() - 1) * PAGE).await
    });
    let (files, total) = match &*found.read() {
        Some(Ok((files, total))) => (files.clone(), *total),
        Some(Err(e)) => {
            return rsx! { PageHead { icon: "image", title: t!("files-routes-files") } ErrorAlert { text: e.clone() } }
        }
        None => {
            return rsx! { PageHead { icon: "image", title: t!("files-routes-files") } Loader {} }
        }
    };
    let asked = asked.read().clone().flatten();
    let (chosen, missing) = shown(&files, open, asked);
    rsx! {
        PageHead { icon: "image", title: t!("files-routes-files"), subtitle: t!("files-library-subtitle") }
        Uploader { on_done: move |stored: Vec<i64>| if !stored.is_empty() { page.set(1); refresh += 1; } }
        div { class: "media-toolbar",
            input {
                class: "input", r#type: "search", value: "{search()}", "data-testid": "media-search",
                "aria-label": t!("files-library-search"), placeholder: t!("files-library-search-placeholder"),
                oninput: move |e| { search.set(e.value()); page.set(1); },
            }
            Switch { view }
        }
        if let Some(why) = missing { NotShown { why } }
        div { class: "media-layout",
            div { class: "media-main", "data-testid": "media-library",
                {body(&files, !search().trim().is_empty(), view(), (open, on_pick))}
                if total > PAGE { Pagination { page: page(), pages: total.div_ceil(PAGE), onchange: move |p| page.set(p) } }
            }
            // A list of one, so another file gets fields of its own: a key counts only in a list.
            for file in chosen {
                Details {
                    key: "{file.id}",
                    on_close: { let id = file.id; move |_| close(st, id) },
                    on_changed: move |_| refresh += 1,
                    on_removed: move |_| { refresh += 1; show(st, files::Route::Library); },
                    file,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // New test: the library had no pure code; the self-test step `media-library` opens the page.
    #[test]
    fn the_file_of_the_address_is_shown_when_the_page_of_the_list_does_not_hold_it() {
        let file = |id| File {
            id,
            ..File::default()
        };
        let page = [file(1), file(2)];
        let refused = || Some((9, Err(Refused::plain("Not found."))));
        assert_eq!(shown(&page, None, Some((9, Ok(file(9))))), (None, None));
        assert_eq!(shown(&page, Some(2), None), (Some(file(2)), None));
        let asked = shown(&page, Some(9), Some((9, Ok(file(9)))));
        assert_eq!(asked, (Some(file(9)), None));
        let gone = shown(&page, Some(9), refused());
        assert_eq!(gone, (None, Some(Refused::plain("Not found."))));
        assert_eq!(
            shown(&page, Some(8), refused()),
            (None, None),
            "the answer for another file says nothing about this one"
        );
    }
}
