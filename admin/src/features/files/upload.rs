//! The drop zone of the library: files dropped or chosen are read and sent one after the other, each with its state on the page (and said aloud),
//! and a failure says why (too large, a type that is not accepted, no permission) without stopping the others.

use crate::api::binary;
use crate::app::state::AppState;
use crate::components::FileInput;
use crate::i18n::{isolate, t};
use dioxus::html::FileData;
use dioxus::prelude::*;

/// Where a file is on its way.
#[derive(Clone, PartialEq, Debug)]
pub enum Progress {
    Waiting,
    Sending,
    Done,
    Failed(String),
}

/// One file of this visit and where it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Sending {
    pub name: String,
    pub state: Progress,
}

/// What the page says about one file.
fn line(s: &Sending) -> String {
    match &s.state {
        Progress::Waiting | Progress::Sending => {
            t!("files-library-uploading", name = isolate(&s.name))
        }
        Progress::Done => t!("files-library-uploaded", name = isolate(&s.name)),
        Progress::Failed(why) => t!(
            "files-library-upload-failed",
            name = isolate(&s.name),
            reason = isolate(why)
        ),
    }
}

/// Send each file; `list` is the page's account of them from index `base`. Returns the keys of the files that were stored.
async fn send_all(
    st: AppState,
    files: Vec<FileData>,
    mut list: Signal<Vec<Sending>>,
    base: usize,
) -> Vec<i64> {
    let mut stored = vec![];
    for (i, file) in files.iter().enumerate() {
        list.write()[base + i].state = Progress::Sending;
        let sent = match file.read_bytes().await {
            Ok(bytes) => binary::upload(st, &file.name(), &bytes).await.map(|f| f.id),
            Err(e) => Err(e.to_string()),
        };
        let state = match sent {
            Ok(id) => {
                stored.push(id);
                Progress::Done
            }
            Err(why) => Progress::Failed(why),
        };
        let said = line(&Sending {
            name: file.name(),
            state: state.clone(),
        });
        st.announce(said, matches!(state, Progress::Failed(_)));
        list.write()[base + i].state = state;
    }
    stored
}

/// The zone and the account of what was sent; `on_done` is called when a batch has ended, with the keys of the files that were stored.
/// `accept` limits what the file chooser offers (`image/*`); the server checks what comes in all the same.
#[component]
pub fn Uploader(on_done: EventHandler<Vec<i64>>, #[props(default)] accept: String) -> Element {
    let st = use_context::<AppState>();
    let mut list = use_signal(Vec::<Sending>::new);
    let mut busy = use_signal(|| false);
    let take = move |files: Vec<FileData>| {
        if files.is_empty() || busy() {
            return;
        }
        spawn(async move {
            busy.set(true);
            let base = list.peek().len();
            let added = files.iter().map(|f| Sending {
                name: f.name(),
                state: Progress::Waiting,
            });
            list.write().extend(added);
            let stored = send_all(st, files, list, base).await;
            busy.set(false);
            on_done.call(stored);
        });
    };
    rsx! {
        div { class: "media-upload", "data-testid": "media-upload",
            FileInput {
                onchange: move |_| {},
                on_files: take,
                multiple: true,
                accept: accept.clone(),
                quiet: true,
                disabled: busy(),
                testid: "media-file-input",
                label: t!("files-library-drop"),
                action: t!("files-library-upload"),
            }
            if !list.read().is_empty() {
                ul { class: "media-upload-list", "data-testid": "media-upload-list",
                    for (i, s) in list.read().iter().enumerate() {
                        li { key: "{i}", class: match s.state { Progress::Done => "done", Progress::Failed(_) => "failed", _ => "" }, "{line(s)}" }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_of_a_file_has_its_own_words_and_a_failure_says_why() {
        let one = |state| {
            line(&Sending {
                name: "a.png".into(),
                state,
            })
        };
        assert_eq!(one(Progress::Sending), "Uploading a.png…");
        assert_eq!(one(Progress::Waiting), one(Progress::Sending));
        assert_eq!(one(Progress::Done), "Uploaded a.png");
        assert_eq!(
            one(Progress::Failed("Too large.".into())),
            "a.png: Too large."
        );
        // The name is set apart from the words around it, in every state (issue #1324).
        crate::i18n::set_language("ar");
        let said = [
            Progress::Waiting,
            Progress::Sending,
            Progress::Done,
            Progress::Failed("Too large.".into()),
        ]
        .map(one);
        crate::i18n::set_language("en");
        for words in said {
            assert!(words.contains("\u{2068}a.png\u{2069}"), "{words}");
        }
    }
}
