//! Tests of the templates: every built-in one renders with exactly the variables it lists, values are escaped,
//! a subject is one line, names stay in the folder, and a folder of files replaces the defaults per language.

use super::*;
use std::collections::BTreeMap;
use std::sync::Arc;

fn vars(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn all_vars(names: &[&str]) -> BTreeMap<String, String> {
    names
        .iter()
        .map(|n| (n.to_string(), format!("<{n}>")))
        .collect()
}

#[test]
fn every_built_in_template_renders_with_exactly_the_variables_it_lists() {
    for t in builtin::shared().all() {
        let (name, wanted) = (t.id(), t.variables());
        let ok = Templates::default().render(name, "en", &all_vars(wanted));
        let r = ok.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            !r.subject.is_empty() && !r.text.is_empty() && r.html.contains("<html>"),
            "{name}"
        );
        // Each listed variable is used, in the text and in the HTML.
        for var in wanted.iter() {
            assert!(
                r.text.contains(&format!("<{var}>")) || r.subject.contains(&format!("<{var}>")),
                "{name} text {var}"
            );
            assert!(
                r.html.contains(&format!("&lt;{var}&gt;")),
                "{name} html {var}"
            );
        }
        // A missing variable is an error, never an empty place.
        let missing = all_vars(&wanted[1..]);
        assert!(
            Templates::default().render(name, "en", &missing).is_err(),
            "{name}"
        );
    }
}

#[test]
fn html_values_are_escaped_and_text_ones_are_not() {
    let v = vars(&[("project", "A & <b>\"B\"</b>")]);
    let r = Templates::default()
        .render("test", "en", &v)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(r.html.contains("A &amp; &lt;b&gt;&quot;B&quot;&lt;/b&gt;"));
    assert!(!r.html.contains("<b>"));
    assert!(r.text.contains("A & <b>\"B\"</b>"));
}

#[test]
fn a_subject_is_one_line_whatever_the_value() {
    let v = vars(&[("project", "Shop\r\nBcc: evil@example.com")]);
    let r = Templates::default()
        .render("test", "en", &v)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !r.subject.contains('\n') && !r.subject.contains('\r'),
        "{:?}",
        r.subject
    );
}

#[test]
fn names_that_could_leave_the_folder_are_refused() {
    let t = Templates::default();
    for bad in ["../secret", "a/b", "", "invite.txt", "no such"] {
        assert!(t.render(bad, "en", &vars(&[])).is_err(), "{bad}");
    }
    assert!(t
        .render("test", "../x", &vars(&[("project", "p")]))
        .is_err());
}

#[test]
fn a_folder_replaces_the_defaults_per_language_and_falls_back() {
    let dir = std::env::temp_dir().join(format!("headla-templates-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let write = |file: &str, text: &str| {
        let _ = std::fs::write(dir.join(file), text);
    };
    write(
        "test.de.txt",
        "Subject: Test von {{project}}\n\nHallo aus {{project}}.\n",
    );
    write("test.de.html", "<html>Hallo {{project}}</html>");
    write("test.txt", "Subject: Own {{project}}\n\nOwn text.\n");
    let t = Templates::new(Some(dir.clone()));
    let v = vars(&[("project", "Shop")]);
    let de = t.render("test", "de", &v).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (de.subject.as_str(), de.html.as_str()),
        ("Test von Shop", "<html>Hallo Shop</html>")
    );
    let en = t.render("test", "en", &v).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (en.subject.as_str(), en.text.trim()),
        ("Own Shop", "Own text.")
    );
    assert!(
        en.html.contains("test email"),
        "no own html file: the built-in one"
    );
    let broken = t.render("test", "de", &vars(&[]));
    assert!(broken.is_err());
    write("test.txt", "no subject line here\n");
    assert!(
        t.render("test", "en", &v).is_err(),
        "a text without a subject line"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_registry_lists_the_ten_templates_each_with_both_texts_and_its_variables() {
    let mut ids: Vec<&str> = builtin::shared().ids().collect();
    let order: Vec<&str> = ids.clone();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [
            "account_locked",
            "email_change_confirm",
            "email_change_notice",
            "email_changed",
            "invite",
            "new_sign_in",
            "password_changed",
            "reset",
            "sign_in_method_changed",
            "test"
        ]
    );
    assert_eq!(order.first(), Some(&"invite"), "the order of the registry");
    for t in builtin::shared().all() {
        assert!(t.builtin("txt").is_some_and(|s| s.starts_with("Subject:")));
        assert!(t.builtin("html").is_some_and(|s| s.contains("<html>")));
        assert!(t.builtin("pdf").is_none());
        assert!(t.variables().contains(&"project"), "{}", t.id());
    }
}

#[test]
fn the_stores_are_asked_in_order_and_a_name_that_no_store_has_is_refused() {
    let store: Arc<dyn TemplateStore> = Arc::new(BuiltinStore);
    let only_built_in = Templates::with_stores(vec![store]);
    assert!(only_built_in
        .render("nope", "en", &BTreeMap::new())
        .is_err());
    let empty = Templates::with_stores(vec![]);
    assert!(empty
        .render("test", "en", &vars(&[("project", "p")]))
        .is_err());
}
