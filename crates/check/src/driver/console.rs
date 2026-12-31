//! What the page tells in its console: the errors it wrote and the exceptions it threw (a panic of
//! the admin is one), kept so that a step that fails can say why.

use chromiumoxide::cdp::js_protocol::runtime::{
    EnableParams, EventConsoleApiCalled, EventExceptionThrown,
};
use chromiumoxide::Page;
use futures::StreamExt;
use std::sync::{Arc, Mutex};

/// How much of one message is kept.
const KEPT: usize = 2500;

/// The shared list the listeners write to.
pub type Errors = Arc<Mutex<Vec<String>>>;

/// Start listening on `page`.
pub async fn listen(page: &Page) -> Errors {
    let errors = Errors::default();
    let _ = page.execute(EnableParams::default()).await;
    if let Ok(mut calls) = page.event_listener::<EventConsoleApiCalled>().await {
        let into = errors.clone();
        tokio::spawn(async move {
            while let Some(call) = calls.next().await {
                if format!("{:?}", call.r#type)
                    .to_lowercase()
                    .contains("error")
                {
                    let words: Vec<String> = call
                        .args
                        .iter()
                        .map(|a| {
                            a.value.as_ref().map_or_else(
                                || a.description.clone().unwrap_or_default(),
                                |v| v.to_string(),
                            )
                        })
                        .collect();
                    keep(&into, words.join(" "));
                }
            }
        });
    }
    if let Ok(mut thrown) = page.event_listener::<EventExceptionThrown>().await {
        let into = errors.clone();
        tokio::spawn(async move {
            while let Some(e) = thrown.next().await {
                let d = &e.exception_details;
                let text = d
                    .exception
                    .as_ref()
                    .and_then(|x| x.description.clone())
                    .unwrap_or_else(|| d.text.clone());
                keep(&into, format!("exception: {text}"));
            }
        });
    }
    errors
}

fn keep(into: &Errors, text: String) {
    if let Ok(mut all) = into.lock() {
        all.push(text.chars().take(KEPT).collect());
    }
}
