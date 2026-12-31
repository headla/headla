//! The name of an account made for a provider's person (issue #1990): trimmed, split and cut.
//!
//! Closest test: `a_sign_up_from_outside_the_roles_list_makes_no_account` in `signup_tests.rs`, whose person this uses. It is about the
//! address and one name; its table, setup and checks fill the 50 lines that a function may have, and its file the 300 lines. How a
//! name is split is tested in full with `split_person_name` in `headla-core`.

use super::oidc::Verified;
use super::signup_tests::{nia, KEY};
use super::support_tests::config;
use super::ProviderConfig;
use crate::auth::network_tests::{with_ann, OUTSIDE};
use crate::testing::from;

#[tokio::test]
async fn a_sign_up_stores_the_name_of_the_provider_trimmed_and_cut() {
    let both_long = format!("{} {}", "é".repeat(101), "ü".repeat(101));
    let (first, last) = ("é".repeat(100), "ü".repeat(100));
    for (name, stored) in [
        (Some(" Nia  van Dam "), ("Nia", "van Dam")),
        (Some(both_long.as_str()), (first.as_str(), last.as_str())),
        (None, ("", "")),
    ] {
        let (s, f) = with_ann("open").await;
        let cfg = ProviderConfig {
            signup_enabled: true,
            ..config()
        };
        let person = Verified {
            name: name.map(String::from),
            ..nia()
        };
        let origin = from(OUTSIDE);
        let answer = s.auth.account_for(&cfg, (&person, KEY), &origin).await;
        let (made, _) = answer.unwrap();
        let people = f.users.users.lock().unwrap();
        let kept = people.iter().find(|u| u.id == made.id).unwrap();
        for user in [&made, kept] {
            let names = (user.first_name.as_str(), user.last_name.as_str());
            assert_eq!(names, stored, "{name:?}");
        }
    }
}
