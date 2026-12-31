//! Keyboard navigation of the rows: arrows, Home, End, Page Up and Page Down.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Nav {
    Up,
    Down,
    First,
    Last,
    PageUp,
    PageDown,
}

/// What a key other than a movement does on the active row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKey {
    /// Enter: open the item (the page of the row).
    Open,
    /// Space: the quick look, the right panel.
    Preview,
    /// Escape: drop the selection.
    Clear,
}

/// The action a key asks for on a row.
pub fn row_key_of(key: &str) -> Option<RowKey> {
    match key {
        "Enter" => Some(RowKey::Open),
        " " => Some(RowKey::Preview),
        "Escape" => Some(RowKey::Clear),
        _ => None,
    }
}

/// Does a click open the item in this window? A click with Ctrl, Cmd, Shift or Alt held (and a middle click, which is not a `click`) is the
/// browser's: the row is a link, and it opens it in a new tab or window.
pub fn opens_here(ctrl: bool, meta: bool, shift: bool, alt: bool) -> bool {
    !(ctrl || meta || shift || alt)
}

/// Rows moved by Page Up and Page Down.
pub const PAGE_STEP: usize = 10;

/// The movement a key asks for.
pub fn nav_of(key: &str) -> Option<Nav> {
    match key {
        "ArrowUp" => Some(Nav::Up),
        "ArrowDown" => Some(Nav::Down),
        "Home" => Some(Nav::First),
        "End" => Some(Nav::Last),
        "PageUp" => Some(Nav::PageUp),
        "PageDown" => Some(Nav::PageDown),
        _ => None,
    }
}

/// The row to be active after a movement (None when there are no rows).
/// From no active row, Down and Page Down start at the first row, Up at the last.
pub fn move_active(current: Option<usize>, len: usize, nav: Nav) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    Some(match (current, nav) {
        (_, Nav::First) => 0,
        (_, Nav::Last) => last,
        (None, Nav::Up | Nav::PageUp) => last,
        (None, Nav::Down | Nav::PageDown) => 0,
        (Some(i), Nav::Up) => i.saturating_sub(1),
        (Some(i), Nav::Down) => (i + 1).min(last),
        (Some(i), Nav::PageUp) => i.saturating_sub(PAGE_STEP),
        (Some(i), Nav::PageDown) => (i + PAGE_STEP).min(last),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_map_to_movements() {
        assert_eq!(nav_of("ArrowDown"), Some(Nav::Down));
        assert_eq!(nav_of("Home"), Some(Nav::First));
        assert_eq!(nav_of("PageDown"), Some(Nav::PageDown));
        assert_eq!(nav_of("Enter"), None);
        assert_eq!(nav_of("a"), None);
    }

    #[test]
    fn enter_opens_space_previews_and_escape_clears() {
        assert_eq!(row_key_of("Enter"), Some(RowKey::Open));
        assert_eq!(row_key_of(" "), Some(RowKey::Preview));
        assert_eq!(row_key_of("Escape"), Some(RowKey::Clear));
        assert_eq!(row_key_of("a"), None);
        assert_eq!(row_key_of("ArrowDown"), None, "a movement is not a row key");
    }

    #[test]
    fn only_a_plain_click_opens_the_item_in_this_window() {
        assert!(opens_here(false, false, false, false));
        for held in [
            (true, false, false, false),
            (false, true, false, false),
            (false, false, true, false),
            (false, false, false, true),
        ] {
            assert!(!opens_here(held.0, held.1, held.2, held.3), "{held:?}");
        }
    }

    #[test]
    fn movements_stay_inside_the_rows() {
        assert_eq!(move_active(Some(0), 5, Nav::Up), Some(0));
        assert_eq!(move_active(Some(4), 5, Nav::Down), Some(4));
        assert_eq!(move_active(Some(1), 5, Nav::Down), Some(2));
        assert_eq!(move_active(Some(3), 5, Nav::Up), Some(2));
        assert_eq!(move_active(Some(2), 5, Nav::First), Some(0));
        assert_eq!(move_active(Some(2), 5, Nav::Last), Some(4));
        assert_eq!(move_active(Some(1), 50, Nav::PageDown), Some(11));
        assert_eq!(move_active(Some(45), 50, Nav::PageDown), Some(49));
        assert_eq!(move_active(Some(4), 50, Nav::PageUp), Some(0));
    }

    #[test]
    fn with_no_active_row_the_first_press_picks_one() {
        assert_eq!(move_active(None, 5, Nav::Down), Some(0));
        assert_eq!(move_active(None, 5, Nav::Up), Some(4));
        assert_eq!(move_active(None, 0, Nav::Down), None);
        assert_eq!(move_active(Some(3), 0, Nav::Last), None);
    }
}
