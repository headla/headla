//! The presses a menu needs, against a made-up page (issue #556): a list a redraw takes away is opened by a second press, a list that
//! comes late is never pressed shut, a menu that never opens fails after [`PRESSES`] presses, and the entry is picked only while it is
//! on the page.

use super::press::{noted, open, pick, said, MenuPage, PRESSES};
use std::cell::{Cell, RefCell};

/// What the made-up page does after a press that finds the list closed.
#[derive(Clone, Copy)]
enum Then {
    /// The list comes and stays.
    Stays,
    /// The list comes, then a redraw takes it away before the page is still.
    Goes,
    /// The list comes only after the time one press has.
    Late,
    /// Nothing happens.
    Nothing,
}

/// A page with one menu. A press while the list is shown shuts it, as the admin's menu button does.
#[derive(Default)]
struct Page {
    script: Vec<Then>,
    presses: Cell<usize>,
    shown: Cell<bool>,
    late: Cell<bool>,
    goes: Cell<bool>,
    /// The press (counted from 1) that fails.
    failing: Option<usize>,
    /// Why a press does not reach the button ('' when it does): the page says so for every press.
    why: &'static str,
    /// The list goes in the moment before the entry is clicked, once.
    vanish_before_pick: Cell<bool>,
    picked: Cell<usize>,
    log: RefCell<Vec<String>>,
}

impl Page {
    fn with(script: &[Then]) -> Page {
        Page {
            script: script.to_vec(),
            ..Page::default()
        }
    }
}

impl MenuPage for Page {
    async fn shown(&self) -> bool {
        self.shown.get()
    }

    async fn press(&self) -> Result<String, String> {
        let n = self.presses.get() + 1;
        self.presses.set(n);
        if self.failing == Some(n) {
            return Err("the browser went away".into());
        }
        if !self.why.is_empty() {
            return Ok(self.why.into());
        }
        if self.shown.replace(false) {
            self.log.borrow_mut().push("list shut by a press".into());
            return Ok(String::new());
        }
        match self.script.get(n - 1).copied().unwrap_or(Then::Nothing) {
            Then::Stays => self.shown.set(true),
            Then::Goes => {
                self.shown.set(true);
                self.goes.set(true);
            }
            Then::Late => self.late.set(true),
            Then::Nothing => {}
        }
        self.log.borrow_mut().push(format!("press {n}"));
        Ok(String::new())
    }

    async fn came(&self) -> bool {
        if self.shown.get() {
            return true;
        }
        // A late list arrives just after the time of the press ran out.
        if self.late.replace(false) {
            self.shown.set(true);
        }
        false
    }

    async fn stays(&self) -> bool {
        if self.goes.replace(false) {
            self.shown.set(false);
            self.log.borrow_mut().push("list removed".into());
        }
        self.shown.get()
    }

    async fn happened(&self) -> String {
        self.log
            .borrow_mut()
            .drain(..)
            .collect::<Vec<_>>()
            .join(", ")
    }

    async fn choose(&self) -> Result<bool, String> {
        if self.vanish_before_pick.replace(false) {
            self.shown.set(false);
        }
        if !self.shown.replace(false) {
            return Ok(false);
        }
        self.picked.set(self.picked.get() + 1);
        Ok(true)
    }
}

// The closest test was the one of `said` alone (now the last test here); it only formatted the report line, so it could not show that a
// second press happens or that a shown list is never pressed shut: these tests drive the loop itself.
#[tokio::test]
async fn a_list_a_redraw_takes_away_is_opened_by_a_second_press_and_the_report_says_so() {
    let page = Page::with(&[Then::Goes, Then::Stays]);
    let note = open(&page).await.expect("the second press opens it");
    assert_eq!(page.presses.get(), 2);
    assert!(page.shown.get());
    assert_eq!(
        note,
        "the menu opened on press 2 of 3 (press 1, list removed; then press 2)"
    );
}

#[tokio::test]
async fn a_list_that_comes_after_the_time_of_a_press_is_not_pressed_shut() {
    let page = Page::with(&[Then::Late]);
    open(&page).await.expect("the late list counts as open");
    assert_eq!(page.presses.get(), 1, "a second press would shut the list");
    assert!(page.shown.get());
}

#[tokio::test]
async fn a_menu_that_never_opens_fails_after_every_press_with_what_each_did() {
    let page = Page::with(&[]);
    let e = open(&page).await.expect_err("it never opens");
    assert_eq!(page.presses.get(), PRESSES);
    assert_eq!(
        e,
        "did not stay open after 3 presses: press 1; press 2; press 3"
    );
    // A disabled button takes no press: every press says so, and nothing else happens (issue #556, the save menu of article-form).
    let off = Page {
        why: "the button was disabled",
        ..Page::with(&[Then::Stays])
    };
    let e = open(&off).await.expect_err("a disabled button never opens");
    assert_eq!(
        e,
        "did not stay open after 3 presses: the button was disabled; the page did nothing; \
         the button was disabled; the page did nothing; the button was disabled; the page did nothing"
    );
}

#[tokio::test]
async fn a_press_that_fails_ends_the_presses_with_its_error() {
    let page = Page {
        failing: Some(2),
        ..Page::with(&[Then::Goes])
    };
    let e = open(&page).await.expect_err("the press failed");
    assert_eq!(page.presses.get(), 2);
    assert_eq!(
        e,
        "press 2 failed: the browser went away (before: press 1, list removed)"
    );
}

#[tokio::test]
async fn an_entry_is_picked_only_from_a_list_that_is_shown_and_a_list_gone_before_the_click_is_opened_again(
) {
    let page = Page {
        vanish_before_pick: Cell::new(true),
        ..Page::with(&[Then::Stays, Then::Stays])
    };
    let note = pick(&page).await.expect("picked after a second opening");
    assert_eq!((page.presses.get(), page.picked.get()), (2, 1));
    assert_eq!(
        note,
        "the menu opened on press 2 of 3 (press 1, then the list went before its entry was clicked; then press 2)"
    );
    let steady = Page::with(&[Then::Goes, Then::Stays]);
    pick(&steady).await.expect("picked");
    assert_eq!((steady.presses.get(), steady.picked.get()), (2, 1));
    // The presses of every opening in one pick count together: the button is pressed at most PRESSES times in all.
    let worn = Page {
        vanish_before_pick: Cell::new(true),
        ..Page::with(&[Then::Goes, Then::Goes, Then::Stays, Then::Stays])
    };
    let e = pick(&worn)
        .await
        .expect_err("no press is left for a second opening");
    assert_eq!((worn.presses.get(), worn.picked.get()), (PRESSES, 0));
    assert_eq!(
        e,
        "the entry was gone at every click: press 1, list removed; press 2, list removed; \
         press 3, then the list went before its entry was clicked"
    );
}

#[test]
fn a_menu_that_opened_on_the_first_press_says_nothing_and_a_second_press_names_what_happened() {
    assert_eq!(said(&[]), "");
    assert_eq!(
        said(&["click on page-menu at 3 ms, list drawn at 9 ms".into()]),
        ""
    );
    assert_eq!(
        said(&[
            "click on page-menu at 3 ms, list drawn at 9 ms, list removed at 40 ms".into(),
            "click on page-menu at 900 ms, list drawn at 905 ms".into()
        ]),
        "the menu opened on press 2 of 3 (click on page-menu at 3 ms, list drawn at 9 ms, list removed at 40 ms; \
         then click on page-menu at 900 ms, list drawn at 905 ms)"
    );
    // A step's report line carries every answer that is not empty, in brackets after its sentence; none adds nothing.
    assert_eq!(noted(&[String::new(), String::new()]), "");
    assert_eq!(noted(&["a".into(), String::new(), "b".into()]), " (a; b)");
}
