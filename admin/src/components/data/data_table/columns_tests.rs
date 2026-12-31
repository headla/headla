//! Tests of the column layout and the grid built from it.

use super::*;

fn cols() -> Vec<Column> {
    vec![
        Column::new("title", "Title").sortable().min(150).grow(),
        Column::new("status", "Status").sortable(),
        Column::new("views", "Views").min(80),
        Column::new("notes", "Notes").hidden().grow(),
    ]
}

fn layout() -> ColumnLayout {
    ColumnLayout::from_defaults(&cols())
}

fn keys(l: &ColumnLayout) -> Vec<&str> {
    l.columns.iter().map(|c| c.key.as_str()).collect()
}

fn shown(v: &View) -> Vec<&str> {
    v.cols.iter().map(|c| c.key.as_str()).collect()
}

#[test]
fn defaults_follow_the_page() {
    let l = layout();
    assert_eq!(keys(&l), ["title", "status", "views", "notes"]);
    assert_eq!(
        l.columns.iter().map(|c| c.visible).collect::<Vec<_>>(),
        [true, true, true, false]
    );
    assert!(l.columns.iter().all(|c| c.width.is_none() && !c.pinned));
}

#[test]
fn saved_settings_are_fitted_to_the_current_columns() {
    let mut saved = layout();
    saved.move_by("views", -1);
    saved.resize("status", 220, 120, None);
    saved.columns.push(ColState {
        key: "gone".into(),
        width: None,
        visible: true,
        pinned: false,
    });
    saved.columns.push(ColState {
        key: "title".into(),
        width: Some(9),
        visible: true,
        pinned: false,
    });
    let mut now = cols();
    now.push(Column::new("slug", "Slug"));
    let l = saved.reconcile(&now);
    assert_eq!(
        keys(&l),
        ["title", "views", "status", "notes", "slug"],
        "kept order, dropped and added"
    );
    assert_eq!(l.columns[2].width, Some(220));
    assert!(l.columns[4].visible, "a new column shows by default");
}

#[test]
fn at_least_one_column_stays_visible() {
    let mut l = layout();
    l.toggle_visible("status");
    l.toggle_visible("views");
    l.toggle_visible("title");
    assert_eq!(
        shown(&l.view(&cols(), false)),
        ["title"],
        "the last visible column stays"
    );
    l.toggle_visible("notes");
    l.toggle_visible("title");
    assert_eq!(shown(&l.view(&cols(), false)), ["notes"]);
    let hidden_all = ColumnLayout {
        columns: vec![ColState {
            key: "title".into(),
            width: None,
            visible: false,
            pinned: false,
        }],
        ..Default::default()
    };
    let only_title: Vec<Column> = cols().into_iter().filter(|c| c.key == "title").collect();
    assert!(hidden_all.reconcile(&only_title).columns[0].visible);
}

#[test]
fn resizing_is_clamped() {
    let mut l = layout();
    l.resize("title", 400, 150, None);
    l.resize("status", 10, 120, None);
    l.resize("views", 5000, 80, None);
    l.resize("nope", 300, 80, None);
    assert_eq!(
        [l.columns[0].width, l.columns[1].width, l.columns[2].width],
        [Some(400), Some(120), Some(MAX_WIDTH)]
    );
}

#[test]
fn a_double_click_on_a_handle_gives_the_width_back() {
    let mut l = layout();
    l.resize("title", 400, 150, None);
    l.resize("status", 300, 120, None);
    l.toggle_pin("status", None);
    l.auto_width("title");
    l.auto_width("status");
    assert_eq!((l.columns[0].width, l.columns[1].width), (None, Some(300)));
}

#[test]
fn pinned_columns_come_first_with_offsets_and_fixed_widths() {
    let mut l = layout();
    l.toggle_pin("views", Some(160));
    l.toggle_pin("status", Some(170));
    let v = l.view(&cols(), true);
    assert_eq!(
        shown(&v),
        ["status", "views", "title"],
        "pinned first, in their order"
    );
    let lefts: Vec<Option<u32>> = v.cols.iter().map(|c| c.left).collect();
    assert_eq!(lefts, [Some(SELECT_WIDTH), Some(SELECT_WIDTH + 170), None]);
    assert_eq!((v.cols[0].width, v.cols[1].width), (Some(170), Some(160)));
    assert_eq!(
        v.cols.iter().map(|c| c.last_pinned).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert_eq!(l.view(&cols(), false).cols[0].left, Some(0));
    l.resize("status", 200, 120, None);
    l.toggle_pin("status", None);
    assert_eq!(shown(&l.view(&cols(), false)), ["views", "title", "status"]);
    assert!(
        l.columns[1].width.is_some(),
        "an unpinned column keeps its width"
    );
}

#[test]
fn only_growing_columns_share_free_space_and_fill_the_row() {
    let l = layout();
    let v = l.view(&cols(), true);
    assert_eq!(v.template, "44px minmax(150px,15fr) 100px 80px");
    assert_eq!(v.min_width, 44 + 150 + 100 + 80);
    assert!(!v.filler);
    let mut fixed = layout();
    for (k, w) in [("title", 300), ("status", 200), ("views", 100)] {
        fixed.resize(k, w, 80, None);
    }
    let v = fixed.view(&cols(), false);
    assert_eq!(v.template, "300px 200px 100px minmax(0, 1fr)");
    assert!(v.filler, "an empty track takes the rest of the row");
    fixed.toggle_visible("notes");
    assert!(
        !fixed.view(&cols(), false).filler,
        "a flexible column fills the row"
    );
}

#[test]
fn without_a_growing_column_an_empty_track_takes_the_rest() {
    let fixed = vec![
        Column::new("id", "ID").min(72),
        Column::new("n", "N").min(90),
    ];
    let v = ColumnLayout::from_defaults(&fixed).view(&fixed, false);
    assert_eq!(v.template, "72px 90px minmax(0, 1fr)");
    assert!(v.filler);
    assert_eq!(
        v.min_width,
        72 + 90,
        "the table scrolls sideways below this"
    );
}

/// Issue #1213: pinning fixes a column at the width it has on the page; a width a person set or sets later wins.
#[test]
fn pin_keeps_width() {
    let mut l = layout();
    l.toggle_pin("title", Some(213));
    l.toggle_pin("views", Some(90));
    assert_eq!(l.columns[0].width, Some(213));
    let v = l.view(&cols(), true);
    assert_eq!(
        (v.cols[1].key.as_str(), v.cols[1].left),
        ("views", Some(257))
    );
    l.resize("views", 95, 80, None);
    assert_eq!(l.view(&cols(), false).cols[1].width, Some(95));
    l.resize("status", 200, 120, None);
    l.toggle_pin("status", Some(140));
    assert_eq!(l.columns[1].width, Some(200), "the width a person set");
}

#[test]
fn unpin_keeps_width() {
    let mut l = layout();
    l.toggle_pin("title", Some(213));
    l.toggle_pin("title", Some(300));
    assert_eq!(
        (l.columns[0].pinned, l.columns[0].width),
        (false, Some(213))
    );
    // A pin saved without a width has none until its heading is drawn: its minimum is never taken for its width, nor saved as it.
    l.toggle_pin("views", None);
    assert_eq!(l.reconcile(&cols()).columns[2].width, None);
}

#[test]
fn columns_move_past_hidden_ones() {
    let mut l = layout();
    l.move_by("title", 1);
    assert_eq!(keys(&l), ["status", "title", "views", "notes"]);
    l.move_by("views", 1);
    assert_eq!(
        keys(&l),
        ["status", "title", "views", "notes"],
        "notes is hidden: nothing to pass"
    );
    l.toggle_visible("notes");
    l.move_by("views", 1);
    assert_eq!(keys(&l), ["status", "title", "notes", "views"]);
    l.move_by("status", -1);
    assert_eq!(
        keys(&l),
        ["status", "title", "notes", "views"],
        "already first"
    );
}

#[test]
fn dropping_a_header_on_another_takes_its_place() {
    let mut l = layout();
    l.drop_on("title", "views");
    assert_eq!(keys(&l), ["status", "views", "title", "notes"]);
    l.drop_on("title", "status");
    assert_eq!(keys(&l), ["title", "status", "views", "notes"]);
    l.drop_on("title", "title");
    l.drop_on("title", "nope");
    assert_eq!(keys(&l), ["title", "status", "views", "notes"]);
}

#[test]
fn settings_survive_a_round_trip_and_old_data() {
    let mut l = layout();
    l.resize("title", 333, 100, None);
    l.toggle_pin("title", None);
    let json = serde_json::to_string(&l).unwrap_or_default();
    assert_eq!(serde_json::from_str::<ColumnLayout>(&json).ok(), Some(l));
    let old: Option<ColumnLayout> = serde_json::from_str("{\"columns\": [{\"key\": \"a\"}]}").ok();
    assert_eq!(
        old.map(|l| (l.columns[0].visible, l.columns[0].pinned)),
        Some((true, false))
    );
    assert_eq!(min_width_of(&cols(), "views"), 80);
    assert_eq!(min_width_of(&cols(), "other"), 60);
}

#[test]
fn a_view_with_a_preview_column_has_a_track_at_its_end_and_only_one() {
    let v = layout().view(&cols(), true).with_preview();
    assert_eq!(
        v.template,
        format!("44px minmax(150px,15fr) 100px 80px {PREVIEW_WIDTH}px")
    );
    assert_eq!(v.min_width, 44 + 150 + 100 + 80 + PREVIEW_WIDTH);
    assert!(v.preview);
    let twice = v.clone().with_preview();
    assert_eq!(twice, v, "asking twice adds no second column");
    assert!(!layout().view(&cols(), true).preview);
}

#[test]
fn the_last_column_with_a_heading_ends_the_dividers() {
    let v = layout().view(&cols(), true);
    assert_eq!(
        super::super::header::last_named(&v),
        2,
        "views is the last shown column"
    );
    let mut with_buttons = cols();
    with_buttons.push(Column::new("actions", ""));
    let v = ColumnLayout::from_defaults(&with_buttons).view(&with_buttons, false);
    assert_eq!(
        super::super::header::last_named(&v),
        2,
        "a column of buttons with no heading gets no divider before it"
    );
}
