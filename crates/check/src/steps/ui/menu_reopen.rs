//! Issue #556: the presses of `Admin::pick_from_menu` and `Admin::open_menu` in the real browser. A test menu is put on the admin's
//! page: its list is taken away by a "redraw" 300 ms after the first press, so the entry can only be picked after a second press; a
//! second test menu never opens, so the presses end with an error, and the watch they put on the page must be gone after it; a third
//! has a disabled button, which every press must name; a fourth is the first one with its button below the fold, where the report
//! must not blame a layer over the button for a press that reached it. The closest step is `user` (`users/userpage.rs`), which picks from a real menu; that menu opens on the first press in almost every run,
//! so it cannot show that a second press happens: this step makes the fault on purpose, in a file of its own.

use crate::driver::Admin;

crate::steps::auto_step!("menu-reopen", 403, |c, r| {
    let Some(a) = c.admin else {
        return r.record("menu-reopen", false, "needs the browser");
    };
    let done = run(a).await;
    // The test menus go on every path.
    let _ = a.eval::<bool>(REMOVE).await;
    match done {
        Ok(d) => r.record("menu-reopen", true, d),
        Err(e) => r.record("menu-reopen", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Take the test menus off the page.
const REMOVE: &str = "(document.querySelectorAll('[data-t556]').forEach((e) => e.remove()), true)";

/// Put a test menu on the page. `goes`: the first opening is taken away 300 ms later; `goes-below`: the same, with the button below
/// the fold; `never`: the button does nothing; `off`: the button is disabled; `aria`: no list is drawn, the button's `aria-expanded` is the open state and the first opening is
/// undone 300 ms later (with a marker element drawn and removed, so the page is not still before, as with a real redraw). A press while
/// the list is shown shuts it, as the admin's menu buttons do. `window.__t556` counts the presses and the picks.
fn fixture(mode: &str) -> String {
    format!(
        "(() => {{ {REMOVE}; const mode = {mode:?}; const s = window.__t556 = {{ presses: 0, picked: 0 }}; \
         const list = () => document.querySelector('[data-testid=t556-list]'); \
         const show = () => {{ const l = document.createElement('div'); l.dataset.t556 = ''; l.dataset.testid = 't556-list'; \
           l.style.cssText = 'position:fixed;left:200px;top:260px;z-index:10000;background:#fff'; \
           const e = document.createElement('button'); e.dataset.testid = 't556-entry'; e.textContent = 'Entry'; \
           e.style.cssText = 'width:88px;height:44px'; e.onclick = () => {{ s.picked++; l.remove(); }}; l.append(e); document.body.append(l); return l; }}; \
         const b = document.createElement('button'); b.dataset.t556 = ''; b.dataset.testid = 't556-button'; b.textContent = 'Menu'; \
         b.style.cssText = mode === 'goes-below' ? 'position:absolute;left:200px;top:calc(100vh + 2000px);width:88px;height:44px;z-index:10000' \
           : 'position:fixed;left:200px;top:200px;width:88px;height:44px;z-index:10000'; \
         b.onclick = () => {{ s.presses++; if (mode === 'aria') {{ const on = b.getAttribute('aria-expanded') === 'true'; b.setAttribute('aria-expanded', String(!on)); \
           if (!on && s.presses === 1) {{ const m = document.body.appendChild(document.createElement('i')); m.dataset.t556 = ''; \
             setTimeout(() => {{ b.setAttribute('aria-expanded', 'false'); m.remove(); }}, 300); }} return; }} if (list()) {{ list().remove(); return; }} if (mode === 'never') return; \
           const l = show(); if (mode.startsWith('goes') && s.presses === 1) setTimeout(() => l.remove(), 300); }}; \
         b.disabled = mode === 'off'; document.body.append(b); return true; }})()"
    )
}

const BUTTON: &str = "[data-testid=t556-button]";
const ENTRY: &str = "[data-testid=t556-list] [data-testid=t556-entry]";

async fn run(a: &Admin) -> Result<String, String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=app-shell]").await?;
    a.eval::<bool>(&fixture("goes")).await?;
    let note = a.pick_from_menu(BUTTON, ENTRY).await?;
    let counts: Vec<u32> = a.eval("[window.__t556.presses, window.__t556.picked]").await?;
    let [presses, picked] = counts[..] else {
        return Err(format!("the test menu counted {counts:?}"));
    };
    if (presses, picked) != (2, 1) || !note.contains("press 2 of 3") || !note.contains("list removed") {
        return Err(format!("the menu a redraw shut: {presses} presses, {picked} picks, report {note:?}"));
    }
    // Below the fold: the press reaches the button, so the report names no layer over it.
    a.eval::<bool>(&fixture("goes-below")).await?;
    let below = a.pick_from_menu(BUTTON, ENTRY).await?;
    if !below.contains("press 2 of 3") || below.contains("lay over the button") {
        return Err(format!("the menu below the fold: report {below:?}"));
    }
    // The open state is only an attribute of the button: the watch has to name its change (review of #1587), else a menu that shut by
    // itself shows only the click in the report.
    a.eval::<bool>(&fixture("aria")).await?;
    let aria = a.open_menu(BUTTON, "[data-testid=t556-button][aria-expanded=true]").await?;
    if !aria.contains("press 2 of 3") || !aria.contains("t556-button aria-expanded=false") {
        return Err(format!("the menu whose open state is an attribute: report {aria:?}"));
    }
    a.eval::<bool>(&fixture("never")).await?;
    let never = a.open_menu(BUTTON, ENTRY).await;
    let presses: u32 = a.eval("window.__t556.presses").await?;
    let left: bool = a.eval("!!window.__menuWatch").await?;
    let never = match never {
        Err(e) if presses == 3 && !left && e.contains("did not stay open after 3 presses") => e,
        other => return Err(format!("the menu that never opens: {other:?} after {presses} presses, watch left on the page: {left}")),
    };
    // A disabled button: the report says so, not only that the page did nothing.
    a.eval::<bool>(&fixture("off")).await?;
    let off = a.open_menu(BUTTON, ENTRY).await;
    if !matches!(&off, Err(e) if e.matches("the button was disabled").count() == 3) {
        return Err(format!("the disabled menu button: {off:?}"));
    }
    Ok(format!(
        "a menu whose list a redraw took away after the first press opened on the second press and its entry was clicked once \
         ({note}); a menu that never opens failed after 3 presses ({never}) and left no watch on the page; a disabled menu button \
         was named as disabled at each press; a menu below the fold opened on the second press with no layer named over its button; a menu that is only an aria-expanded \
         opened on the second press and the report named its change ({aria})"
    ))
}
