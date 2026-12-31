//! Tests of the roles page actions (issues #608, #801): each action is driven against the fake server, and every change of access
//! reloads the page once and reads the abilities again, also when a later request of the same change is refused; a refusal before
//! anything went through does neither.

use super::super::drive_tests::{asked, changed, drive, held, ok, refused, Done};
use super::*;
use crate::app::state::AppState;
use serde_json::{json, Value};

/// A change of access was refused: no reload, no read, the refusal is shown.
fn kept<T>(d: &Done<T>) {
    assert_eq!((d.reads, d.reloads), (0, 0), "no read and no reload");
    assert_eq!(d.errors, ["Your role can't do this."]);
}

/// A change of several requests was refused after one went through: access did change, so one reload, one read, and the refusal.
fn partly<T>(d: &Done<T>) {
    assert_eq!((d.reads, d.reloads), (1, 1), "one read and one reload");
    assert_eq!(d.errors, ["Your role can't do this."]);
}

// The closest test is `two_factor_and_role_delete_read_the_abilities_again` below; it cannot be extended, because it sends a PATCH and
// this sends a PUT and a DELETE to the policy's own path (issue #1369).
#[test]
fn attach_and_detach_send_one_request_and_reload() {
    let d = drive(vec![ok()], |st| {
        attach_now(st, "r-1".into(), "p-1".into(), true)
    });
    assert_eq!(d.asked, asked(&[("PUT", "/roles/r-1/access-policies/p-1")]));
    changed(&d);
    let d = drive(vec![ok()], |st| {
        attach_now(st, "r-1".into(), "p-1".into(), false)
    });
    assert_eq!(
        d.asked,
        asked(&[("DELETE", "/roles/r-1/access-policies/p-1")])
    );
    changed(&d);
    kept(&drive(vec![refused()], |st| {
        attach_now(st, "r-1".into(), "p-1".into(), true)
    }));
}

fn grant_row() -> Value {
    json!({"data": [{"id": 5, "role": "r-1", "collection": "articles", "privilege": "select", "effect": "allow", "columns": null}]})
}

// The closest test is `reload_or_say_reads_the_abilities_again_on_success` below; it cannot be extended, because it calls the
// shared ending by hand, and this drives each action through the requests it sends (issue #801).
#[test]
fn two_factor_and_role_delete_read_the_abilities_again() {
    let d = drive(vec![ok()], |st| set_two_factor_now(st, "r-1".into(), true));
    assert_eq!(d.asked, asked(&[("PATCH", "/roles/r-1")]));
    changed(&d);
    kept(&drive(vec![refused()], |st| {
        set_two_factor_now(st, "r-1".into(), false)
    }));

    let deleted = |answer| {
        drive(vec![answer], |st| {
            let confirm = Signal::new(true);
            async move {
                delete_role_now(st, "r-1".into(), confirm).await;
                (confirm(), st.route())
            }
        })
    };
    let d = deleted(ok());
    assert_eq!(d.asked, asked(&[("DELETE", "/roles/r-1")]));
    changed(&d);
    assert_eq!(d.after, (false, Route::Access(access::Route::Roles(None))));
    let d = deleted(refused());
    kept(&d);
    assert!(!d.after.0, "the question closes either way");
    assert_ne!(d.after.1, Route::Access(access::Route::Roles(None)));
}

/// The cell `articles`, `select` of `r-1`.
fn cell() -> CellKey {
    CellKey {
        role: "r-1".into(),
        collection: "articles".into(),
        privilege: "select".into(),
    }
}

/// Set the cell to no access.
fn no(answers: Vec<(u16, Value)>) -> Done<()> {
    drive(answers, |st| choose_no_now(st, cell()))
}

/// Set the same cell to all rows.
fn all(answers: Vec<(u16, Value)>) -> Done<()> {
    drive(answers, |st| choose_all_now(st, cell()))
}

/// Set the same cell to blocked.
fn blocked(answer: (u16, Value)) -> Done<()> {
    drive(vec![answer], |st| choose_blocked_now(st, cell()))
}

// The closest test is `two_factor_and_role_delete_read_the_abilities_again` above; it cannot be extended, because its actions send
// one request, and these change a cell of the Access table with several, any of which may be refused.
#[test]
fn the_levels_of_a_cell_read_the_abilities_again() {
    let policies = || held(&[7, 8]);
    let d = no(vec![(200, grant_row()), ok(), policies(), ok(), ok()]);
    let expected = [
        ("GET", "/permissions"),
        ("DELETE", "/permissions/5"),
        // The policies the cell has now, not those the page read before (issue #1350).
        ("GET", "/policies"),
        ("DELETE", "/policies/7"),
        ("DELETE", "/policies/8"),
    ];
    assert_eq!(d.asked, asked(&expected));
    changed(&d);
    let answers = vec![(200, grant_row()), ok(), policies(), ok(), refused()];
    partly(&no(answers));
    partly(&no(vec![(200, grant_row()), ok(), refused()]));
    kept(&no(vec![(200, grant_row()), refused()]));
    // Grants that cannot be read are not "no grant": its rules stay, or the grant would be left without a limit (issue #1350).
    let d = no(vec![refused()]);
    assert_eq!(d.asked, asked(&[("GET", "/permissions")]));
    kept(&d);

    let d = all(vec![ok(), held(&[7]), ok()]);
    let expected = [
        ("POST", "/permissions"),
        ("GET", "/policies"),
        ("DELETE", "/policies/7"),
    ];
    assert_eq!(d.asked, asked(&expected));
    changed(&d);
    kept(&all(vec![refused()]));
    partly(&all(vec![ok(), held(&[7]), refused()]));

    let d = blocked(ok());
    assert_eq!(d.asked, asked(&[("POST", "/permissions")]));
    changed(&d);
    kept(&blocked(refused()));
}

// The closest test is `two_factor_and_role_delete_read_the_abilities_again` above; it cannot be extended, because it changes a role,
// and these change who holds it (a member) or only its name, which reads nothing again.
#[test]
fn members_read_the_abilities_again_and_a_rename_does_not() {
    let member = |answer| {
        drive(vec![answer], |st| {
            set_member_roles_now(st, "u-1".into(), vec!["r-1".into()], true)
        })
    };
    let d = member(ok());
    assert_eq!(d.asked, asked(&[("PATCH", "/users/u-1")]));
    changed(&d);
    kept(&member(refused()));

    let renamed = |answer| {
        drive(vec![answer], |st| {
            let draft = Signal::new(None);
            let saving = Signal::new(false);
            let role = Role {
                id: "r-1".into(),
                name: "Editor".into(),
                ..Role::default()
            };
            async move {
                rename_now(st, role, draft, saving).await;
                saving()
            }
        })
    };
    let d = renamed(ok());
    assert_eq!(d.asked, asked(&[("PATCH", "/roles/r-1")]));
    assert_eq!(
        (d.reads, d.reloads, d.after),
        (0, 1, false),
        "a name changes no access"
    );
    let d = renamed(refused());
    assert_eq!((d.reads, d.reloads, d.after), (0, 0, false));
    assert_eq!(d.errors, ["Your role can't do this."]);
}

// Issue #1471. The closest test is `members_read_the_abilities_again_and_a_rename_does_not` above; it cannot be extended, because it is near
// the 60 lines of a test, and its save changes only a name: a new base changes what the members may do, the person's own access included.
#[test]
fn a_saved_base_reads_the_abilities_again() {
    let based = |answer| {
        drive(vec![answer], |st| {
            let role = Role {
                id: "r-1".into(),
                name: "Editor".into(),
                ..Role::default()
            };
            let mut draft = Details::of(&role, &None);
            draft.based_on = "r-2".into();
            rename_now(st, role, Signal::new(Some(draft)), Signal::new(true))
        })
    };
    let d = based(ok());
    assert_eq!(d.asked, asked(&[("PATCH", "/roles/r-1")]));
    changed(&d);
    kept(&based(refused()));
}

// The closest test is `a_failed_read_offers_to_read_again_and_never_shows_no_access` (state/abilities.rs); it cannot be extended,
// because it needs a running state and asks how many reads were started.
#[test]
fn reload_or_say_reads_the_abilities_again_on_success() {
    AppState::in_test_scope(|st| {
        assert_eq!(st.abilities_reads_asked(), 0);
        reload_or_say(st, Err("refused".into()));
        assert_eq!(st.abilities_reads_asked(), 0);
        reload_or_say(st, Ok(()));
        assert_eq!(st.abilities_reads_asked(), 1);
    });
}
