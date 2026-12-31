//! The shell's layout state: is the left sidebar collapsed to icons, is the
//! right panel open, and what the `[` and `]` shortcuts do. Pure logic; the
//! shell keeps it in a signal and remembers it per user.

use serde::{Deserialize, Serialize};

/// Window width up to which the sidebar is a slide-in menu (the `max-width: 900px` of the shell styles).
pub const PHONE: u32 = 900;

/// Is a window of this width narrow enough for the menu button to slide the sidebar in?
pub fn is_phone(width: u32) -> bool {
    width <= PHONE
}

/// Window width up to which the right panel slides over the page instead of standing beside it (the `max-width: 1199px` of the shell styles).
pub const PANEL_OVERLAY: u32 = 1199;

/// Does the right panel slide over the page in a window of this width (it takes no room beside the form)?
pub fn panel_is_overlay(width: u32) -> bool {
    width <= PANEL_OVERLAY
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct ShellLayout {
    /// The left sidebar shows icons only.
    #[serde(default)]
    pub nav_collapsed: bool,
    /// The right context panel is open.
    #[serde(default)]
    pub aside_open: bool,
}

impl ShellLayout {
    /// The saved layout, else both panels as they start: the sidebar open and
    /// the right panel closed, at every window width. The right panel opens
    /// when a row is clicked or from the page header.
    pub fn initial(saved: Option<ShellLayout>) -> ShellLayout {
        saved.unwrap_or(ShellLayout {
            nav_collapsed: false,
            aside_open: false,
        })
    }

    /// The saved layout for a window of this kind. Where the right panel slides in over the page (`overlay`, see
    /// [`panel_is_overlay`]) it does not come back open after a reload; the saved choice for wider windows is kept.
    pub fn initial_for(saved: Option<ShellLayout>, overlay: bool) -> ShellLayout {
        let layout = ShellLayout::initial(saved);
        if overlay {
            ShellLayout {
                aside_open: false,
                ..layout
            }
        } else {
            layout
        }
    }

    /// The layout to remember. Where the panel slides over the page (`overlay`) its open state is not a choice to keep (it never
    /// comes back open), so the saved choice for wide windows stays and only the sidebar is taken from `self`.
    pub fn for_saving(self, saved: Option<ShellLayout>, overlay: bool) -> ShellLayout {
        if !overlay {
            return self;
        }
        ShellLayout {
            aside_open: saved.is_some_and(|s| s.aside_open),
            ..self
        }
    }

    /// The right panel open (a row was clicked).
    pub fn open_aside(self) -> ShellLayout {
        ShellLayout {
            aside_open: true,
            ..self
        }
    }

    /// The right panel closed (an item was opened: the page is the thing now, and the panel would only narrow it).
    pub fn close_aside(self) -> ShellLayout {
        ShellLayout {
            aside_open: false,
            ..self
        }
    }

    pub fn toggle_nav(self) -> ShellLayout {
        ShellLayout {
            nav_collapsed: !self.nav_collapsed,
            ..self
        }
    }

    pub fn toggle_aside(self) -> ShellLayout {
        ShellLayout {
            aside_open: !self.aside_open,
            ..self
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shortcut {
    /// `[`: the left sidebar.
    Nav,
    /// `]`: the right panel.
    Aside,
    /// Escape: close what slides in over the page on a phone, the menu first, then the right panel (nothing
    /// else open: nothing happens).
    CloseOverlay,
    /// `/`: the search box of the page (nothing happens on a page without one).
    Search,
}

/// The shortcut for a key press. Nothing happens while typing in a field or
/// with Ctrl, Alt or Cmd held (those belong to the browser).
pub fn shortcut(key: &str, modified: bool, typing: bool) -> Option<Shortcut> {
    if modified || typing {
        return None;
    }
    match key {
        "[" => Some(Shortcut::Nav),
        "]" => Some(Shortcut::Aside),
        "Escape" => Some(Shortcut::CloseOverlay),
        "/" => Some(Shortcut::Search),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_button_is_for_windows_up_to_900_px() {
        assert!(is_phone(390) && is_phone(768) && is_phone(900));
        assert!(!is_phone(901) && !is_phone(1440));
    }

    #[test]
    fn the_panel_slides_over_the_page_up_to_1199_px() {
        assert!(panel_is_overlay(390) && panel_is_overlay(901) && panel_is_overlay(1199));
        assert!(!panel_is_overlay(1200) && !panel_is_overlay(1440));
    }

    #[test]
    fn a_phone_starts_with_the_right_panel_closed_and_other_windows_keep_their_choice() {
        let saved = ShellLayout {
            nav_collapsed: true,
            aside_open: true,
        };
        for width in [390, 900, 901, 1199] {
            let l = ShellLayout::initial_for(Some(saved), panel_is_overlay(width));
            assert_eq!((l.nav_collapsed, l.aside_open), (true, false), "{width}px");
        }
        for width in [1200, 1440] {
            assert_eq!(
                ShellLayout::initial_for(Some(saved), panel_is_overlay(width)),
                saved,
                "{width}px"
            );
        }
        assert_eq!(
            ShellLayout::initial_for(None, true),
            ShellLayout::initial(None)
        );
    }

    #[test]
    fn a_window_with_a_sliding_panel_does_not_overwrite_the_saved_panel_choice() {
        let saved = ShellLayout {
            nav_collapsed: false,
            aside_open: true,
        };
        // On a tablet only the sidebar changes: the panel choice of wide windows stays saved.
        let tablet = ShellLayout::initial_for(Some(saved), true).toggle_nav();
        let kept = tablet.for_saving(Some(saved), true);
        assert_eq!((kept.nav_collapsed, kept.aside_open), (true, true));
        // Opening the panel over the page is not saved either: the saved choice stays, closed when nothing was saved.
        let closed = ShellLayout {
            aside_open: false,
            ..saved
        };
        assert!(
            !tablet
                .open_aside()
                .for_saving(Some(closed), true)
                .aside_open
        );
        let none = tablet.open_aside().for_saving(None, true);
        assert!(!none.aside_open);
        // A wide window saves what it shows.
        let wide = saved.close_aside();
        assert_eq!(wide.for_saving(Some(saved), false), wide);
    }

    #[test]
    fn escape_closes_the_menu_unless_typing_or_modified() {
        assert_eq!(
            shortcut("Escape", false, false),
            Some(Shortcut::CloseOverlay)
        );
        assert_eq!(shortcut("Escape", false, true), None);
        assert_eq!(shortcut("Escape", true, false), None);
    }

    #[test]
    fn the_right_panel_starts_closed_at_every_width() {
        let l = ShellLayout::initial(None);
        assert!(!l.aside_open);
        assert!(!l.nav_collapsed, "the sidebar starts open");
    }

    #[test]
    fn a_saved_layout_wins() {
        let saved = ShellLayout {
            nav_collapsed: true,
            aside_open: true,
        };
        assert_eq!(ShellLayout::initial(Some(saved)), saved);
    }

    #[test]
    fn a_click_opens_the_panel_and_keeps_it_open() {
        let closed = ShellLayout::initial(None);
        assert!(closed.open_aside().aside_open);
        assert!(
            closed.open_aside().open_aside().aside_open,
            "opening twice does not close it"
        );
        assert!(!closed.open_aside().toggle_aside().aside_open);
        assert!(!closed.open_aside().close_aside().aside_open);
        assert!(
            !closed.close_aside().aside_open,
            "closing a closed panel changes nothing"
        );
    }

    #[test]
    fn panels_toggle_independently() {
        let l = ShellLayout {
            nav_collapsed: false,
            aside_open: false,
        };
        let l = l.toggle_nav();
        assert_eq!((l.nav_collapsed, l.aside_open), (true, false));
        let l = l.toggle_aside();
        assert_eq!((l.nav_collapsed, l.aside_open), (true, true));
        assert_eq!(
            l.toggle_nav().toggle_aside(),
            ShellLayout {
                nav_collapsed: false,
                aside_open: false
            }
        );
    }

    #[test]
    fn brackets_are_the_shortcuts_unless_typing_or_modified() {
        assert_eq!(shortcut("[", false, false), Some(Shortcut::Nav));
        assert_eq!(shortcut("]", false, false), Some(Shortcut::Aside));
        assert_eq!(shortcut("[", false, true), None, "typing in a field");
        assert_eq!(shortcut("]", true, false), None, "Ctrl, Alt or Cmd held");
        assert_eq!(shortcut("a", false, false), None);
        assert_eq!(shortcut("/", false, false), Some(Shortcut::Search));
        assert_eq!(
            shortcut("/", false, true),
            None,
            "a slash typed in a field is a slash"
        );
        assert_eq!(shortcut("/", true, false), None, "Ctrl, Alt or Cmd held");
    }

    #[test]
    fn the_layout_survives_a_round_trip_and_old_data() {
        let l = ShellLayout {
            nav_collapsed: true,
            aside_open: true,
        };
        let json = serde_json::to_string(&l).unwrap_or_default();
        assert_eq!(serde_json::from_str::<ShellLayout>(&json).ok(), Some(l));
        let partial = serde_json::from_str::<ShellLayout>("{\"aside_open\": true}").ok();
        assert_eq!(
            partial,
            Some(ShellLayout {
                nav_collapsed: false,
                aside_open: true
            })
        );
    }
}
