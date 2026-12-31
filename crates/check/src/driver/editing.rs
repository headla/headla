//! Editing moves a person makes in a box (issue #270): select all of it, type into it key by key, paste text into it, and tap an element with a finger.
//!
//! A file of its own: the closest, `input.rs` (typing and key presses), is at 266 lines and these moves would take it over 300.

use super::measure::Scroll;
use super::pointer::{Phase, Pointer};
use super::Admin;

impl Admin {
    /// Select everything in the element (what Ctrl+A or Cmd+A does in it): the text of a box, the content of an editable area. It
    /// takes the focus first.
    pub async fn select_all(&self, selector: &str) -> Result<(), String> {
        self.with_element::<bool>(
            selector,
            "el.focus(); \
             if ('select' in el && typeof el.select === 'function') { el.select(); } \
             else { const s = getSelection(); s.removeAllRanges(); const r = document.createRange(); r.selectNodeContents(el); s.addRange(r); } \
             return true;",
        )
        .await
        .map(|_| ())
    }

    /// Type text where the keyboard is, one character after another, as a person does: the page hears every half-typed text.
    pub async fn type_keys(&self, text: &str) -> Result<(), String> {
        for ch in text.chars() {
            self.insert_text(ch.encode_utf8(&mut [0; 4])).await?;
        }
        Ok(())
    }

    /// Paste text where the keyboard is, the way the browser does: a `paste` event that carries the text, and, when the page does not
    /// take it over, the text put in as typed text.
    pub async fn paste(&self, text: &str) -> Result<(), String> {
        let js = format!(
            "(() => {{ const el = document.activeElement || document.body; const data = new DataTransfer(); data.setData('text/plain', {text:?}); \
             const ev = new ClipboardEvent('paste', {{ clipboardData: data, bubbles: true, cancelable: true }}); \
             if (el.dispatchEvent(ev)) document.execCommand('insertText', false, {text:?}); return true; }})()"
        );
        self.eval::<bool>(&js).await.map(|_| ())
    }

    /// Delete what is selected where the keyboard is, the way Backspace does in the browser (with the `beforeinput` and `input` events).
    pub async fn erase(&self) -> Result<(), String> {
        self.eval::<bool>("document.execCommand('delete', false)")
            .await
            .map(|_| ())
    }

    /// Put a finger down on the middle of the element and lift it.
    pub async fn tap(&self, selector: &str) -> Result<(), String> {
        let [x, y, w, h] = self.measure(selector, Scroll::Center).await?;
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        self.pointer(Pointer::Touch, Phase::Down, (x, y)).await?;
        self.pointer(Pointer::Touch, Phase::Up, (x, y)).await
    }
}
