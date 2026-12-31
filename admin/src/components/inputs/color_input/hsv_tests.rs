//! Tests of the maths of the colour picker: hue, saturation and brightness, the keys and the place of a pointer.

use super::*;

fn hsv(h: f64, s: f64, v: f64) -> Hsv {
    Hsv { h, s, v }
}

fn near(a: Hsv, b: Hsv) -> bool {
    (a.h - b.h).abs() < 0.1 && (a.s - b.s).abs() < 0.1 && (a.v - b.v).abs() < 0.1
}

#[test]
fn colours_are_read_as_hue_saturation_and_brightness() {
    assert!(near(from_rgb((255, 0, 0), 0.0), hsv(0.0, 100.0, 100.0)));
    assert!(near(from_rgb((0, 255, 0), 0.0), hsv(120.0, 100.0, 100.0)));
    assert!(near(from_rgb((0, 0, 255), 0.0), hsv(240.0, 100.0, 100.0)));
    // #0e9f8e: a teal, hue 173°, saturation 91.2 %, brightness 62.4 %.
    let teal = from_rgb((14, 159, 142), 0.0);
    assert!(
        (teal.h - 172.97).abs() < 0.05
            && (teal.s - 91.19).abs() < 0.05
            && (teal.v - 62.35).abs() < 0.05
    );
}

#[test]
fn a_grey_or_black_keeps_the_hue_it_had() {
    assert!(near(
        from_rgb((128, 128, 128), 200.0),
        hsv(200.0, 0.0, 50.2)
    ));
    assert!(near(from_rgb((0, 0, 0), 37.0), hsv(37.0, 0.0, 0.0)));
}

#[test]
fn hue_saturation_and_brightness_give_the_colour() {
    assert_eq!(to_rgb(hsv(0.0, 100.0, 100.0)), (255, 0, 0));
    assert_eq!(to_rgb(hsv(210.0, 100.0, 50.0)), (0, 64, 128));
    assert_eq!(to_rgb(hsv(360.0, 100.0, 100.0)), (255, 0, 0));
    assert_eq!(to_rgb(hsv(90.0, 0.0, 100.0)), (255, 255, 255));
    assert_eq!(to_rgb(hsv(90.0, 50.0, 0.0)), (0, 0, 0));
}

#[test]
fn a_colour_read_and_written_again_is_the_same() {
    for rgb in [
        (14, 159, 142),
        (47, 111, 224),
        (201, 42, 42),
        (1, 2, 3),
        (250, 250, 249),
    ] {
        assert_eq!(to_rgb(from_rgb(rgb, 0.0)), rgb);
    }
}

#[test]
fn the_place_in_the_area_is_saturation_across_and_brightness_up() {
    assert!(near(
        in_area(hsv(50.0, 0.0, 0.0), 0.0, 0.0),
        hsv(50.0, 0.0, 100.0)
    ));
    assert!(near(
        in_area(hsv(50.0, 0.0, 0.0), 1.0, 1.0),
        hsv(50.0, 100.0, 0.0)
    ));
    assert!(near(
        in_area(hsv(50.0, 0.0, 0.0), 0.25, 0.75),
        hsv(50.0, 25.0, 25.0)
    ));
    assert!(near(
        in_area(hsv(50.0, 0.0, 0.0), 1.5, -0.5),
        hsv(50.0, 100.0, 100.0)
    ));
}

#[test]
fn the_place_on_the_hue_strip_is_the_hue() {
    assert!(near(
        on_hue(hsv(0.0, 40.0, 60.0), 0.5),
        hsv(180.0, 40.0, 60.0)
    ));
    assert!(near(
        on_hue(hsv(0.0, 40.0, 60.0), 2.0),
        hsv(360.0, 40.0, 60.0)
    ));
}

#[test]
fn arrow_keys_move_in_the_area_by_one_or_by_ten_with_shift() {
    let at = hsv(10.0, 50.0, 50.0);
    assert!(near(
        area_key(at, "ArrowRight", false).unwrap(),
        hsv(10.0, 51.0, 50.0)
    ));
    assert!(near(
        area_key(at, "ArrowLeft", true).unwrap(),
        hsv(10.0, 40.0, 50.0)
    ));
    assert!(near(
        area_key(at, "ArrowUp", false).unwrap(),
        hsv(10.0, 50.0, 51.0)
    ));
    assert!(near(
        area_key(at, "ArrowDown", false).unwrap(),
        hsv(10.0, 50.0, 49.0)
    ));
    assert!(near(
        area_key(at, "PageUp", false).unwrap(),
        hsv(10.0, 50.0, 60.0)
    ));
    assert!(near(
        area_key(at, "PageDown", false).unwrap(),
        hsv(10.0, 50.0, 40.0)
    ));
    assert!(near(
        area_key(at, "Home", false).unwrap(),
        hsv(10.0, 0.0, 50.0)
    ));
    assert!(near(
        area_key(at, "End", false).unwrap(),
        hsv(10.0, 100.0, 50.0)
    ));
    assert_eq!(area_key(at, "a", false), None);
}

#[test]
fn keys_stop_at_the_edges() {
    assert!(near(
        area_key(hsv(0.0, 100.0, 0.0), "ArrowRight", true).unwrap(),
        hsv(0.0, 100.0, 0.0)
    ));
    assert!(near(
        area_key(hsv(0.0, 100.0, 0.0), "ArrowDown", false).unwrap(),
        hsv(0.0, 100.0, 0.0)
    ));
    assert!(near(
        hue_key(hsv(0.0, 1.0, 1.0), "ArrowLeft", false).unwrap(),
        hsv(0.0, 1.0, 1.0)
    ));
    assert!(near(
        hue_key(hsv(355.0, 1.0, 1.0), "ArrowRight", true).unwrap(),
        hsv(360.0, 1.0, 1.0)
    ));
}

#[test]
fn keys_on_the_hue_strip_turn_the_hue() {
    let at = hsv(100.0, 5.0, 6.0);
    assert!(near(
        hue_key(at, "ArrowRight", false).unwrap(),
        hsv(101.0, 5.0, 6.0)
    ));
    assert!(near(
        hue_key(at, "ArrowDown", true).unwrap(),
        hsv(90.0, 5.0, 6.0)
    ));
    assert!(near(
        hue_key(at, "PageUp", false).unwrap(),
        hsv(110.0, 5.0, 6.0)
    ));
    assert!(near(
        hue_key(at, "Home", false).unwrap(),
        hsv(0.0, 5.0, 6.0)
    ));
    assert!(near(
        hue_key(at, "End", false).unwrap(),
        hsv(360.0, 5.0, 6.0)
    ));
    assert_eq!(hue_key(at, "Enter", false), None);
}

#[test]
fn the_picker_keeps_its_own_place_while_it_gives_the_value() {
    // A grey from the picker keeps the hue the picker had; a value typed elsewhere is read afresh.
    let held = hsv(200.0, 0.0, 50.0);
    assert!(near(shown("#808080", held), held));
    assert!(near(shown("#ff0000", held), hsv(0.0, 100.0, 100.0)));
    assert!(near(shown("#7f7f7f", held), hsv(200.0, 0.0, 49.8)));
    assert!(near(shown("not a colour", held), held));
}

#[test]
fn recent_colours_are_newest_first_once_each_and_at_most_eight() {
    let list: Vec<String> = ["#111111", "#222222"].map(String::from).to_vec();
    assert_eq!(remember(&list, "#222222"), ["#222222", "#111111"]);
    assert_eq!(
        remember(&list, "#ABCDEF"),
        ["#abcdef", "#111111", "#222222"]
    );
    assert_eq!(remember(&list, "tomato"), list);
    let full: Vec<String> = (0..8).map(|i| format!("#00000{i}")).collect();
    let next = remember(&full, "#ffffff");
    assert_eq!(next.len(), 8);
    assert_eq!(next[0], "#ffffff");
    assert_eq!(next[7], "#000006");
}

#[test]
fn recent_colours_read_from_storage_drop_what_is_not_a_colour() {
    assert_eq!(
        read_recent("#111111,bad,#22222,#333333"),
        ["#111111", "#333333"]
    );
    assert_eq!(read_recent(""), Vec::<String>::new());
}

#[test]
fn a_pick_is_kept_at_once_in_the_stored_text() {
    assert_eq!(
        recent_after_pick("#111111,#222222", None, "#ABCDEF").as_deref(),
        Some("#abcdef,#111111,#222222")
    );
    assert_eq!(
        recent_after_pick("#111111,#222222", None, "#222222").as_deref(),
        Some("#222222,#111111")
    );
    assert_eq!(
        recent_after_pick("", None, "#ffffff").as_deref(),
        Some("#ffffff")
    );
    assert_eq!(recent_after_pick("#111111", None, "tomato"), None);
}

#[test]
fn a_drag_leaves_one_colour_and_separate_picks_all_stay() {
    // One control: a drag passes #aaaaaa then #bbbbbb (one entry, the last); a later separate pick keeps both.
    let mut stored = String::from("#111111");
    stored = recent_after_pick(&stored, None, "#aaaaaa").unwrap();
    stored = recent_after_pick(&stored, Some("#aaaaaa"), "#bbbbbb").unwrap();
    assert_eq!(stored, "#bbbbbb,#111111");
    stored = recent_after_pick(&stored, None, "#cccccc").unwrap();
    assert_eq!(stored, "#cccccc,#bbbbbb,#111111");
}

#[test]
fn two_controls_do_not_erase_each_other() {
    // Both controls read the stored text fresh at each pick, so field 2 keeps what field 1 saved.
    let mut stored = String::from("#111111");
    stored = recent_after_pick(&stored, None, "#aaaaaa").unwrap(); // field 1
    stored = recent_after_pick(&stored, None, "#bbbbbb").unwrap(); // field 2
    stored = recent_after_pick(&stored, Some("#aaaaaa"), "#a0a0a0").unwrap(); // field 1 drags on
    assert_eq!(stored, "#a0a0a0,#bbbbbb,#111111");
}

#[test]
fn the_spoken_value_of_the_area_changes_with_every_arrow_key() {
    // Up and Down move the brightness only; the spoken pair must still change (it holds both values).
    let at = hsv(200.0, 50.0, 50.0);
    for key in [
        "ArrowUp",
        "ArrowDown",
        "ArrowLeft",
        "ArrowRight",
        "PageUp",
        "PageDown",
    ] {
        let next = area_key(at, key, false).unwrap();
        assert_ne!(area_spoken(next), area_spoken(at), "{key}");
    }
    assert_eq!(area_spoken(at), (50, 50));
}

#[test]
fn a_drag_never_removes_a_colour_it_did_not_add() {
    // Closest test: `a_drag_leaves_one_colour_and_separate_picks_all_stay` (same stored-text setup); this one adds the
    // step result (`pick_step`) that the control really uses, which that test cannot reach.
    // #aaaaaa was in the list before the drag: the drag moves it to the front but never removes it later.
    let (stored, added) = pick_step("#111111,#aaaaaa", None, "#aaaaaa").unwrap();
    assert_eq!(
        (stored.as_str(), added.as_deref()),
        ("#aaaaaa,#111111", None)
    );
    let (stored, added) = pick_step(&stored, added.as_deref(), "#bbbbbb").unwrap();
    assert_eq!(
        (stored.as_str(), added.as_deref()),
        ("#bbbbbb,#aaaaaa,#111111", Some("#bbbbbb"))
    );
    let (stored, added) = pick_step(&stored, added.as_deref(), "#cccccc").unwrap();
    assert_eq!(
        (stored.as_str(), added.as_deref()),
        ("#cccccc,#aaaaaa,#111111", Some("#cccccc"))
    );
    // A new gesture passes no `replacing`, so every earlier pick stays.
    let (stored, _) = pick_step(&stored, None, "#dddddd").unwrap();
    assert_eq!(stored, "#dddddd,#cccccc,#aaaaaa,#111111");
    assert_eq!(pick_step(&stored, None, "tomato"), None);
}
