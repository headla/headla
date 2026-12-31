//! Tests of a cell in which an access policy beats the role's own grant (issues #1369, #1471), drawn as part of the whole table.
//!
//! The closest tests are the ones in `cell_tests.rs` (their helpers are used here); they cannot hold these too, because that file would
//! pass 300 lines.

use super::super::{access_table, support};
use super::tests::{test_ids, values_of};
use super::*;
use dioxus::core::Mutations;

/// The first drawing of the `articles`/`select` cell of a role that is set to `own` there, with an access policy that says `source`.
fn drawn(own: &str, source: &str, locked: bool) -> Mutations {
    #[component]
    fn One(own: String, source: String, locked: bool) -> Element {
        use_context_provider(AppState::for_test);
        let area = access_table::resources_of(use_context::<AppState>())
            .remove(0)
            .0;
        let grant = |holder: &str, effect: &str| Grant {
            role: holder.into(),
            ..support::grant(&area, "select", effect, None)
        };
        let role = headla_wire::access::Role {
            id: "staff".into(),
            name: "Staff".into(),
            access_policies: vec!["p-1".into()],
            ..Default::default()
        };
        let mut mine = grant("staff", "allow");
        mine.columns = (own == "some").then(|| vec!["title".into()]);
        let grants = vec![mine, grant("p-1", &source)];
        rsx! { access_table::AccessTable { roles: vec![role], grants, policies: vec![], current: "staff", who: "Staff", locked } }
    }
    let mut dom = VirtualDom::new_with_props(
        One,
        OneProps {
            own: own.into(),
            source: source.into(),
            locked,
        },
    );
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    first
}

// The closest test is `the_access_table_draws_the_cells_of_a_policy_with_no_roles` above; it draws a table no source reaches, and a
// second table in it would hide which one an attribute belongs to.
#[test]
fn a_cell_with_a_grant_of_its_own_keeps_its_menu_and_names_the_source_that_beats_it() {
    for (own, source, level, why) in [
        ("all", "deny", "blocked", "Staff is set to All here"),
        ("some", "allow", "all", "Staff is set to Some here"),
    ] {
        for locked in [false, true] {
            let first = drawn(own, source, locked);
            let ids = test_ids(&first);
            let area = &ids[0]["grant-row-".len()..];
            let has = |kind: &str| ids.contains(&format!("{kind}-{area}-select"));
            assert_eq!(has("inherited"), locked, "own {own}: {ids:?}");
            assert_eq!(has("grant"), !locked, "own {own}: {ids:?}");
            assert_eq!(values_of(&first, "data-level")[0], level);
            assert_eq!(values_of(&first, "data-inherited"), ["p-1"]);
            let tips = values_of(&first, "title");
            assert!(tips.iter().any(|t| t.contains(why)), "{tips:?}");
            let names = values_of(&first, "aria-label");
            assert!(names.iter().any(|n| n.contains(" · from p-1")), "{names:?}");
            assert!(values_of(&first, "class")
                .contains(&format!("level-btn level-{level} level-inherited")));
        }
    }
}

// The closest test is the one above, which reads what is drawn; the menu, which marks the role's own level, is drawn only once it is open.
#[test]
fn the_menu_marks_the_level_of_the_role_and_the_button_the_one_that_counts() {
    let mut denied = source::tests::from(true, "staff", Level::All);
    denied.level = Level::Blocked;
    let at = Place {
        resource: "articles".into(),
        privilege: "select",
        role: "editor".into(),
    };
    let grants = [support::grant("articles", "select", "allow", None)];
    let under = face_of(&at, "Articles", (&grants, &[]), Some(&denied));
    assert_eq!((under.level, under.own), (Level::Blocked, Level::All));
    assert_eq!(under.name, "See Articles: Blocked · from READER");
    let own = face_of(&at, "Articles", (&grants, &[]), None);
    assert_eq!(
        (own.level, own.own, own.look.trim()),
        (Level::All, Level::All, "level-btn level-all")
    );
    // An old deny on the public role is drawn as No, with the look of a level that is not applied.
    let public = Place {
        role: headla_core::ANON_ROLE.into(),
        ..at
    };
    let old = [Grant {
        role: public.role.clone(),
        ..support::grant("articles", "select", "deny", None)
    }];
    let void = face_of(&public, "Articles", (&old, &[]), None);
    assert_eq!(
        (void.level, void.look.trim()),
        (Level::No, "level-btn level-void")
    );
}
