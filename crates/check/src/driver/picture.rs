//! A picture of one element of the page, with a margin around it (issue #403): the controls of the gallery are compared with their
//! reference pictures one by one, so a picture of the whole page would hide the control in it.

use super::Admin;
use chromiumoxide::cdp::browser_protocol::page::{CaptureScreenshotFormat, Viewport};
use chromiumoxide::page::ScreenshotParams;
use std::path::Path;

/// The margin, in CSS pixels, around the element in its picture (the reference pictures have the same margin).
const MARGIN: f64 = 12.0;

impl Admin {
    /// Save a picture of the element that `element` (a JavaScript expression) finds, with a margin, to `path`. The element is scrolled
    /// into view first, and the picture is clipped to it in page coordinates.
    pub async fn screenshot_of(&self, element: &str, path: &Path) -> Result<(), String> {
        self.screenshot_scaled(element, path, 1.0).await
    }

    /// The same with a scale of the picture: on the test browser a picture of a page made with `resize` (device scale 2) is drawn at 1x on a canvas twice the size of the clip, so 0.5 gives a picture of the size of the clip (issue #762).
    pub async fn screenshot_scaled(
        &self,
        element: &str,
        path: &Path,
        scale: f64,
    ) -> Result<(), String> {
        self.fonts_ready().await;
        let expr = format!(
            "(() => {{ const e = {element}; if (!e) return null; e.scrollIntoView({{ block: 'center' }}); \
             const r = e.getBoundingClientRect(); return [r.left + scrollX, r.top + scrollY, r.width, r.height]; }})()"
        );
        let rect: Option<[f64; 4]> = self.eval(&expr).await?;
        let [x, y, w, h] = rect.ok_or_else(|| format!("no element for the picture: {element}"))?;
        let clip = Viewport {
            x: x - MARGIN,
            y: y - MARGIN,
            width: w + 2.0 * MARGIN,
            height: h + 2.0 * MARGIN,
            scale,
        };
        let png = self
            .held_still(
                ScreenshotParams::builder()
                    .format(CaptureScreenshotFormat::Png)
                    .clip(clip)
                    .build(),
            )
            .await?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, png).map_err(|e| e.to_string())
    }
}
