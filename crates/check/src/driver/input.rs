//! Input on the page, the way a person does it: clicks that wait for the page to
//! settle, choosing in a select, waiting for a message.

use super::measure::Scroll;
use super::Admin;
use chromiumoxide::layout::Point;
use std::time::Duration;

impl Admin {
    /// Wait until the element has stopped moving (the page animates when a
    /// panel opens or closes), so the click lands where the person would see it.
    async fn wait_still(&self, selector: &str) {
        let mut last = String::new();
        let mut same = 0;
        for _ in 0..40 {
            let now: String = self
                .eval(&format!(
                    "(() => {{ const el = document.querySelector({selector:?}); if (!el) return ''; const r = el.getBoundingClientRect(); \
                     return [r.x, r.y, r.width, r.height].map(Math.round).join(','); }})()"
                ))
                .await
                .unwrap_or_default();
            same = super::measure::still_count(&last, &now, same);
            if same >= 2 {
                return;
            }
            last = now;
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
    }

    /// Wait until no notification covers the middle of the element: a toast
    /// in the corner would take the click meant for a button under it.
    async fn wait_clear_of_toasts(&self, selector: &str) {
        let js = format!(
            "(() => {{ const el = document.querySelector({selector:?}); if (!el) return true; \
             el.scrollIntoView({{ block: 'nearest' }}); const r = el.getBoundingClientRect(); \
             const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); \
             return !(top && top.closest('[data-testid^=toast]')); }})()"
        );
        let _ = self.wait_until("the notification to go", &js).await;
    }

    /// The middle of the element, in the window, once it has been scrolled into view. The script
    /// scrolls, not the browser's own command: after a key press (an arrow key scrolls the page)
    /// that command waits for ever in headless Chromium.
    pub(super) async fn point_of(&self, selector: &str) -> Result<Point, String> {
        let [x, y, w, h] = self.measure(selector, Scroll::Nearest).await?;
        Ok(Point::new(x + w / 2.0, y + h / 2.0))
    }

    pub async fn click(&self, selector: &str) -> Result<(), String> {
        self.wait(selector).await?;
        self.wait_still(selector).await;
        self.wait_clear_of_toasts(selector).await;
        let point = self.point_of(selector).await?;
        self.click_at(point, selector).await
    }

    /// One click of the mouse at `point`, where `selector` is (named in the error).
    pub(super) async fn click_at(&self, point: Point, selector: &str) -> Result<(), String> {
        tokio::time::timeout(Duration::from_secs(15), self.page.click(point))
            .await
            .map_err(|_| format!("clicking {selector} took more than 15 s"))?
            .map(|_| ())
            .map_err(|e| format!("could not click {selector}: {e}"))
    }

    /// Press a key on whatever has the keyboard focus. `Tab`, `Enter` and `Space` are real key
    /// events from the browser (a button's `Enter` and `Space` and the focus move of `Tab` only
    /// happen for those). `Escape` and the arrow keys are sent to the focused element by script:
    /// as real events they make headless Chromium wait for the page to scroll, and every click
    /// after them takes seconds.
    pub async fn press(&self, key: &str) -> Result<(), String> {
        use chromiumoxide::cdp::browser_protocol::input::{
            DispatchKeyEventParams, DispatchKeyEventType,
        };
        let (name, code, vk, text): (&str, &str, i64, Option<&str>) = match key {
            "Enter" => ("Enter", "Enter", 13, Some("\r")),
            "Space" => (" ", "Space", 32, Some(" ")),
            "Tab" => ("Tab", "Tab", 9, None),
            "Escape" | "ArrowDown" | "ArrowUp" | "Home" | "End" | "PageDown" | "PageUp"
            | "ArrowLeft" | "ArrowRight" | "Backspace" => {
                return self
                    .eval::<bool>(&format!(
                        "(() => {{ const el = document.activeElement || document.body; \
                         for (const type of ['keydown', 'keyup']) el.dispatchEvent(new KeyboardEvent(type, {{ key: {key:?}, code: {key:?}, bubbles: true, cancelable: true }})); \
                         return true; }})()"
                    ))
                    .await
                    .map(|_| ());
            }
            // A printable character (type-ahead): a key event on the focused element.
            other if other.chars().count() == 1 => {
                return self
                    .eval::<bool>(&format!(
                        "(() => {{ const el = document.activeElement || document.body; \
                         for (const type of ['keydown', 'keyup']) el.dispatchEvent(new KeyboardEvent(type, {{ key: {other:?}, bubbles: true, cancelable: true }})); \
                         return true; }})()"
                    ))
                    .await
                    .map(|_| ());
            }
            other => return Err(format!("the self-test cannot press {other}")),
        };
        for kind in [DispatchKeyEventType::KeyDown, DispatchKeyEventType::KeyUp] {
            let mut event = DispatchKeyEventParams::builder()
                .r#type(kind.clone())
                .key(name)
                .code(code)
                .windows_virtual_key_code(vk)
                .native_virtual_key_code(vk);
            if let (Some(t), DispatchKeyEventType::KeyDown) = (text, &kind) {
                event = event.text(t);
            }
            let event = event.build().map_err(|e| e.to_string())?;
            self.page
                .execute(event)
                .await
                .map_err(|e| format!("could not press {key}: {e}"))?;
        }
        Ok(())
    }

    /// Type text into the focused field the way a keyboard does (no mouse involved).
    pub async fn insert_text(&self, text: &str) -> Result<(), String> {
        use chromiumoxide::cdp::browser_protocol::input::InsertTextParams;
        self.page
            .execute(InsertTextParams::new(text))
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Put the mouse over the middle of an element, without clicking.
    pub async fn hover(&self, selector: &str) -> Result<(), String> {
        self.wait(selector).await?;
        self.wait_still(selector).await;
        let point = self.point_of(selector).await?;
        tokio::time::timeout(Duration::from_secs(15), self.page.move_mouse(point))
            .await
            .map_err(|_| format!("moving the mouse onto {selector} took more than 15 s"))?
            .map(|_| ())
            .map_err(|e| format!("could not hover {selector}: {e}"))
    }

    /// Move the mouse to the bottom right corner of the window, off every control, so a picture shows no hover state left by a click.
    pub async fn mouse_away(&self) -> Result<(), String> {
        let corner: Vec<f64> = self
            .eval("[window.innerWidth - 1, window.innerHeight - 1]")
            .await?;
        let [x, y] = corner[..] else {
            return Err("the window has no size".into());
        };
        tokio::time::timeout(
            Duration::from_secs(15),
            self.page.move_mouse(Point::new(x, y)),
        )
        .await
        .map_err(|_| "moving the mouse away took more than 15 s".to_string())?
        .map(|_| ())
        .map_err(|e| format!("could not move the mouse away: {e}"))
    }

    /// Resize the window the way a person drags it (the page sees a real resize).
    pub async fn resize(&self, width: u32, height: u32) -> Result<(), String> {
        use chromiumoxide::cdp::browser_protocol::emulation::SetDeviceMetricsOverrideParams;
        let params =
            SetDeviceMetricsOverrideParams::new(i64::from(width), i64::from(height), 2.0, false);
        self.page
            .execute(params)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Take the size set by `resize` away: the window is as the browser opened it again (scale 1), so a step after this one sees no change.
    pub async fn clear_size(&self) -> Result<(), String> {
        use chromiumoxide::cdp::browser_protocol::emulation::ClearDeviceMetricsOverrideParams;
        self.page
            .execute(ClearDeviceMetricsOverrideParams::default())
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Set the colour scheme and the motion preference the way the browser's settings do (the two go together:
    /// the browser takes the whole list of emulated features at once).
    pub async fn set_media(&self, dark: bool, reduce_motion: bool) -> Result<(), String> {
        use chromiumoxide::cdp::browser_protocol::emulation::MediaFeature;
        let feature = |name: &str, value: &str| MediaFeature {
            name: name.into(),
            value: value.into(),
        };
        self.page
            .emulate_media_features(vec![
                feature("prefers-color-scheme", if dark { "dark" } else { "light" }),
                feature(
                    "prefers-reduced-motion",
                    if reduce_motion {
                        "reduce"
                    } else {
                        "no-preference"
                    },
                ),
            ])
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// Choose an option of a Select the way a person does: open its list and click the option
    /// with this value (an empty value is the "any" or "none" option).
    pub async fn choose(&self, selector: &str, value: &str) -> Result<(), String> {
        // Centred first: a bar that sticks to an edge (the Save bar of Settings) must not cover the field the list opens from.
        self.with_element::<bool>(
            selector,
            "el.scrollIntoView({ block: 'center' }); return true;",
        )
        .await?;
        self.click(selector).await?;
        let option = format!(".popover [role=option][data-value={value:?}]");
        if let Err(e) = self.wait(&option).await {
            // What the list was clicked over, so a failure says whether another element took the click.
            let js = format!(
                "(() => {{ const r = document.querySelector({selector:?})?.getBoundingClientRect(); \
                 const hit = r && document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); \
                 return `input ${{r ? Math.round(r.top) + ',' + Math.round(r.left) : 'missing'}}, \
                 clicked over ${{hit ? hit.tagName + '.' + hit.className : 'nothing'}}, lists ${{document.querySelectorAll('.popover [role=listbox]').length}}`; }})()"
            );
            let what: String = self.eval(&js).await.unwrap_or_default();
            return Err(format!("{e}; {what}"));
        }
        self.click(&option).await?;
        self.wait_until(
            "the list to close",
            "!document.querySelector('.popover [role=listbox]')",
        )
        .await
    }

    /// Put a six-digit code into a PinInput by pasting it into the first box, as a person does
    /// with a code copied from an app.
    pub async fn paste_code(&self, testid: &str, code: &str) -> Result<(), String> {
        let first = format!("[data-testid={testid}-0]");
        let body = format!(
            "el.focus(); const dt = new DataTransfer(); dt.setData('text', {code:?}); \
             el.dispatchEvent(new ClipboardEvent('paste', {{ clipboardData: dt, bubbles: true, cancelable: true }})); return true;"
        );
        self.with_element::<bool>(&first, &body).await?;
        self.wait_until(
            "the code to fill the boxes",
            &format!(
                "document.querySelector('[data-testid={testid}]')?.dataset.value === {code:?}"
            ),
        )
        .await
    }

    /// Enter a two-factor code: six digits are pasted into the boxes; anything else is a
    /// recovery code, typed after switching to the recovery field.
    pub async fn enter_code(&self, testid: &str, code: &str) -> Result<(), String> {
        if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
            return self.paste_code(testid, code).await;
        }
        let field = format!("[data-testid={testid}-recovery]");
        if self.count(&field).await == 0 {
            self.click(&format!("[data-testid={testid}-switch]"))
                .await?;
        }
        self.set_value(&field, code).await
    }

    /// Wait for a notification that says `text`.
    pub async fn wait_toast(&self, text: &str) -> Result<(), String> {
        self.wait_until(
            &format!("the message \"{text}\""),
            &format!("[...document.querySelectorAll('[data-testid^=toast]')].some(t => t.innerText.replace(/[\\u2068\\u2069]/g, '').includes({text:?}))"),
        )
        .await
    }

    /// An attribute of the first element that matches.
    pub async fn text_attr(&self, selector: &str, attr: &str) -> Result<String, String> {
        self.with_element(
            selector,
            &format!("return el.getAttribute({attr:?}) || '';"),
        )
        .await
    }
}
