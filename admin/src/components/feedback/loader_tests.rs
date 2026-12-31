//! The loader is the logo's drawing, and the page that shows before the admin has loaded draws the same mark.

use crate::components::icons::{BEAMS, RING};

const INDEX: &str = include_str!("../../../assets/index.html");

#[test]
fn the_ring_and_beams_are_the_drawing_of_the_logo_files() {
    let logo = include_str!("../../../assets/brand/headla-mark-colour-on-dark.svg");
    let first = RING
        .split(['M', 'Z'])
        .find(|p| p.starts_with(|c: char| c.is_ascii_digit()))
        .unwrap_or("");
    let start: Vec<&str> = first.split(' ').next().unwrap_or("").split(',').collect();
    // The simplified ring starts where the logo's first arc does.
    assert!(logo.contains(&format!("M{}", start[0])), "{start:?}");
    for beam in BEAMS {
        assert!(logo.contains(beam), "the logo has no beam {beam}");
    }
}

#[test]
fn the_page_before_the_admin_loads_draws_the_same_mark() {
    assert!(INDEX.contains(RING));
    assert!(INDEX.contains(BEAMS[0]) && INDEX.contains(BEAMS[1]));
    assert!(INDEX.contains("class=\"boot-loader\""));
}

#[test]
fn the_ring_is_a_closed_shape_of_two_arcs() {
    assert_eq!(RING.matches('M').count(), 2);
    assert_eq!(RING.matches('Z').count(), 2);
    assert!(RING.len() < 2500, "the ring stays small");
}
