//! A picture of a file in the page. The files are behind the sign-in, and an `<img src>` cannot send the bearer token, so the bytes are fetched
//! with it and shown from a temporary `blob:` address, which is given back when the picture goes away or another one replaces it.

use super::api::asset_path;
use crate::api::binary;
use crate::app::state::AppState;
use crate::components::icons::lucide::Lucide;
use crate::i18n::t;
use crate::platform::blob;
use dioxus::prelude::*;

/// The picture of file `id`, `width` pixels across when it is above 0 and the server can resize it, the original otherwise.
#[component]
pub fn AssetImage(
    id: i64,
    alt: String,
    #[props(default)] width: u32,
    #[props(default)] class: String,
    #[props(default)] testid: String,
) -> Element {
    let st = use_context::<AppState>();
    let mut held = use_signal(|| None::<String>);
    let loaded = use_resource(use_reactive!(|(id, width)| async move {
        let asset = binary::picture(st, &asset_path(id, width), &asset_path(id, 0)).await?;
        blob::object_url(&asset.bytes, &asset.content_type)
            .ok_or_else(|| t!("files-image-not-shown"))
    }));
    // A new address replaces the old one, which goes back to the browser.
    use_effect(move || {
        if let Some(Ok(url)) = &*loaded.read() {
            if let Some(old) = held.replace(Some(url.clone())).filter(|o| o != url) {
                blob::revoke(&old);
            }
        }
    });
    use_drop(move || {
        if let Some(url) = held.peek().clone() {
            blob::revoke(&url);
        }
    });
    // One `class` attribute: the image is styled by `asset-image` whatever the caller adds.
    let classes = ["asset-image", class.as_str()].join(" ");
    let state = loaded.read().clone();
    match state {
        Some(Ok(url)) => rsx! {
            img { class: "{classes}", src: "{url}", alt: "{alt}", "data-testid": "{testid}" }
        },
        Some(Err(e)) => rsx! {
            span { class: "asset-missing", title: "{e}", role: "img", "aria-label": "{e}", Lucide { name: "image-off".to_string(), size: 22 } }
        },
        None => {
            rsx! { span { class: "asset-loading", role: "img", "aria-label": t!("common-loading") } }
        }
    }
}
