//! The sign-in methods of the admin (issue #202): the registry, what a list from the server becomes, and that the page can
//! always draw a way to sign in.

use super::*;

#[test]
fn the_password_method_has_a_view_and_a_gallery_entry_and_an_unknown_one_has_none() {
    assert_eq!(
        shared().ids().collect::<Vec<_>>(),
        ["password", "google", "microsoft", "github", "oidc"]
    );
    assert!(shared().duplicate_ids().is_empty());
    assert!(view("password").is_some());
    assert!(
        view("passkey").is_none(),
        "the page leaves out a method it has no view for"
    );
    for v in shared().all() {
        let g = v.gallery();
        assert_eq!(g.info.id, v.id(), "the sample is a method of the entry");
        assert!(!g.info.label.is_empty() && !g.info.flow.is_empty());
    }
    let names: Vec<String> = labels().into_iter().map(|(_, label)| label).collect();
    assert_eq!(
        names,
        [
            "Password",
            "Google",
            "Microsoft",
            "GitHub",
            "OpenID Connect"
        ]
    );
    for id in ["google", "microsoft", "github", "oidc"] {
        assert_eq!(
            view(id).map(|v| v.gallery().info.flow),
            Some("redirect".into())
        );
    }
}

fn method(id: &str, label: &str, flow: &str) -> Method {
    Method {
        id: id.into(),
        label: label.into(),
        flow: flow.into(),
        ..Method::default()
    }
}

#[test]
fn the_list_of_the_server_is_read_in_its_order_with_the_flow_of_each_method() {
    let answer = vec![
        method("password", "Password", "credentials"),
        method("oidc", "Company sign-in", "redirect"),
    ];
    let list = listed(&answer);
    let seen: Vec<(&str, &str)> = list
        .iter()
        .map(|m| (m.id.as_str(), m.flow.as_str()))
        .collect();
    assert_eq!(seen, [("password", "credentials"), ("oidc", "redirect")]);
    assert_eq!(list[1].label, "Company sign-in");
}

#[test]
fn a_method_without_a_label_or_a_flow_is_named_by_its_id_and_walked_with_credentials() {
    let list = listed(&[method("magic", "", "")]);
    assert_eq!(
        (list[0].label.as_str(), list[0].flow.as_str()),
        ("magic", "credentials")
    );
}

#[test]
fn a_list_with_no_method_gives_the_password_so_a_person_can_always_sign_in() {
    for answer in [vec![], vec![method("", "no id", "credentials")]] {
        assert_eq!(listed(&answer), vec![MethodInfo::password()], "{answer:?}");
    }
}
