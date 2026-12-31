//! Issue #242: the Webhooks page. An administrator makes a webhook in the dialog (its key is shown once), opens it from the list, sends a
//! test (the receiver answers and the page says so, and the delivery is listed), and deletes it.

use crate::driver::Admin;
use crate::report::Report;
use crate::wait::WORKER;
use headla::libs::net::sign::signature;
use headla_testkit::receiver::{Receiver, Seen};
use std::time::Duration;

crate::steps::auto_step!(local "webhook-page", 399, |c, r| {
    if let Some(admin) = c.admin {
        webhook_page(admin, c.base, r).await;
    }
});

const NAME: &str = "Rebuild the self-test site";

/// The row of the webhook with this name.
fn row_of(name: &str) -> String {
    format!("[...document.querySelectorAll('[data-testid=webhook-row]')].find(r => r.innerText.includes({name:?}))")
}

/// Fill the dialog and make the webhook; returns its key, read from the dialog.
async fn make(a: &Admin, url: &str) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-webhooks").await?;
    a.wait("[data-testid=webhooks-table]").await?;
    a.click("[data-testid=new-webhook]").await?;
    a.wait("[data-testid=webhook-modal]").await?;
    a.type_into("[data-testid=webhook-name]", NAME).await?;
    a.type_into("[data-testid=webhook-url]", url).await?;
    a.click("[data-testid=webhook-create]").await?;
    a.wait("[data-testid=webhook-secret]").await?;
    let secret = a.text("[data-testid=webhook-secret]").await?;
    if !secret.starts_with("whsec_") || secret.len() < 30 {
        return Err(format!("the key looks wrong: \"{secret}\""));
    }
    a.click("[data-testid=webhook-done]").await?;
    a.wait_until(
        "the new webhook in the list",
        &format!("!!({})", row_of(NAME)),
    )
    .await?;
    Ok(secret)
}

/// Open the webhook `id` from the list: a click on its row opens its page (issue #252), with no panel in the way.
async fn open(a: &Admin, id: &str) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-webhooks").await?;
    a.click(&format!("[data-testid=webhook-row][data-id=\"{id}\"]"))
        .await?;
    a.wait_until(
        "the webhook page",
        &format!("location.pathname === '/admin/webhooks/{id}'"),
    )
    .await?;
    a.wait("[data-testid=webhook-test]").await
}

/// The test delivery at the receiver, within `limit`. Other events (an item change of an earlier step) can
/// come first, so the wait looks for the `webhook.test` event itself, not for the first request of any kind. The receiver's own
/// wait does the waiting (issue #989).
async fn test_delivery(receiver: &Receiver, limit: Duration) -> Result<Seen, String> {
    let test = |s: &Seen| s.header("x-headla-event") == "webhook.test";
    let seen = receiver.within(limit, |all| all.iter().any(test)).await;
    seen.into_iter().find(test).ok_or_else(|| {
        let secs = limit.as_secs().max(1);
        format!("timed out after {secs} s waiting for the test delivery at the receiver")
    })
}

/// Send a test: the page says what the receiver answered, and the receiver got a signed request. The test is
/// sent inline, not as a job, so there is no worker to wait for: the page shows the answer once it is sent.
async fn test(a: &Admin, receiver: &Receiver, secret: &str) -> Result<(), String> {
    a.click("[data-testid=webhook-test]").await?;
    a.wait("[data-testid=webhook-test-result]").await?;
    let said = a.text("[data-testid=webhook-test-result]").await?;
    if !said.contains("The receiver answered 200") {
        return Err(format!("the test result says \"{said}\""));
    }
    a.wait("[data-testid=delivery-row]").await?;
    let first = test_delivery(receiver, WORKER).await?;
    let stamp: u64 = first.header("x-headla-timestamp").parse().unwrap_or(0);
    if first.header("x-headla-signature") != signature(secret, stamp, &first.body) {
        return Err("the test delivery is not signed with the key the dialog showed".into());
    }
    Ok(())
}

/// Delete from the page: the list no longer has it.
async fn delete(a: &Admin) -> Result<(), String> {
    a.click("[data-testid=webhook-delete]").await?;
    a.click("[data-testid=confirm-yes]").await?;
    a.wait("[data-testid=webhooks-table]").await?;
    a.wait_until(
        "the list without the webhook",
        &format!("!({})", row_of(NAME)),
    )
    .await
}

async fn run(a: &Admin, base: &str) -> Result<String, String> {
    let receiver = Receiver::start(&[], 200).await;
    let secret = make(a, &receiver.url).await?;
    let id: String = a.eval(&format!("({})?.dataset.id || ''", row_of(NAME))).await?;
    super::logged::names_and_opens(a, base, &id).await?;
    open(a, &id).await?;
    test(a, &receiver, &secret).await?;
    delete(a).await?;
    Ok("a webhook was made in the dialog (its key shown once), its activity entry named the collection in English and Arabic and opened its page, it was opened from the list, a test delivery reached the receiver signed with that key and the page showed its answer and listed it, and Delete took it out of the list".into())
}

pub async fn webhook_page(a: &Admin, base: &str, r: &mut Report) {
    match run(a, base).await {
        Ok(d) => r.record("webhook-page", true, d),
        Err(e) => r.record(
            "webhook-page",
            false,
            format!("{e} (at {})", a.path().await),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Send one request to the receiver with this event header and read its answer.
    async fn send(url: &str, event: &str) {
        let at = url.trim_start_matches("http://").trim_end_matches("/hook");
        let mut s = tokio::net::TcpStream::connect(at).await.expect("the receiver listens");
        let head = format!("POST /hook HTTP/1.1\r\nhost: {at}\r\nx-headla-event: {event}\r\ncontent-length: 2\r\n\r\n{{}}");
        s.write_all(head.as_bytes()).await.expect("the request is sent");
        let mut answer = Vec::new();
        let _ = s.read_to_end(&mut answer).await;
    }

    // The closest existing test is `the_wait_ends_when_the_condition_holds_and_returns_what_was_found` in
    // `wait.rs`: it covers the polling loop, not which request of a receiver is the test delivery, so it cannot
    // be extended; no other test in this crate starts a receiver.
    #[tokio::test]
    async fn the_test_delivery_is_found_when_another_event_came_first() {
        let receiver = Receiver::start(&[], 200).await;
        send(&receiver.url, "item.created").await;
        let url = receiver.url.clone();
        let later = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            send(&url, "webhook.test").await;
        });
        let found = test_delivery(&receiver, Duration::from_secs(5)).await;
        let _ = later.await;
        assert_eq!(found.map(|s| s.header("x-headla-event").to_string()), Ok("webhook.test".into()));
    }

    #[tokio::test]
    async fn no_test_delivery_within_the_limit_says_what_it_waited_for() {
        let receiver = Receiver::start(&[], 200).await;
        send(&receiver.url, "item.created").await;
        let found = test_delivery(&receiver, Duration::from_millis(200)).await;
        assert_eq!(found.err(), Some("timed out after 1 s waiting for the test delivery at the receiver".into()));
    }
}
