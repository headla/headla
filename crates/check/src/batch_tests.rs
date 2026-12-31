//! The screenshot batch covers the three widths of the admin and every screen of the issue "every screen works on
//! a phone and a tablet": content list, item editor, data model, roles and grants, users, settings, activity.

use super::*;

#[test]
fn the_pictures_cover_390_768_and_1440_px() {
    let widths: Vec<u32> = SIZES.iter().map(|s| s.0).collect();
    assert_eq!(widths, vec![1440, 768, 390]);
}

#[test]
fn the_pictures_cover_every_screen_of_the_admin() {
    let paths: Vec<&str> = PAGES.iter().map(|p| p.1).collect();
    for wanted in [
        "/admin/content/articles",
        "/admin/content/articles/1",
        "/admin/content/articles/new",
        "/admin/model",
        "/admin/model/articles",
        "/admin/roles",
        "/admin/roles/018f0000-0000-7000-8000-00000000000e",
        "/admin/users",
        "/admin/users/new",
        "/admin/settings",
        "/admin/activity",
        "/admin/account",
    ] {
        assert!(paths.contains(&wanted), "no picture of {wanted}");
    }
}

#[test]
fn the_names_of_the_pictures_are_unique() {
    let mut names: Vec<&str> = PAGES.iter().map(|p| p.0).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(before, names.len());
}

// Review of the #407 fix round (issue #498): the sections are read from the page, so a gallery that lists none (a renamed
// class, a page that did not draw) would give no section pictures and still pass. Extends the batch tests above.
#[test]
fn a_gallery_that_lists_no_section_is_a_failure() {
    assert!(listed(Vec::new()).is_err());
    let two = vec!["select".to_string(), "tags".to_string()];
    assert_eq!(listed(two.clone()), Ok(two));
}
