//! The order of the changes of one cell. The closest test is `a_removal_asked_for_during_a_save_has_the_last_word` (save_tests.rs); it
//! cannot be extended, because it sends the requests of two changes, and this is about three of them and about another cell.

use super::*;
use futures_util::FutureExt;

fn cell(privilege: &str) -> CellKey {
    CellKey {
        role: "r-1".into(),
        collection: "articles".into(),
        privilege: privilege.into(),
    }
}

#[test]
fn the_changes_of_a_cell_run_in_the_order_they_were_asked_for_and_other_cells_do_not_wait() {
    let ran = RefCell::new(vec![]);
    let (see, edit) = (cell("select"), cell("update"));
    let (answered, answer) = oneshot::<()>();
    let mut first = Box::pin(in_turn(&see, async {
        answer.await;
        ran.borrow_mut().push("first");
    }));
    assert!(
        (&mut first).now_or_never().is_none(),
        "it waits for its answer"
    );
    let mut second = Box::pin(in_turn(&see, async { ran.borrow_mut().push("second") }));
    assert!(
        (&mut second).now_or_never().is_none(),
        "it waits for the first"
    );
    let mut third = Box::pin(in_turn(&see, async { ran.borrow_mut().push("third") }));
    assert!(
        (&mut third).now_or_never().is_none(),
        "it waits for the second"
    );
    let other = in_turn(&edit, async { ran.borrow_mut().push("other") });
    assert!(other.now_or_never().is_some(), "another cell does not wait");
    drop(answered);
    assert!((&mut first).now_or_never().is_some());
    drop(first);
    assert!(
        (&mut third).now_or_never().is_none(),
        "the second is still to come"
    );
    assert!((&mut second).now_or_never().is_some());
    drop(second);
    assert!((&mut third).now_or_never().is_some());
    assert_eq!(*ran.borrow(), ["other", "first", "second", "third"]);
}

#[test]
fn a_change_that_is_dropped_lets_the_next_one_run() {
    let see = cell("delete");
    let (_never, answer) = oneshot::<()>();
    let mut first = Box::pin(in_turn(&see, answer));
    assert!((&mut first).now_or_never().is_none());
    drop(first);
    assert!(in_turn(&see, async {}).now_or_never().is_some());
}
