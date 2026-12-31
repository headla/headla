//! Tests of the width of a column's words (issue #1033). Closest existing test: `date_width_tests.rs`, which holds the dates of a language to
//! their column; it measures no heading and no name, so it cannot be extended. What the browser measures is held by the self-test step
//! `tokens-names`; here a letter counts as its estimate.

use super::*;

#[test]
fn the_widest_text_counts_and_no_text_takes_no_room() {
    let texts = |all: &[&str]| all.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    assert_eq!(widest(&[], DATE), 0.0);
    // Ten letters at 7.4 px, whichever place the longest text has.
    assert_eq!(widest(&texts(&["ab", "abcdefghij", "abc"]), DATE), 74.0);
    // Five Arabic letters are wider than five Latin ones, and so than six.
    assert_eq!(
        widest(
            &texts(&["abcdef", "\u{0627}\u{0644}\u{062f}\u{0648}\u{0631}"]),
            DATE
        ),
        45.0
    );
}

#[test]
fn a_heading_has_room_for_its_arrows_and_its_menu_button() {
    // Measured in the browser at 1440 px: the heading cell "Role" takes 92 px and "Token" 103 px, drawn whole.
    assert!(
        (92..=96).contains(&heading_width("Role")),
        "{}",
        heading_width("Role")
    );
    assert!(heading_width("Token") >= 101, "{}", heading_width("Token"));
}

#[test]
fn a_name_column_holds_its_longest_name_and_never_cuts_its_heading() {
    let names = |all: &[&str]| all.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    assert_eq!(name_width("Name", &[]), heading_width("Name"));
    assert_eq!(name_width("Name", &names(&["CI"])), heading_width("Name"));
    // Measured in the browser at 14 px: "Production deploy bot" is 148 px, and its cell has 24 px of padding.
    let wide = name_width("Name", &names(&["CI", "Production deploy bot"]));
    assert!((172..=190).contains(&wide), "{wide}");
}

#[test]
fn the_labels_of_a_card_take_the_room_of_the_widest_one_up_to_a_limit() {
    let labels = |all: &[&str]| all.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    // Nine letters at 7.4 px, rounded up; a longer label wraps at 88 px (plus the 8 px gap) and leaves the rest to the values.
    assert_eq!(card_label_width(&labels(&["Name", "Last used"])), 75);
    assert_eq!(card_label_width(&labels(&["A label of many words"])), 96);
}

thread_local! { static DRAWN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

/// No other test draws a component that measures, so this one has its own case: the width of a text is asked again when its font arrives.
#[test]
fn what_measured_a_text_is_drawn_again_when_a_font_arrives() {
    use dioxus::prelude::*;
    fn app() -> Element {
        use_font_watch();
        DRAWN.with(|n| n.set(n.get() + 1));
        let wide = heading_width("Role");
        rsx! { "{wide}" }
    }
    let mut dom = VirtualDom::new(app);
    dom.rebuild_in_place();
    let first = DRAWN.with(|n| n.get());
    dom.in_runtime(|| fonts_arrived(FONTS.signal()));
    dom.render_immediate(&mut dioxus::core::NoOpMutations);
    assert_eq!(DRAWN.with(|n| n.get()), first + 1);
}
