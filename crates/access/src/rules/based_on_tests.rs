//! Tests of the base a role may have.
//!
//! The closest tests are those of `Snapshot::base_chain` (`crates/core/src/model/held_tests.rs`), which read a chain that is stored.
//! They cannot be extended: this rule refuses a chain before it is stored, and it lives in this crate.

use super::*;
use headla_core::{ADMINISTRATOR_KEY, ANON_ROLE, AUTHENTICATED_ROLE};

fn role(id: &str, base: Option<&str>) -> Role {
    Role {
        key: Some(format!("{id}-key")),
        name: id.to_uppercase(),
        is_superuser: false,
        based_on: base.map(String::from),
        ..Role::administrator(id)
    }
}

/// `c` is based on `b` and `b` on `a`; `x` and `y` are a loop two changes at the same moment stored; `office` has an address list and
/// `clerk` is based on it; and the roles that stand alone, an administrator told by its flag and one told by its key among them.
fn snap() -> Snapshot {
    let flagged = Role {
        is_superuser: true,
        ..role("flagged", None)
    };
    let keyed = Role {
        key: Some(ADMINISTRATOR_KEY.into()),
        ..role("keyed", None)
    };
    let office = Role {
        ip_allow: vec!["203.0.113.0/24".into()],
        ..role("office", None)
    };
    Snapshot {
        roles: vec![
            office,
            role("clerk", Some("office")),
            role("a", None),
            role("b", Some("a")),
            role("c", Some("b")),
            role("x", Some("y")),
            role("y", Some("x")),
            role(ANON_ROLE, None),
            role(AUTHENTICATED_ROLE, None),
            flagged,
            keyed,
        ],
        ..Default::default()
    }
}

/// The base `id` gets when a caller without a role asks for `base`, or why it is refused.
fn checked(id: &str, base: &str) -> Result<String, String> {
    checked_for(&Caller::anon(), id, base)
}

/// The base `id` gets when `caller` asks for `base`, or why it is refused.
fn checked_for(caller: &Caller, id: &str, base: &str) -> Result<String, String> {
    let (snap, new) = (snap(), role("new", None));
    match check_base(&snap, snap.role(id).unwrap_or(&new), base, caller) {
        Ok(id) => Ok(id),
        Err(ApiError::Invalid(e)) if e.len() == 1 && e[0].field == "based_on" => {
            Err(e[0].message.clone())
        }
        Err(other) => panic!("not at the field: {other:?}"),
    }
}

#[test]
fn a_base_is_named_by_its_id_or_its_key() {
    for base in ["a", "a-key"] {
        assert_eq!(checked("new", base), Ok("a".into()));
    }
    assert_eq!(checked("c", "a"), Ok("a".into()), "a nearer base");
    assert_eq!(checked("b", "a"), Ok("a".into()), "the base it has");
    assert_eq!(checked("a", "x"), Ok("x".into()), "beside a stored loop");
}

#[test]
fn a_base_that_is_not_there_or_is_the_role_itself_is_refused() {
    let gone = "Role \"ghost\" doesn't exist.";
    assert_eq!(checked("a", "ghost"), Err(gone.into()));
    for itself in ["a", "a-key"] {
        let own = "A role can't be based on itself.";
        assert_eq!(checked("a", itself), Err(own.into()));
    }
}

#[test]
fn a_base_that_would_close_a_loop_is_refused() {
    for (base, name) in [("b", "B"), ("c", "C")] {
        let why = format!("\"{name}\" is already based on \"A\", so this would make a loop.");
        assert_eq!(checked("a", base), Err(why));
    }
    let stored = "\"Y\" is already based on \"X\", so this would make a loop.";
    assert_eq!(checked("x", "y"), Err(stored.into()));
}

#[test]
fn the_built_in_and_administrator_roles_neither_have_nor_are_a_base() {
    for alone in [ANON_ROLE, AUTHENTICATED_ROLE, "flagged", "keyed"] {
        let have =
            "The public role, the signed-in role and the Administrator role can't have a base.";
        assert_eq!(checked(alone, "a"), Err(have.into()), "{alone}");
        let be = format!("A role can't be based on \"{}\".", alone.to_uppercase());
        assert_eq!(checked("a", alone), Err(be), "{alone}");
    }
}

/// Issue #1387. The closest test is `a_caller_who_holds_the_role_keeps_their_own_address_in_the_list` in `address_tests.rs`, which gives a
/// role a list; here the role gets a base that has one, so the refusal is about another field and another check makes it.
#[test]
fn a_base_whose_address_list_would_lock_the_caller_out_is_refused() {
    let caller = |own: &str, address: Option<&str>| Caller {
        roles: vec![own.into()],
        ip: address.map(String::from),
        ..Caller::anon()
    };
    let (inside, outside) = (Some("203.0.113.7"), Some("198.51.100.7"));
    // The list of the base binds, and so does that of the role the base is based on.
    for base in ["office", "clerk"] {
        for address in [outside, None] {
            // `c` is based on `a` through `b`, so its members are bound too.
            for own in ["a", "a-key", "c"] {
                let said = checked_for(&caller(own, address), "a", base).unwrap_err();
                let name = base.to_uppercase();
                assert!(said.contains(&format!("\"{name}\"")), "{said}");
                assert!(said.contains("lock yourself out"), "{said}");
            }
            // Who is not bound by the changed role may give it any base.
            for own in ["x", "office"] {
                let given = checked_for(&caller(own, address), "a", base);
                assert_eq!(given, Ok(base.into()), "{own}");
            }
            let new = checked_for(&caller("a", address), "new", base);
            assert_eq!(new, Ok(base.into()), "nobody holds a new role");
            let above = checked_for(&caller("a", address), "b", base);
            assert_eq!(above, Ok(base.into()), "a role based on theirs");
        }
        let given = checked_for(&caller("a", inside), "a", base);
        assert_eq!(given, Ok(base.into()));
    }
    let open = checked_for(&caller("a", outside), "a", "x");
    assert_eq!(open, Ok("x".into()), "a base without a list");
}

// The closest tests are those above, whose roles have names of a few characters that the messages hold whole (issue #1794).
#[test]
fn a_refusal_cuts_the_names_of_stored_roles() {
    let mut snap = snap();
    for role in &mut snap.roles {
        role.name = format!("{}{}", role.name, "é".repeat(1000));
    }
    let cut = |name: &str| format!("\"{name}{}…\"", "é".repeat(64 - name.len()));
    let caller = Caller {
        roles: vec!["a".into()],
        ..Caller::anon()
    };
    for (base, start, end) in [
        ("flagged", format!("A role can't be based on {}", cut("FLAGGED")), "."),
        (
            "b",
            format!("{} is already based on {}", cut("B"), cut("A")),
            ", so this would make a loop.",
        ),
        (
            "office",
            cut("OFFICE"),
            " can't be used from the address you use now: you hold this role, or one based on it, and would lock yourself out.",
        ),
    ] {
        let said = snap.role("a").map(|a| check_base(&snap, a, base, &caller));
        let why = format!("{start}{end}");
        assert_eq!(said, Some(Err(ApiError::field("based_on", why))), "{base}");
    }
}
