//! The card of one provider for a person who may not change it (issue #1850): the same parts as `card.rs` as text, with no box to type in and
//! no Save button. Whether a client secret is saved is all that is said of it.

use super::card::RedirectAddress;
use crate::components::Switch;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::providers::ProviderSettings;

/// `text`, or `none` when nothing is set.
fn or(text: &str, none: String) -> String {
    if text.is_empty() {
        none
    } else {
        text.to_string()
    }
}

/// The name of the role `id` of new accounts; a person who may not read roles is told only that there is one.
fn role_name(roles: &[Role], id: &str) -> String {
    let named = roles.iter().find(|r| r.id == id).map(|r| r.name.clone());
    match named {
        Some(name) => name,
        None if id.is_empty() => t!("common-none"),
        None => t!("auth-providers-hidden-role"),
    }
}

/// The client id, whether a secret is saved and the address of the provider, as (label, words) pairs.
fn client(p: &ProviderSettings) -> Vec<(String, String)> {
    let secret = if p.secret_saved {
        t!("auth-providers-secret-is-saved")
    } else {
        t!("auth-providers-no-secret")
    };
    let issuer = or(&p.issuer, or(&p.default_issuer, t!("common-none")));
    vec![
        (
            t!("auth-providers-client-id"),
            or(&p.client_id, t!("common-none")),
        ),
        (t!("auth-providers-client-secret"), secret),
        (t!("auth-providers-issuer"), issuer),
    ]
}

/// The role and the domains of new accounts, as (label, words) pairs; none while nobody may sign up.
fn signup(p: &ProviderSettings, roles: &[Role]) -> Vec<(String, String)> {
    if !p.signup_enabled {
        return vec![];
    }
    let domains = p.allowed_domains.join(", ");
    vec![
        (
            t!("auth-providers-signup-role"),
            role_name(roles, &p.signup_role),
        ),
        (
            t!("auth-providers-domains"),
            or(&domains, t!("auth-providers-any-domain")),
        ),
    ]
}

/// Each label with its words under it; a long address goes on in the next line.
#[component]
fn Words(facts: Vec<(String, String)>) -> Element {
    rsx! {
        for (label, words) in facts {
            div { key: "{label}", class: "field",
                div { class: "label", "{label}" }
                div { class: "provider-words", "{words}" }
            }
        }
    }
}

#[component]
pub fn ProviderRead(saved: ProviderSettings, roles: Vec<Role>) -> Element {
    let id = saved.id.clone();
    rsx! {
        div { class: "card", "data-testid": "provider-settings-{id}",
            h3 { class: "card-title", "{saved.label}" }
            div { class: "stack", style: "margin-top:0.75rem",
                fieldset { class: "read-only-form stack", disabled: true,
                    Switch { label: t!("auth-providers-turn-on", provider = isolate(&saved.label)), checked: saved.enabled, disabled: true, testid: "provider-enabled-{id}", onchange: |_| {} }
                    Words { facts: client(&saved) }
                    Switch { label: t!("auth-providers-signup"), checked: saved.signup_enabled, disabled: true, testid: "provider-signup-{id}", onchange: |_| {} }
                    Words { facts: signup(&saved, &roles) }
                    Switch { label: t!("auth-providers-trust-mfa"), checked: saved.trust_mfa, disabled: true, testid: "provider-trust-mfa-{id}", onchange: |_| {} }
                }
                RedirectAddress { id: id.clone(), address: saved.redirect_uri.clone() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(p: &ProviderSettings, roles: &[Role]) -> Vec<String> {
        let all = client(p).into_iter().chain(signup(p, roles));
        all.map(|(_, words)| words).collect()
    }

    // The closest test is `nothing_typed_is_nothing_to_save_and_the_secret_box_starts_empty` (`form.rs`), which is about what is typed.
    #[test]
    fn a_person_reads_what_is_set_and_what_is_not_in_words() {
        let mut p = ProviderSettings {
            default_issuer: "https://accounts.example.com".into(),
            ..ProviderSettings::default()
        };
        let none = [
            "None",
            "No secret is saved.",
            "https://accounts.example.com",
        ];
        assert_eq!(words(&p, &[]), none);
        p.client_id = "abc".into();
        p.secret_saved = true;
        p.issuer = "https://idp.example.com".into();
        p.signup_enabled = true;
        p.signup_role = "r1".into();
        let set = ["abc", "A secret is saved.", "https://idp.example.com"];
        let rest = ["A role you can't see", "Any domain"];
        assert_eq!(words(&p, &[]), [&set[..], &rest].concat());
        let role = Role {
            id: "r1".into(),
            name: "Editor".into(),
            ..Role::default()
        };
        p.allowed_domains = vec!["a.example".into(), "b.example".into()];
        let rest = ["Editor", "a.example, b.example"];
        assert_eq!(words(&p, &[role]), [&set[..], &rest].concat());
        p.signup_role.clear();
        assert_eq!(words(&p, &[])[3], "None");
    }
}
