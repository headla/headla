//! Reading an imported theme file.

use super::*;

#[test]
fn an_exported_theme_is_imported_again() {
    let theme = CustomTheme::from_base(Base::Dark);
    assert_eq!(imported(&theme.export().to_string()), Ok(theme));
}

#[test]
fn a_file_that_is_not_a_theme_is_refused_with_a_message() {
    for bad in [
        "",
        "not json",
        "[]",
        "{}",
        r#"{"base":"dark","colours":{"accent":"red"}}"#,
        r#"{"base":"dark","colours":{},"css":"body{display:none}"}"#,
    ] {
        assert!(imported(bad).is_err(), "{bad}");
    }
    let message = imported("not json").err().unwrap_or_default();
    assert!(message.contains("not JSON"), "{message}");
}
