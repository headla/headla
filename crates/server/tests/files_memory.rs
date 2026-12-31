//! The memory of the server while it resizes photos (issue #1072), read from Linux as the most the process held. A program of its own with one
//! test: the closest test, in files_formats.rs, shares its process with whatever is added there, and this counts every byte of the process.

mod common;

use common::access_token;
use common::uploads::{get_asset, upload, with_memory_store};
use headla_testkit::memory::Watch;
use headla_testkit::pictures::plain_jpeg;
use headla_testkit::{with_env, ADMIN_PW};

/// Two requests at the same time for a whole photo of 48 megapixels in another format, which holds all its pixels: one takes up to 440 MB,
/// both at once would take 840 MB. The limit is what two pictures of 16 megapixels took before photos were resized.
#[tokio::test(flavor = "multi_thread")]
async fn two_photos_of_48_megapixels_asked_for_at_once_take_the_memory_of_one() {
    with_env(true, |env| async move {
        let (s, _) = with_memory_store(&env);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let up = upload(&s, &admin, "phone.jpg", &plain_jpeg(8064, 6048)).await;
        let id = up.json()["data"]["id"].as_i64().unwrap();
        let whole = format!("/assets/{id}?format=webp");
        let part = format!("/assets/{id}?format=webp&crop=0,0,8064,6000");
        let watch = Watch::start();
        let (one, other) = tokio::join!(
            get_asset(&s, Some(&admin), &whole, &[]),
            get_asset(&s, Some(&admin), &part, &[]),
        );
        for answer in [one, other] {
            assert_eq!(answer.header("x-headla-transform"), "applied");
        }
        if let Some(took) = watch.took() {
            println!("two photos at once took {took} MB");
            assert!((150..522).contains(&took), "{took} MB");
        }
    })
    .await;
}
