//! Holding a page's requests before they are sent (issue #344), with the browser's own interception (`Fetch` of the DevTools
//! protocol): a step can make the order of two requests certain, for example a request of the next page that must not leave before an
//! answer to the page before it has arrived. A held request is sent as it is when it is let go, with the cookies of that moment, or
//! refused: the page gets an answer the step wrote and the server never sees the request (issue #418).

use super::Admin;
use chromiumoxide::cdp::browser_protocol::fetch::{
    ContinueRequestParams, DisableParams, EnableParams, EventRequestPaused, FailRequestParams,
    FulfillRequestParams, HeaderEntry, RequestPattern, RequestStage,
};
use chromiumoxide::cdp::browser_protocol::network::ErrorReason;
use chromiumoxide::listeners::EventStream;
use futures::StreamExt;
use std::time::Duration;

/// Requests held until they are let go.
pub struct Holding {
    paused: EventStream<EventRequestPaused>,
    held: Vec<chromiumoxide::cdp::browser_protocol::fetch::RequestId>,
}

impl Admin {
    /// From now on, the page's requests whose address ends with `call` wait before they are sent.
    pub async fn hold(&self, call: &str) -> Result<Holding, String> {
        let paused = self
            .page
            .event_listener::<EventRequestPaused>()
            .await
            .map_err(|e| e.to_string())?;
        let pattern = RequestPattern::builder()
            .url_pattern(format!("*{call}"))
            .request_stage(RequestStage::Request)
            .build();
        self.page
            .execute(EnableParams::builder().pattern(pattern).build())
            .await
            .map_err(|e| e.to_string())?;
        let mut h = Holding {
            paused,
            held: vec![],
        };
        self.prove(&mut h, call).await?;
        Ok(h)
    }

    /// Send requests for [`probe_url`] until one is held: `Fetch.enable` is answered before it reaches the network of the browser, and
    /// a request sent within a few milliseconds of it (the press of a button right after `hold`) goes through unheld on a busy
    /// machine (#1996). The probe never reaches the server.
    async fn prove(&self, h: &mut Holding, call: &str) -> Result<(), String> {
        let send = format!("(fetch({:?}).catch(() => {{}}), true)", probe_url(call));
        let end = tokio::time::Instant::now() + super::WAIT;
        while tokio::time::Instant::now() < end {
            self.eval::<bool>(&send).await?;
            let attempt = tokio::time::Instant::now() + Duration::from_millis(500);
            while let Ok(Some(e)) = tokio::time::timeout_at(attempt, h.paused.next()).await {
                if is_probe(&e.request.url) {
                    self.refuse_probe(e.request_id.clone()).await;
                    return Ok(());
                }
                h.held.push(e.request_id.clone());
            }
        }
        Err(format!("the hold on {call} did not take effect"))
    }

    async fn refuse_probe(&self, id: chromiumoxide::cdp::browser_protocol::fetch::RequestId) {
        let lost = FailRequestParams::new(id, ErrorReason::Failed);
        let _ = self.page.execute(lost).await;
    }

    /// The next held request that is no probe; a probe that comes late is refused on the way.
    async fn next_held(&self, h: &mut Holding) -> Option<EventRequestPaused> {
        while let Some(e) = h.paused.next().await {
            if !is_probe(&e.request.url) {
                return Some(e.as_ref().clone());
            }
            self.refuse_probe(e.request_id.clone()).await;
        }
        None
    }

    /// Wait until one more request is held; false when none came within the longest wait.
    pub async fn one_held(&self, h: &mut Holding) -> bool {
        match tokio::time::timeout(super::WAIT, self.next_held(h)).await {
            Ok(Some(e)) => {
                h.held.push(e.request_id.clone());
                true
            }
            _ => false,
        }
    }

    /// Like [`Admin::one_held`], for a request of this method: one of another method (the read before the save at the same address) goes on.
    pub async fn one_held_by(&self, h: &mut Holding, method: &str) -> bool {
        let next = async {
            while let Some(e) = self.next_held(h).await {
                if e.request.method == method {
                    h.held.push(e.request_id.clone());
                    return true;
                }
                let _ = self
                    .page
                    .execute(ContinueRequestParams::new(e.request_id.clone()))
                    .await;
            }
            false
        };
        tokio::time::timeout(super::WAIT, next)
            .await
            .unwrap_or(false)
    }

    /// Send every request held so far. Later ones are still held.
    pub async fn send_held(&self, h: &mut Holding) {
        for id in h.held.drain(..) {
            let _ = self.page.execute(ContinueRequestParams::new(id)).await;
        }
    }

    /// Lose every request held so far, as a broken connection does: none of them reaches the server. Later ones are still held.
    pub async fn lose(&self, h: &mut Holding) {
        for id in h.held.drain(..) {
            let lost = FailRequestParams::new(id, ErrorReason::ConnectionFailed);
            let _ = self.page.execute(lost).await;
        }
    }

    /// Let every held request go, and any that comes within a moment, then stop holding. How many went.
    pub async fn let_go(&self, mut h: Holding) -> usize {
        while let Ok(Some(e)) =
            tokio::time::timeout(Duration::from_millis(300), self.next_held(&mut h)).await
        {
            h.held.push(e.request_id.clone());
        }
        let sent = h.held.len();
        self.send_held(&mut h).await;
        let _ = self.page.execute(DisableParams::default()).await;
        sent
    }

    /// Answer every held request with `status` and the JSON body `body_base64` (base64, as the protocol carries it) instead of
    /// sending it, then stop holding. How many were refused.
    pub async fn refuse(&self, h: Holding, status: i64, body_base64: &str) -> usize {
        for id in &h.held {
            let mut answer = FulfillRequestParams::new(id.clone(), status);
            answer.response_headers = Some(vec![HeaderEntry::new(
                "content-type",
                "application/problem+json",
            )]);
            answer.body = Some(body_base64.to_string().into());
            let _ = self.page.execute(answer).await;
        }
        let _ = self.page.execute(DisableParams::default()).await;
        h.held.len()
    }
}

/// Where a request that proves a hold goes: the held address behind a folder no page has.
fn probe_url(call: &str) -> String {
    format!("{PROBE}{call}")
}

const PROBE: &str = "/_hold-probe";

fn is_probe(url: &str) -> bool {
    url.contains(PROBE)
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
