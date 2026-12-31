//! Waiting for the page itself (issue #107): until it has drawn some frames, and until it is
//! still. These replace every "sleep a bit so the page can settle" with a condition the browser
//! can answer, so a step goes on the moment the page is ready and never earlier.

use super::Admin;

/// Count the frames the page draws, from the first call on (the counter keeps running).
const FRAMES: &str = "(() => { const w = window; if (!w.__frames) { w.__frames = {n: 0}; w.__muts = []; \
    new MutationObserver((l) => { for (const m of l) { for (const n of [...m.addedNodes, ...m.removedNodes]) { if (n.nodeType === 1) { w.__muts.push((m.addedNodes.length ? '+' : '-') + n.tagName.toLowerCase() + '.' + String(n.className).slice(0, 30)); } } } w.__muts = w.__muts.slice(-12); }).observe(document, {childList: true, subtree: true}); \
    const tick = () => { w.__frames.n++; requestAnimationFrame(tick); }; requestAnimationFrame(tick); } \
    return w.__frames.n; })()";

/// True when the page has been still for five looks in a row: fonts loaded, no animation or
/// transition running (one driven by a scroll position runs for as long as the page is open, so it is not counted) (the ambient ones that never end by design, marked `data-ambient`, are not counted), the
/// document the same size with the same number of elements, a frame drawn between the looks.
const STILL: &str = "(() => { const w = window; const f = (w.__frames && w.__frames.n) || 0; \
    const s = w.__still || (w.__still = { sig: '', same: 0, frame: -1 }); \
    const sig = [document.documentElement.scrollWidth, document.documentElement.scrollHeight, document.querySelectorAll('*').length].join(':'); \
    const calm = document.readyState === 'complete' && document.fonts.status === 'loaded' && document.getAnimations().filter(a => a.timeline === document.timeline).filter(a => !(a.effect && a.effect.target && a.effect.target.closest && a.effect.target.closest('[data-ambient=true]'))).length === 0; \
    if (f === s.frame) return false; \
    s.same = calm && sig === s.sig ? s.same + 1 : 0; s.sig = sig; s.frame = f; \
    return s.same >= 5; })()";

/// Why the page is not still: the targets of the running animations and the last elements added or removed.
const WHY: &str = "'animations: ' + document.getAnimations().slice(0, 5).map(a => (a.effect && a.effect.target ? a.effect.target.tagName.toLowerCase() + '.' + String(a.effect.target.className).slice(0, 30) : '?') + ':' + (a.animationName || a.transitionProperty || '')).join(', ') + '; last changes: ' + ((window.__muts || []).join(' ') || 'none')";

impl Admin {
    /// What the page is like when a wait ran out, for the one who reads the report: what it last answered (an error says the page is gone or
    /// stuck), its address and the start of its text (a page that shows the sign-in form says the browser is signed out).
    pub(super) async fn state_of(&self, answered: String) -> String {
        let seen: String = self
            .eval("location.pathname + ' | ' + (document.body?.innerText || '').replace(/\\s+/g, ' ').slice(0, 140)")
            .await
            .unwrap_or_default();
        let answered = answered.chars().take(160).collect::<String>();
        // What keeps a page from being still: the animations that run and the last elements added or removed.
        let why: String = self.eval(WHY).await.unwrap_or_default();
        format!(" (the page is at {seen:?}; it last answered {answered:?}; {why})")
    }

    /// Wait until the browser has drawn `n` more frames: what the page had queued to do within a
    /// moment (a timer, a hide delay, a transition) has had its turn. For checks that something
    /// did *not* happen, where there is no event to wait for.
    pub async fn frames(&self, n: u64) -> Result<(), String> {
        let from: u64 = self.eval(FRAMES).await?;
        self.wait_until(
            "the page to draw frames",
            &format!("window.__frames.n >= {}", from + n),
        )
        .await
    }

    /// Wait until the font the page is written in is loaded and the page is still: a picture is taken with that font, not with the one drawn while
    /// it loads (a swap moves every word). It never fails: a page without the font is photographed as it is.
    pub async fn fonts_ready(&self) {
        let _ = self
            .eval::<bool>(
                "(document.fonts.load('14px Inter'), document.fonts.load('600 14px Inter'), true)",
            )
            .await;
        let loaded = "document.fonts.check('14px Inter') && document.fonts.check('600 14px Inter')";
        let _ = self.wait_until("the fonts to load", loaded).await;
        let _ = self.settled().await;
    }

    /// Wait for a page that loads its data before it draws, such as the admin shell after a sign-in: until `selector` is there
    /// and the page is still (see `STILL`), within `wait::PAGE_LOAD` (issue #375). When that runs out the error says what the
    /// page shows, so the report names a sign-in form or a stuck page.
    pub async fn wait_loaded(&self, selector: &str) -> Result<(), String> {
        crate::wait::loaded(
            &format!("\"{selector}\""),
            crate::wait::PAGE_LOAD,
            || async { self.count(selector).await > 0 },
            || async {
                // The frame counter starts again on every page the browser loads.
                let _ = self.eval::<u64>(FRAMES).await;
                self.eval::<bool>(STILL).await.unwrap_or(false)
            },
            || self.state_of(String::new()),
        )
        .await
    }

    /// Wait until the page is still (see `STILL`): the right moment to run axe, to measure layout
    /// shift or to click something that animates in.
    pub async fn settled(&self) -> Result<(), String> {
        self.eval::<u64>(FRAMES).await?;
        self.wait_until("the page to be still", STILL).await
    }
}
