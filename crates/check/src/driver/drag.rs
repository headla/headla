//! Dragging the way a person does: the browser's own mouse or touch events (so the page sees pointer events, with
//! the pointer captured as in a real drag), from one place of an element to another. A place is a fraction of the
//! element's box: `(0.0, 0.0)` is its top left corner, `(1.0, 1.0)` its bottom right one.

use super::measure::Scroll;
use super::Admin;
use chromiumoxide::cdp::browser_protocol::emulation::SetTouchEmulationEnabledParams;
use chromiumoxide::cdp::browser_protocol::input::{
    DispatchMouseEventParams, DispatchMouseEventType, DispatchTouchEventReturns, MouseButton,
    TouchPoint,
};

/// `Input.dispatchTouchEvent` with its list of touch points always sent: the library's own command leaves an empty list
/// out, and the browser refuses a `touchEnd` without one.
#[derive(Debug, Clone, serde::Serialize)]
struct Touch {
    #[serde(rename = "type")]
    kind: &'static str,
    #[serde(rename = "touchPoints")]
    points: Vec<TouchPoint>,
}

impl chromiumoxide::Method for Touch {
    fn identifier(&self) -> chromiumoxide::types::MethodId {
        "Input.dispatchTouchEvent".into()
    }
}

impl chromiumoxide::Command for Touch {
    type Response = DispatchTouchEventReturns;
}

/// How many moves a drag is made of between its two ends.
const MOVES: u32 = 8;

impl Admin {
    /// The window places of `from` and `to` inside the element, once it has been scrolled into view.
    async fn ends(
        &self,
        selector: &str,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Result<[(f64, f64); 2], String> {
        let [x, y, w, h] = self.measure(selector, Scroll::Center).await?;
        let at = |(fx, fy): (f64, f64)| (x + fx * w, y + fy * h);
        Ok([at(from), at(to)])
    }

    /// The places a drag passes through, its two ends included.
    fn stroke(a: (f64, f64), b: (f64, f64)) -> Vec<(f64, f64)> {
        (0..=MOVES)
            .map(|i| {
                let f = f64::from(i) / f64::from(MOVES);
                (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f)
            })
            .collect()
    }

    async fn mouse(&self, kind: DispatchMouseEventType, (x, y): (f64, f64)) -> Result<(), String> {
        let event = DispatchMouseEventParams::builder()
            .r#type(kind)
            .x(x)
            .y(y)
            .button(MouseButton::Left)
            .buttons(1)
            .click_count(1)
            .build()
            .map_err(|e| e.to_string())?;
        self.page
            .execute(event)
            .await
            .map(|_| ())
            .map_err(|e| format!("the mouse did not move: {e}"))
    }

    /// Press the mouse at `from` inside the element, move it to `to` and let go.
    pub async fn drag(
        &self,
        selector: &str,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Result<(), String> {
        let [a, b] = self.ends(selector, from, to).await?;
        self.press_and_slide(a, b).await?;
        self.mouse(DispatchMouseEventType::MouseReleased, b).await
    }

    /// The window places of the middle of `from` and of the place `at` of `to` (a fraction of its box), once `from` is in view.
    async fn between(
        &self,
        from: &str,
        to: &str,
        at: (f64, f64),
    ) -> Result<[(f64, f64); 2], String> {
        let [[x, y, w, h], [tx, ty, tw, th]] = self.measure_pair(from, to).await?;
        Ok([(x + w / 2.0, y + h / 2.0), (tx + at.0 * tw, ty + at.1 * th)])
    }

    /// Press the mouse in the middle of `from`, move it to the place `at` of `to`, and keep it down; where it is (for `mouse_up`).
    pub async fn drag_begin(
        &self,
        from: &str,
        to: &str,
        at: (f64, f64),
    ) -> Result<(f64, f64), String> {
        let [a, b] = self.between(from, to, at).await?;
        self.press_and_slide(a, b).await?;
        Ok(b)
    }

    /// Let the mouse go at `at`.
    pub async fn mouse_up(&self, at: (f64, f64)) -> Result<(), String> {
        self.mouse(DispatchMouseEventType::MouseReleased, at).await
    }

    /// Drag the middle of `from` to the place `at` of `to` and let go.
    pub async fn drag_onto(&self, from: &str, to: &str, at: (f64, f64)) -> Result<(), String> {
        let end = self.drag_begin(from, to, at).await?;
        self.mouse_up(end).await
    }

    /// A finger rests on `from` for `rest_ms`, slides to the place `at` of `to` and lifts (the page is a touch screen for the while).
    pub async fn touch_hold_onto(
        &self,
        from: &str,
        to: &str,
        at: (f64, f64),
        rest_ms: u64,
    ) -> Result<(), String> {
        self.touch_screen(true).await?;
        let done = async {
            let [a, b] = self.between(from, to, at).await?;
            self.finger_slide(a, b, rest_ms).await
        }
        .await;
        self.touch_screen(false).await?;
        done
    }

    /// Move the mouse to `a`, press it, and slide it along the stroke to `b` (the button stays down).
    async fn press_and_slide(&self, a: (f64, f64), b: (f64, f64)) -> Result<(), String> {
        self.mouse(DispatchMouseEventType::MouseMoved, a).await?;
        self.mouse(DispatchMouseEventType::MousePressed, a).await?;
        for p in Self::stroke(a, b).into_iter().skip(1) {
            self.mouse(DispatchMouseEventType::MouseMoved, p).await?;
        }
        Ok(())
    }

    /// Put a finger down at `a`, keep it still for `rest_ms`, slide it along the stroke to `b` and lift it.
    async fn finger_slide(&self, a: (f64, f64), b: (f64, f64), rest_ms: u64) -> Result<(), String> {
        self.touch("touchStart", Some(a)).await?;
        tokio::time::sleep(std::time::Duration::from_millis(rest_ms)).await;
        for p in Self::stroke(a, b).into_iter().skip(1) {
            self.touch("touchMove", Some(p)).await?;
        }
        self.touch("touchEnd", None).await
    }

    async fn touch(&self, kind: &'static str, at: Option<(f64, f64)>) -> Result<(), String> {
        let points = at.map(|(x, y)| TouchPoint::new(x, y)).into_iter().collect();
        self.page
            .execute(Touch { kind, points })
            .await
            .map(|_| ())
            .map_err(|e| format!("the finger did not move: {e}"))
    }

    /// Put a finger down at `from` inside the element, slide it to `to` and lift it (the page is a touch screen
    /// for the while).
    pub async fn touch_drag(
        &self,
        selector: &str,
        from: (f64, f64),
        to: (f64, f64),
    ) -> Result<(), String> {
        self.touch_screen(true).await?;
        let done = async {
            let [a, b] = self.ends(selector, from, to).await?;
            self.finger_slide(a, b, 0).await
        }
        .await;
        self.touch_screen(false).await?;
        done
    }

    async fn touch_screen(&self, on: bool) -> Result<(), String> {
        let params = SetTouchEmulationEnabledParams::builder()
            .enabled(on)
            .max_touch_points(1)
            .build()
            .map_err(|e| e.to_string())?;
        self.page
            .execute(params)
            .await
            .map(|_| ())
            .map_err(|e| format!("could not make the page a touch screen: {e}"))
    }
}
