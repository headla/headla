//! Every date the admin draws with a time and a zone is isolated from the text around it (issues #1834, #1938): in Arabic the text
//! beside a date must not change the order of its day, clock and zone. The scan (`date_scan`) follows each date from its formatter to
//! where it is drawn, so one isolated date hides no other one in the file, and it knows no variable name.

use headla_arch::date_scan::{
    functions_of_kind, plain_dates, plain_params, zone_formatters, NO_ZONE,
};
use headla_arch::source_scan::admin_sources;

/// Where dates are only measured (never drawn) or formatted for the other places.
const EXEMPT: [&str; 2] = ["/i18n/", "components/data/date_width"];

fn code_of(text: &str) -> &str {
    text.split("#[cfg(test)]").next().unwrap_or_default()
}

fn text_of<'a>(sources: &'a [(String, String)], end: &str) -> &'a str {
    sources
        .iter()
        .find(|(p, _)| p.ends_with(end))
        .map_or("", |(_, t)| t.as_str())
}

/// The formatters of `dates.rs` (it must still hold the ones this rule knows) and `date_cell`, which the scan trusts only while it isolates.
fn formatters_of(sources: &[(String, String)]) -> Vec<String> {
    let dates = text_of(sources, "i18n/dates.rs");
    let formatters = zone_formatters(dates);
    let known = [
        "time",
        "time_halves",
        "exact_halves",
        "exact_moment",
        "full",
        "exact",
        "formatted",
    ];
    for name in known {
        assert!(
            formatters.iter().any(|f| f == name),
            "{name} is a formatter of dates.rs"
        );
    }
    for off in NO_ZONE {
        assert!(
            dates.contains(&format!("fn {off}(")),
            "{off} is gone from dates.rs: update NO_ZONE"
        );
    }
    let cells = code_of(text_of(sources, "presentation/shared/cells.rs"));
    assert!(
        cells.contains("fn date_words(")
            && cells.contains("isolate(&t)")
            && cells.contains("date_words(s, text)"),
        "`date_cell` must draw its text through `date_words`, which isolates it (the fault of #1938 was a cell that did not)"
    );
    formatters
}

/// The functions that return a date text (wrappers) and those that isolate one, found by following calls until no new one turns up.
fn wrappers_and_isolators(
    files: &[&(String, String)],
    formatters: &[String],
) -> (Vec<String>, Vec<String>) {
    let (mut wrappers, mut isolators): (Vec<String>, Vec<String>) = (vec![], vec![]);
    for _ in 0..4 {
        for (_, text) in files {
            let (w, i) = functions_of_kind(code_of(text), formatters, &wrappers, &isolators);
            let new_w: Vec<_> = w.into_iter().filter(|n| !wrappers.contains(n)).collect();
            let new_i: Vec<_> = i.into_iter().filter(|n| !isolators.contains(n)).collect();
            wrappers.extend(new_w);
            isolators.extend(new_i);
        }
    }
    (wrappers, isolators)
}

/// Closest existing test: `every_icon_only_button_has_a_label_and_no_native_title` (`icon_buttons.rs`); it scans buttons, not dates,
/// so it cannot be extended. It replaces the hand-made list of 7 files and 7 literal strings this test held before (#1938).
#[test]
fn no_admin_file_draws_a_date_with_a_zone_as_plain_text() {
    let sources = admin_sources();
    let formatters = formatters_of(&sources);
    let files: Vec<_> = sources
        .iter()
        .filter(|(p, _)| !EXEMPT.iter().any(|e| p.contains(e)))
        .collect();
    let (wrappers, isolators) = wrappers_and_isolators(&files, &formatters);
    let params: Vec<_> = files
        .iter()
        .flat_map(|(_, t)| plain_params(code_of(t), &isolators))
        .collect();
    let (mut checked, mut problems) = (0, vec![]);
    for (path, text) in &files {
        let code = code_of(text);
        let found = plain_dates(code, &formatters, &wrappers, &isolators, &params);
        checked += usize::from(
            formatters
                .iter()
                .chain(&wrappers)
                .any(|n| code.contains(&format!("{n}("))),
        );
        problems.extend(found.into_iter().map(|f| format!("{path}: {f}")));
    }
    assert!(
        problems.is_empty(),
        "dates drawn as plain text:\n{}",
        problems.join("\n")
    );
    assert!(
        checked >= 15,
        "the scan found only {checked} files with dates"
    );
}
