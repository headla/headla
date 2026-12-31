//! A pointer pressed, moved and let go at points of the window, with the browser's own input events (`Input.dispatchMouseEvent` and
//! `Input.dispatchTouchEvent` of the DevTools protocol), so the page sees the pointer, mouse and touch events a person makes, the
//! browser's own touch-action and scrolling included (issue #247: dragging a slider).
//!
//! A file of its own and not part of `input.rs` (the closest, with `click` and `hover`): that file is at 250 lines and these
//! three moves would take it over 300.

use super::Admin;
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchMouseEventParams, DispatchMouseEventType, DispatchTouchEventParams,
    DispatchTouchEventReturns, DispatchTouchEventType, MouseButton, TouchPoint,
};
use chromiumoxide::types::MethodId;
use chromiumoxide::{Command, Method};
use serde::Serialize;
use std::time::Duration;

/// What drags: the mouse with its main button, or one finger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pointer {
    Mouse,
    Touch,
}

/// A part of a drag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
}

impl Admin {
    /// Press, move or let go the pointer at (`x`, `y`) in the window.
    pub async fn pointer(
        &self,
        by: Pointer,
        phase: Phase,
        (x, y): (f64, f64),
    ) -> Result<(), String> {
        let sent = async {
            match by {
                Pointer::Mouse => self
                    .page
                    .execute(mouse(phase, x, y)?)
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                Pointer::Touch if phase == Phase::Up => self
                    .page
                    .execute(TouchEnd::new())
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
                Pointer::Touch => self
                    .page
                    .execute(touch(phase, x, y))
                    .await
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            }
        };
        tokio::time::timeout(Duration::from_secs(15), sent)
            .await
            .map_err(|_| format!("a {by:?} {phase:?} took more than 15 s"))?
            .map_err(|e| format!("could not send a {by:?} {phase:?} at {x:.0},{y:.0}: {e}"))
    }
}

/// The mouse event of a phase, with the main button held from the press to the release.
fn mouse(phase: Phase, x: f64, y: f64) -> Result<DispatchMouseEventParams, String> {
    let (kind, held) = match phase {
        Phase::Down => (DispatchMouseEventType::MousePressed, 1),
        Phase::Move => (DispatchMouseEventType::MouseMoved, 1),
        Phase::Up => (DispatchMouseEventType::MouseReleased, 0),
    };
    DispatchMouseEventParams::builder()
        .r#type(kind)
        .x(x)
        .y(y)
        .button(MouseButton::Left)
        .buttons(held)
        .click_count(1)
        .build()
}

/// The touch event of a press or a move: one finger.
fn touch(phase: Phase, x: f64, y: f64) -> DispatchTouchEventParams {
    let kind = match phase {
        Phase::Down => DispatchTouchEventType::TouchStart,
        Phase::Move | Phase::Up => DispatchTouchEventType::TouchMove,
    };
    DispatchTouchEventParams::new(kind, vec![TouchPoint::new(x, y)])
}

/// The finger lifted: `Input.dispatchTouchEvent` of type `touchEnd` with an empty list of points. The library's own command leaves an
/// empty list out, and the browser refuses a call without the list.
#[derive(Serialize, Debug)]
struct TouchEnd {
    r#type: &'static str,
    #[serde(rename = "touchPoints")]
    touch_points: Vec<TouchPoint>,
}

impl TouchEnd {
    fn new() -> Self {
        TouchEnd {
            r#type: "touchEnd",
            touch_points: vec![],
        }
    }
}

impl Method for TouchEnd {
    fn identifier(&self) -> MethodId {
        DispatchTouchEventParams::IDENTIFIER.into()
    }
}

impl Command for TouchEnd {
    type Response = DispatchTouchEventReturns;
}
