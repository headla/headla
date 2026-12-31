//! The memory a large see-through picture takes when it is cut and written as a PNG (issue #1191). A program of its own with one test: the
//! closest test, `two_photos_of_48_megapixels_asked_for_at_once_take_the_memory_of_one` (files_memory.rs of the server), has photos without
//! alpha and counts every byte of its process, so what one step takes cannot be told there.

use headla_core::files::{transform, Transform};
use headla_services::files::codecs;
use headla_testkit::memory::Watch;
use headla_testkit::webp_stream::see_through;

/// The picture has 16 megapixels: 61 MB each time its pixels are held.
#[test]
fn a_large_see_through_picture_is_cut_in_place_and_its_png_is_made_once() {
    let whole = codecs::decode(&see_through((4000, 4000)), "image/webp").unwrap();
    assert_eq!(whole.rgba[..4], [220, 60, 40, 128]);

    let cut = [("crop".to_string(), "1,1,3998,3998".to_string())];
    let cut = Transform::parse(&cut).unwrap().unwrap();
    let watch = Watch::start();
    let part = transform::apply(whole, &cut).unwrap();
    if let Some(took) = watch.took() {
        assert!(took < 20, "the cut took {took} MB beside the picture");
    }

    let png = codecs::builtin().get("png").unwrap();
    let watch = Watch::start();
    let made = png.encode(&part, None, None).unwrap();
    assert!(made.len() > 3998 * 3998 * 4, "written with its alpha");
    if let Some(took) = watch.took() {
        assert!((50..90).contains(&took), "the PNG took {took} MB");
    }
}
