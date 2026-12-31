//! A picture that is the same on every run of the same build (issue #174). Two runs of `--screenshots` were compared and
//! differed where the page moves on its own: the logo of the sign-in panel glows in a slow loop that never ends (it is
//! `data-ambient`, so the page counts as still while it runs), and the text cursor of a focused field blinks. The
//! picture was taken at whatever moment of the loop the run reached. Now, for the moment of the picture, every animation
//! that loops without end is paused at its start and the focused field draws no text cursor; both come back right after.

use super::Admin;
use chromiumoxide::cdp::browser_protocol::page::CaptureScreenshotFormat;
use chromiumoxide::page::ScreenshotParams;

/// Pause every endless animation at its start (a finished one keeps its end state, so only endless ones are held), and
/// make the focused field read-only, which is the one way the test browser draws no text cursor in it (a transparent
/// `caret-color` still showed the cursor in 4 of 6 pictures, issue #174). The admin draws a read-only field grey, so the
/// field's own colours are pinned first and it looks as it did. What was changed is kept on the window for [`LET_GO`].
const HOLD: &str = "(() => { const held = document.getAnimations().filter(a => a.playState === 'running' \
    && a.effect && a.effect.getTiming().iterations === Infinity); \
    held.forEach(a => { a.pause(); a.currentTime = 0; }); window.__headlaHeld = held; \
    const f = document.activeElement; \
    if (f && ['INPUT', 'TEXTAREA'].includes(f.tagName) && !f.readOnly) { \
      const cs = getComputedStyle(f); window.__headlaField = { el: f, style: f.getAttribute('style') }; \
      ['background-color', 'border-top-color', 'border-right-color', 'border-bottom-color', 'border-left-color'] \
        .forEach(p => f.style.setProperty(p, cs.getPropertyValue(p), 'important')); \
      f.readOnly = true; } \
    return true; })()";

/// Play the held animations on and give the field back its text cursor and its own style.
const LET_GO: &str = "(() => { (window.__headlaHeld || []).forEach(a => a.play()); window.__headlaHeld = []; \
    const k = window.__headlaField; window.__headlaField = null; \
    if (k) { k.el.readOnly = false; if (k.style === null) k.el.removeAttribute('style'); else k.el.setAttribute('style', k.style); } \
    return true; })()";

impl Admin {
    /// The page as a PNG file, once the fonts are loaded and the page is still.
    pub async fn picture(&self) -> Result<Vec<u8>, String> {
        self.fonts_ready().await;
        let params = ScreenshotParams::builder()
            .format(CaptureScreenshotFormat::Png)
            .build();
        self.held_still(params).await
    }

    /// Take a picture with `params` while the page is held still; the page moves on again afterwards, also when the
    /// picture failed.
    pub(super) async fn held_still(&self, params: ScreenshotParams) -> Result<Vec<u8>, String> {
        self.eval::<bool>(HOLD).await?;
        // The held state is drawn before the picture is taken.
        let png = match self.frames(2).await {
            Ok(()) => self
                .page
                .screenshot(params)
                .await
                .map_err(|e| e.to_string()),
            Err(e) => Err(e),
        };
        let _ = self.eval::<bool>(LET_GO).await;
        png
    }
}
