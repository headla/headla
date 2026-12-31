//! Tests of one cell of the Access table: what the cell shows and which levels its menu offers (issue #727).

use super::super::{access_table, support};
use super::*;
use crate::components::Clicks;
use crate::features::access::pages::roles::base::Source;
use dioxus::core::{AttributeValue, ElementId, Event, Mutation, Mutations};
use std::rc::Rc;

// The closest test is `an_old_public_deny_is_shown_as_no` (`level_tests.rs`); it cannot be extended, because it does not reach the
// attribute the grid tests read.
#[test]
fn the_effect_follows_the_shown_level() {
    let shown = shown(Level::Blocked, headla_core::ANON_ROLE);
    assert_eq!(effect_of(shown), "", "an old public deny works as No");
    assert_eq!(effect_of(Level::Blocked), "deny");
}

/// The values the edits give the attribute `wanted`.
pub(super) fn values_of(edits: &Mutations, wanted: &str) -> Vec<String> {
    edits
        .edits
        .iter()
        .filter_map(|m| match m {
            Mutation::SetAttribute {
                name,
                value: AttributeValue::Text(v),
                ..
            } if *name == wanted => Some(v.clone()),
            _ => None,
        })
        .collect()
}

pub(super) fn test_ids(edits: &Mutations) -> Vec<String> {
    values_of(edits, "data-testid")
}

/// The element that answers a click (the cell's menu button: the only one a closed cell has).
fn clicked(edits: &Mutations) -> Option<ElementId> {
    edits.edits.iter().find_map(|m| match m {
        Mutation::NewEventListener { name, id } if name == "click" => Some(*id),
        _ => None,
    })
}

thread_local! { static FROM: std::cell::RefCell<Option<(Inherited, bool)>> = const { std::cell::RefCell::new(None) }; }
thread_local! { static ROLE: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

/// One open cell of `role` (the menu button is pressed): the `data-testid` of every item of its menu.
fn menu_of(role: &str) -> Vec<String> {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let panel = use_signal(|| None);
        let place = Place {
            resource: "articles".into(),
            privilege: "select",
            role: ROLE.with(|r| r.borrow().clone()),
        };
        let (from, locked) = FROM.with(|f| f.borrow().clone()).unzip();
        rsx! { LevelCell { place, title: "Articles", limits: true, locked: locked.unwrap_or(false), grants: vec![], policies: vec![], panel, from } }
    }
    ROLE.with(|r| *r.borrow_mut() = role.to_string());
    set_event_converter(Box::new(Clicks));
    let mut dom = VirtualDom::new(app);
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    assert!(test_ids(&first)
        .iter()
        .all(|id| !id.starts_with("level-articles-select-") || id.ends_with("-note")));
    let Some(button) =
        clicked(&first).filter(|_| test_ids(&first).contains(&"grant-articles-select".into()))
    else {
        return Vec::new();
    };
    let click: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(())));
    dom.runtime()
        .handle_event("click", Event::new(click, true), button);
    // One render draws the open menu; its effects (which measure the page) run only on the next one, which a test never needs.
    let mut opened = Mutations::default();
    dom.render_immediate(&mut opened);
    test_ids(&opened)
        .into_iter()
        .filter(|id| id.starts_with("level-articles-select-") && !id.ends_with("-list"))
        .collect()
}

// The closest test is `the_public_role_offers_no_blocked_and_marks_an_old_deny` (`level_tests.rs`); it cannot be extended, because it checks the list
// `choices()` gives, and this checks that the cell's menu is drawn from it (issue #727).
#[test]
fn the_menu_of_a_public_cell_offers_no_blocked() {
    let public = menu_of(headla_core::ANON_ROLE);
    assert_eq!(
        public,
        [
            "level-articles-select-no",
            "level-articles-select-all",
            "level-articles-select-some"
        ]
    );
    let other = menu_of("editor");
    assert!(
        other.contains(&"level-articles-select-blocked".to_string()),
        "{other:?}"
    );
}

// Issue #1471. The closest test is `the_menu_of_a_public_cell_offers_no_blocked` above; it cannot be extended, because its cells have no
// base, and this is what a cell with one offers: every own level and the way to the base, and to a reader nothing that changes it.
#[test]
fn an_inherited_cell_offers_own_levels_and_the_base_and_is_read_only_for_a_reader() {
    let from = from_author();
    let menu = |locked: bool| {
        FROM.with(|f| *f.borrow_mut() = Some((from.clone(), locked)));
        let items = menu_of("editor");
        FROM.with(|f| *f.borrow_mut() = None);
        items
    };
    let expected = ["own", "no", "all", "some", "blocked", "open-author"];
    assert_eq!(
        menu(false),
        expected.map(|item| format!("level-articles-select-{item}"))
    );
    assert!(menu(true).is_empty(), "a reader gets no menu");
    assert_eq!(source::note(&from), "from Author");
    let adds = Inherited { adds: true, ..from };
    assert_eq!(source::note(&adds), "also from Author");
}

/// An All that comes from the role Author.
fn from_author() -> Inherited {
    Inherited {
        level: Level::All,
        sources: vec![Source {
            id: "author".into(),
            name: "Author".into(),
            policy: false,
            holder: "author".into(),
            holder_name: "Author".into(),
        }],
        adds: false,
        fills: false,
        own: Level::No,
        role_name: "Editors".into(),
    }
}

thread_local! { static AT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

// Issue #1471. The closest test is `an_inherited_cell_offers_own_levels_and_the_base_and_is_read_only_for_a_reader` above; it cannot be
// extended, because it reads the items of an open menu, and this cell has none: it is one button that leads to the base.
#[test]
fn the_inherited_cell_of_a_reader_says_its_level_and_a_press_opens_the_base() {
    fn app() -> Element {
        let st = use_context_provider(AppState::for_test);
        AT.with(|at| *at.borrow_mut() = st.route().path());
        let panel = use_signal(|| None);
        let place = Place {
            resource: "articles".into(),
            privilege: "select",
            role: "editor".into(),
        };
        rsx! { LevelCell { place, title: "Articles", limits: true, locked: true, grants: vec![], policies: vec![], panel, from: Some(from_author()) } }
    }
    set_event_converter(Box::new(Clicks));
    let mut dom = VirtualDom::new(app);
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    assert!(test_ids(&first).contains(&"inherited-articles-select".to_string()));
    assert_eq!(values_of(&first, "data-level"), ["all"]);
    assert_eq!(values_of(&first, "data-inherited"), ["author"]);
    let name = values_of(&first, "aria-label").join("");
    assert!(name.contains("All · from Author"), "{name}");
    let Some(button) = clicked(&first) else {
        panic!("the cell cannot be pressed");
    };
    let click: Rc<dyn std::any::Any> = Rc::new(PlatformEventData::new(Box::new(())));
    dom.runtime()
        .handle_event("click", Event::new(click, true), button);
    dom.render_immediate(&mut Mutations::default());
    let at = AT.with(|at| at.borrow().clone());
    assert!(at.ends_with("/roles/author"), "the press leads to {at}");
}

thread_local! { static FIRST_AREA: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }

// Issue #1328. The closest test is `the_menu_of_a_public_cell_offers_no_blocked` above, which draws one cell; this draws the whole table of
// an access policy: its id is no role, so the list of roles is empty and every cell must still be the policy's own.
#[test]
fn the_access_table_draws_the_cells_of_a_policy_with_no_roles() {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let st = use_context::<AppState>();
        let area = access_table::resources_of(st).remove(0).0;
        FIRST_AREA.with(|a| *a.borrow_mut() = area.clone());
        let mut own = support::grant(&area, "select", "allow", None);
        own.role = "p-1".into();
        rsx! { access_table::AccessTable { roles: vec![], grants: vec![own], policies: vec![], current: "p-1", who: "This policy", locked: false } }
    }
    let mut dom = VirtualDom::new(app);
    let mut first = Mutations::default();
    dom.rebuild(&mut first);
    let area = FIRST_AREA.with(|a| a.borrow().clone());
    let ids = test_ids(&first);
    assert!(ids.contains(&format!("grant-row-{area}")), "{ids:?}");
    assert!(
        ids.contains(&format!("grant-{area}-select")),
        "a cell of the policy is drawn: {ids:?}"
    );
    let levels = values_of(&first, "data-level");
    assert_eq!(
        levels.first().map(String::as_str),
        Some("all"),
        "the grant of the policy is its cell: {levels:?}"
    );
    assert!(
        !levels.iter().any(|l| l == "inherited"),
        "a policy has no base"
    );
}
