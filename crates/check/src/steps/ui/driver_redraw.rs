//! Issue #1673: the driver's helpers when the page draws an element anew under them. A test button and a test box are put on the
//! admin's page, and the first look-up of each helper finds nothing: the element is taken away and drawn again 100 ms later, as a
//! page does when it redraws that part. The helper has to ask again and then do its work: a click, a tap, a drag, a select-all and a
//! read of an attribute. The closest step is `menu-reopen` (`menu_reopen.rs`), which makes the same kind of fault for a menu; it
//! goes through `pick_from_menu`, which already repeats its presses, so it cannot show the helpers that read an element once: this
//! step makes the fault on purpose, in a file of its own. A selector that never comes is covered by the unit tests of `measure.rs`
//! (the step would wait for the whole limit).

use crate::driver::Admin;

crate::steps::auto_step!("driver-redraw", 404, |c, r| {
    let Some(a) = c.admin else {
        return r.record("driver-redraw", false, "needs the browser");
    };
    let done = run(a).await;
    // The test elements and the changed look-up go on every path.
    let _ = a.eval::<bool>(REMOVE).await;
    match done {
        Ok(d) => r.record("driver-redraw", true, d),
        Err(e) => r.record("driver-redraw", false, format!("{e} (at {})", a.path().await)),
    }
});

/// Take the test elements off the page and give the page its own look-up back.
const REMOVE: &str = "(delete document.querySelector, delete document.elementFromPoint, document.querySelectorAll('[data-t1673]').forEach((e) => e.remove()), true)";

/// Put the test elements on the page. `window.__t1673.gap()` arms the fault: the next look-up of a test element finds nothing, the
/// element is taken away, and it is drawn again 100 ms later. `pointer` and `touch` count what the button was pressed with.
const FIXTURE: &str = "(() => { document.querySelectorAll('[data-t1673]').forEach((e) => e.remove()); \
    const s = window.__t1673 = { pointer: 0, touch: 0, armed: false, only: 't1673', move: false, gaps: 0, after: false, gap() { s.armed = true; s.only = 't1673'; s.move = false; }, gap_on(only, move) { s.armed = true; s.only = only; s.move = move; }, gap_after_check() { s.after = true; } }; \
    const point = Document.prototype.elementFromPoint; \
    document.elementFromPoint = function (x, y) { const hit = point.call(document, x, y); if (s.after) { s.after = false; s.armed = true; } return hit; }; \
    const real = Document.prototype.querySelector; \
    document.querySelector = function (sel) { \
      const el = real.call(document, sel); \
      if (!s.armed || !String(sel).includes(s.only) || !el) return el; \
      s.armed = false; s.gaps++; const p = el.parentNode, next = el.nextSibling; el.remove(); \
      if (s.move) { s.move = false; real.call(document, '[data-testid=t1673-button]').style.left = '400px'; } \
      setTimeout(() => p.insertBefore(el, next), 100); return null; }; \
    const b = document.createElement('button'); b.dataset.t1673 = ''; b.dataset.testid = 't1673-button'; b.textContent = 'Test'; \
    b.dataset.x = 'kept'; b.style.cssText = 'position:fixed;left:200px;top:200px;width:88px;height:44px;z-index:10000'; \
    b.addEventListener('pointerdown', () => s.pointer++); b.addEventListener('touchstart', () => s.touch++); \
    const i = document.createElement('input'); i.dataset.t1673 = ''; i.dataset.testid = 't1673-input'; i.value = 'abc'; \
    i.style.cssText = 'position:fixed;left:200px;top:300px;width:200px;height:44px;z-index:10000'; \
    document.body.append(b, i); return true; })()";

const BUTTON: &str = "[data-testid=t1673-button]";
const INPUT: &str = "[data-testid=t1673-input]";

/// Arm the fault for the look-up of a test element that comes right after the next check of what covers a point: in a click that
/// is the measuring look-up of `point_of`, after `wait_still` and the toast check have looked their fill.
async fn gap_after_check(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(window.__t1673.gap_after_check(), true)").await.map(|_| ())
}

/// Arm the fault for the next look-up of the element `only` names, and move the button while that element is away: a drag
/// that measured the button first would press where the button was.
async fn gap_while_button_moves(a: &Admin, only: &str) -> Result<(), String> {
    a.eval::<bool>(&format!("(window.__t1673.gap_on({only:?}, true), true)")).await.map(|_| ())
}

/// Arm the fault for the next look-up of a test element.
async fn gap(a: &Admin) -> Result<(), String> {
    a.eval::<bool>("(window.__t1673.gap(), true)").await.map(|_| ())
}

async fn count(a: &Admin, what: &str) -> Result<u32, String> {
    a.eval(&format!("window.__t1673.{what}")).await
}

async fn run(a: &Admin) -> Result<String, String> {
    a.goto("/admin/users").await?;
    a.wait("[data-testid=app-shell]").await?;
    a.eval::<bool>(FIXTURE).await?;
    gap_after_check(a).await?;
    a.click(BUTTON).await?;
    gap(a).await?;
    a.tap(BUTTON).await?;
    gap(a).await?;
    a.drag(BUTTON, (0.5, 0.5), (0.5, 0.9)).await?;
    let (pointer, touch) = (count(a, "pointer").await?, count(a, "touch").await?);
    if (pointer, touch) != (3, 1) {
        return Err(format!("a click, a tap and a drag after a redraw gave {pointer} presses and {touch} touches, not 3 and 1"));
    }
    gap(a).await?;
    a.select_all(INPUT).await?;
    let selected: i32 = a
        .eval("(() => { const i = document.activeElement; return i && i.dataset.testid === 't1673-input' ? i.selectionEnd - i.selectionStart : -1; })()")
        .await?;
    if selected != 3 {
        return Err(format!("select-all after a redraw selected {selected} characters, not 3"));
    }
    gap(a).await?;
    let kept = a.text_attr(BUTTON, "data-x").await?;
    gap(a).await?;
    a.set_value(INPUT, "xyz").await?;
    let typed: String = a.eval("document.querySelector('[data-testid=t1673-input]').value").await?;
    // The input is away at the second look-up of the pair and the button is in another place when it comes back: the press has to
    // land on the button where it is now.
    gap_while_button_moves(a, "t1673-input").await?;
    a.drag_onto(BUTTON, INPUT, (0.5, 0.5)).await?;
    let (pointer, gaps) = (count(a, "pointer").await?, count(a, "gaps").await?);
    if kept != "kept" || typed != "xyz" || pointer != 4 || gaps != 7 {
        return Err(format!("after a redraw the attribute was {kept:?}, the value {typed:?}, {pointer} of 4 presses and {gaps} of 7 look-ups were lost"));
    }
    Ok("a click, a tap, a drag, a select-all, a read of an attribute, a typed value and a drag onto another element each found their element again after the page took it away \
        and drew it 100 ms later (7 look-ups lost, 4 presses, 1 touch, 3 characters selected)"
        .to_string())
}
