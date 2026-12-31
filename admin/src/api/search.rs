//! The search parameters every list and `/search` send (issue #292): the typed text and the locale the server reads a typed day in
//! (`11/29/2026`). The locale is the language the person chose for the admin, else the browser's, the one the date inputs show and read
//! days in. A tag the server would refuse (`headla_core::users::language::is_tag`) is left out, so a search never fails on it.

use super::client::enc;
use headla_core::time::date_order::DateOrder;
use headla_core::users::language::is_tag;
use std::cell::RefCell;

thread_local! {
    /// The language the signed-in person chose for the admin (none: follow the browser).
    static CHOSEN: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Remember the language the person chose (None: the browser's); every later search sends it.
pub fn follow_chosen_language(chosen: Option<&str>) {
    CHOSEN.with(|c| *c.borrow_mut() = chosen.map(String::from));
}

/// The search parameters of a list (`&search=…&locale=…`), or nothing when `search` is blank.
pub fn search_param(search: &str) -> String {
    let typed = search.trim();
    if typed.is_empty() {
        return String::new();
    }
    match search_locale() {
        Some(locale) => format!("&search={}&locale={}", enc(typed), enc(&locale)),
        None => format!("&search={}", enc(typed)),
    }
}

/// The locale every search names now.
fn search_locale() -> Option<String> {
    let chosen = CHOSEN.with(|c| c.borrow().clone());
    locale_of(chosen, crate::platform::locale::language("en-US"))
}

/// A day written the way the search reads it, for the hint of a search box: `11/29/2026` for `en-US`, `29/11/2026` for `en-GB`.
pub fn day_hint() -> String {
    day_in(search_locale())
}

/// The day of the hint in the order of `locale`; `2026-11-29`, which every order reads, when the year comes first or no locale is known.
fn day_in(locale: Option<String>) -> String {
    let day = match locale.map(|l| DateOrder::of(&l)) {
        Some(DateOrder::Dmy) => "29/11/2026",
        Some(DateOrder::Mdy) => "11/29/2026",
        _ => "2026-11-29",
    };
    day.to_string()
}

/// The locale a search names: the chosen language, else the browser's; none when neither is a tag the server reads.
fn locale_of(chosen: Option<String>, browser: String) -> Option<String> {
    chosen
        .filter(|t| is_tag(t))
        .or(Some(browser).filter(|t| is_tag(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Moved with `search_param` from `client.rs`; unchanged.
    #[test]
    fn a_search_carries_the_locale_of_the_browser_so_a_typed_day_is_read_in_its_order() {
        follow_chosen_language(None);
        assert_eq!(
            search_param("  11/29/2026 notes "),
            "&search=11%2F29%2F2026%20notes&locale=en-US"
        );
        assert_eq!(search_param(" \t "), "", "nothing typed, nothing searched");
    }

    // Also the day of the search box's hint (`day_hint`), shown in the order the same locale names. Closest test: the one above, which reads the browser's locale off the browser (always `en-US` in a unit test); the choice of the
    // person and a browser tag the server refuses need `locale_of` with other inputs, so they are tested here.
    #[test]
    fn a_search_names_the_chosen_language_first_and_never_a_tag_the_server_refuses() {
        follow_chosen_language(Some("en-GB"));
        assert_eq!(
            search_param("1/2/2026"),
            "&search=1%2F2%2F2026&locale=en-GB"
        );
        assert_eq!(
            day_hint(),
            "29/11/2026",
            "the hint of the box writes a day in the order the search reads"
        );
        follow_chosen_language(None);
        assert_eq!(day_hint(), "11/29/2026", "the browser's en-US: month first");
        assert_eq!(
            day_in(Some("ja".into())),
            "2026-11-29",
            "year first: the form every order reads"
        );
        assert_eq!(
            day_in(None),
            "2026-11-29",
            "no locale: the form every order reads"
        );
        let browser = |t: &str| locale_of(None, t.to_string());
        assert_eq!(browser("de-DE"), Some("de-DE".to_string()));
        assert_eq!(browser("en-US-u-hc-h12"), None, "one-letter subtag");
        assert_eq!(browser("x-private"), None);
        assert_eq!(
            locale_of(Some("ar".into()), "en-US".into()),
            Some("ar".to_string())
        );
        assert_eq!(
            locale_of(Some("bad tag".into()), "fr-FR".into()),
            Some("fr-FR".to_string()),
            "a chosen language the server would refuse falls back to the browser's"
        );
    }
}
