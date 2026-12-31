//! Issue #287: JPEG and WebP transforms. A JPEG another program wrote is uploaded and read back as a WebP 320 pixels across, twice (the second
//! answer is the kept copy, with the same bytes and tag); `format=auto` of a PNG answers WebP to a browser that accepts it and a PNG to one that
//! does not, with `Vary: Accept`; `format=auto` alone sends the original bytes of a JPEG; a photo a phone stored sideways comes back upright; a format that is not known is refused. The closest step, `files` (`api.rs`), is at the size limit of a file, so this
//! is a step of its own. Its files have fixed names and are removed before and after the checks, so a killed run leaves nothing behind.

use super::api::{get, picture as striped, upload};
use crate::report::Report;
use crate::target::{Request, Response, Target};
use headla::libs::core::files::sniff;
use headla::libs::services::files::codecs;
use headla_testkit::pictures::{HALVES_JPEG, SIDEWAYS_JPEG};

crate::steps::auto_step!("files-formats", 539, |c, r| {
    check(c.target, r).await;
});

/// The fixed names of the files this step uploads: a JPEG, a PNG and a JPEG stored sideways.
const FILES: [&str; 3] = [
    "selftest-files-formats.jpg",
    "selftest-files-formats.png",
    "selftest-files-formats-sideways.jpg",
];

const NAMES: crate::clean::Names<'static> = crate::clean::Names {
    files: &FILES,
    ..crate::clean::Names::NONE
};

/// The type the bytes are and the size of the picture they hold, as the answer's type said it.
fn picture(got: &Response) -> (String, &'static str, (u32, u32)) {
    let kind = sniff(&got.bytes).map_or("none", |s| s.content_type);
    let size = codecs::decode(&got.bytes, kind).map_or((0, 0), |p| (p.width, p.height));
    (got.header("content-type").to_string(), kind, size)
}

async fn accepting(t: &Target, admin: Option<&str>, path: &str, accept: &str) -> Response {
    t.call(Request::new("GET", path).token(admin).header("accept", accept))
        .await
}

/// Every check on the uploaded files, in the order of [`FILES`].
async fn formats(t: &Target, admin: Option<&str>, [id, png, sideways]: [i64; 3]) -> Vec<String> {
    let mut fails = vec![];
    let path = format!("/assets/{id}?width=320&format=webp");
    let first = get(t, admin, &path).await;
    let webp = ("image/webp".to_string(), "image/webp", (320, 200));
    if first.status != 200 || picture(&first) != webp || first.header("x-headla-transform") != "applied" {
        fails.push(format!("a WebP 320 across of a JPEG answered {} {:?}", first.status, picture(&first)));
    }
    let second = get(t, admin, &path).await;
    if second.bytes != first.bytes || second.header("etag") != first.header("etag") {
        fails.push("the second WebP request did not come back as the kept copy".into());
    }
    let auto = format!("/assets/{png}?width=4&format=auto");
    let browser = accepting(t, admin, &auto, "image/avif,image/webp,*/*;q=0.8").await;
    let other = accepting(t, admin, &auto, "image/*,*/*").await;
    let (b, o) = (picture(&browser), picture(&other));
    if b.1 != "image/webp" || o.1 != "image/png" || b.2 != (4, 2) || o.2 != (4, 2) {
        fails.push(format!("format=auto answered {b:?} to a browser that takes WebP and {o:?} to one that does not"));
    }
    if !browser.header("vary").contains("Accept") || browser.header("etag") == other.header("etag") {
        fails.push(format!("format=auto answered Vary {:?} and the same tag for both", browser.header("vary")));
    }
    let same = accepting(t, admin, &format!("/assets/{id}?format=auto"), "image/webp").await;
    if same.bytes != HALVES_JPEG {
        fails.push(format!("format=auto alone answered {:?}, not the bytes of the JPEG", picture(&same)));
    }
    let upright = picture(&get(t, admin, &format!("/assets/{sideways}?width=32")).await);
    if (upright.1, upright.2) != ("image/jpeg", (32, 20)) {
        fails.push(format!("a photo stored sideways answered {upright:?}, not upright at 32 by 20"));
    }
    let bad = get(t, admin, &format!("/assets/{id}?format=gif")).await;
    if bad.status != 400 {
        fails.push(format!("format=gif answered {}", bad.status));
    }
    fails
}

async fn check(t: &Target, r: &mut Report) {
    let admin = t.admin().await;
    let token = admin.as_deref().unwrap_or_default();
    let checks = async {
        let bytes = [HALVES_JPEG.to_vec(), striped(), SIDEWAYS_JPEG.to_vec()];
        let mut ids = [0; 3];
        for ((id, name), bytes) in ids.iter_mut().zip(FILES).zip(&bytes) {
            match upload(t, admin.as_deref(), name, bytes).await.data()["id"].as_i64() {
                Some(made) => *id = made,
                None => return vec![format!("the upload of {name} failed")],
            }
        }
        formats(t, admin.as_deref(), ids).await
    };
    let fails = crate::clean::around(t, token, NAMES, checks).await;
    r.record_fails("files-formats", &fails, "a JPEG came back as a WebP 320 pixels across, the second time as the kept copy with the same tag; format=auto of a PNG answered WebP to a browser that takes it and PNG to one that does not, with Vary: Accept and a tag of each; format=auto alone sent the original bytes of a JPEG; a photo stored sideways came back upright; format=gif was refused with 400; the files of the step were removed");
}
