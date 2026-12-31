//! Tests of the list of roles: a page reads the members of its own roles only (issue #1656).
//!
//! The closest test is `roles_are_answered_page_by_page_or_whole_or_not_at_all` in `roles_person_tests.rs`. It cannot be extended: nobody holds
//! the roles of its project, and this one is about their members, whose number is also an order of the list.

use crate::testing::{role, services};
use crate::Services;
use headla_core::*;

/// The roles "a", "b" and "c", held by nobody, two people and one person.
fn snap() -> Snapshot {
    let held = [("ann", "b"), ("ben", "b"), ("ann", "c")];
    Snapshot {
        roles: ["a", "b", "c"].map(|id| role(id, false)).to_vec(),
        user_roles: held
            .map(|(user, role)| UserRole {
                user_id: user.into(),
                role_id: role.into(),
            })
            .to_vec(),
        ..Default::default()
    }
}

/// The roles of the page `page` of two roles, each with how many people hold it.
async fn page_of_two(s: &Services, sort: &str, page: usize) -> Vec<(String, usize)> {
    let ask = Query {
        sort: vec![sort.into()],
        limit: 2,
        limit_given: true,
        page: Some(page),
        ..Query::default()
    };
    let list = s.roles.list_by(&ask, &Caller::system(None)).await.unwrap();
    list.into_iter()
        .map(|r| (r.role.id, r.members.len()))
        .collect()
}

#[tokio::test]
async fn a_page_of_roles_reads_the_members_of_its_roles_and_of_no_other() {
    let (s, f) = services(snap());
    let read = || std::mem::take(&mut *f.roles.members_read.lock().unwrap());
    let row = |id: &str, members: usize| (id.to_string(), members);
    assert_eq!(
        page_of_two(&s, "-name", 1).await,
        [row("c", 1), row("b", 2)]
    );
    assert_eq!(read(), ["c", "b"]);
    assert_eq!(page_of_two(&s, "-name", 2).await, [row("a", 0)]);
    assert_eq!(read(), ["a"]);
    // The order by members needs those of every role, each read once.
    assert_eq!(
        page_of_two(&s, "-members", 1).await,
        [row("b", 2), row("c", 1)]
    );
    assert_eq!(read(), ["a", "b", "c"]);
    assert_eq!(
        page_of_two(&s, "members", 1).await,
        [row("a", 0), row("c", 1)]
    );
    assert_eq!(read(), ["a", "b", "c"]);
}
