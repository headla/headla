//! Issue #964: a video uploaded to Headla plays and seeks in a real browser from `/assets/{id}`. The closest step, `files-ranges`
//! (`ranges.rs`), only calls the API; whether a browser plays what it is sent (its type, `inline`, the headers that keep a file from
//! running script, the parts it asks for to seek) shows only in a browser, so this step opens one of its own.
//!
//! `clip.webm` is 3 seconds of VP8 at 64 by 48 pixels and 10 frames a second (a bar moving left to right, a key frame every second),
//! made from 30 JPEG frames by the ffmpeg build that ships with the test browser's tools. WebM is used because every Chromium build plays
//! VP8; MP4 is checked over the API in `files-ranges`.

use crate::driver::Admin;
use crate::report::Report;
use crate::target::{Request, Target};
use chromiumoxide::cdp::browser_protocol::network::{Headers, SetExtraHttpHeadersParams};

crate::steps::auto_step!("files-plays", 538, |c, r| {
    check(c.target, c.base, r).await;
});

/// The fixed name of the file this step uploads.
const NAME: &str = "selftest-files-plays.webm";

const NAMES: crate::clean::Names<'static> = crate::clean::Names {
    files: &[NAME],
    ..crate::clean::Names::NONE
};

/// The video the step uploads.
const CLIP: &[u8] = include_bytes!("clip.webm");

/// The video of the page the browser made for the file: ready, and how long it is.
const LOADED: &str = "(()=>{const v=document.querySelector('video');return !!v&&!v.error&&v.readyState>=1&&v.duration>2.5&&v.duration<3.5})()";

/// Starts the video once (muted, so no gesture is needed) and is true when it has played for a while.
const PLAYED: &str = "(()=>{const v=document.querySelector('video');if(!v.dataset.started){v.dataset.started='1';v.muted=true;v.play()}return !v.error&&v.currentTime>0.4})()";

/// Seeks to 2 s once and is true when the browser is there and has a picture of it.
const SOUGHT: &str = "(()=>{const v=document.querySelector('video');if(!v.dataset.sought){v.dataset.sought='1';v.pause();v.currentTime=2}return !v.error&&!v.seeking&&v.currentTime>=1.9&&v.readyState>=2})()";

/// What the video of the page says about itself, for a report of a fault.
const STATE: &str = "(()=>{const v=document.querySelector('video');return v?`ready ${v.readyState}, network ${v.networkState}, error ${v.error&&v.error.code}, time ${v.currentTime}, duration ${v.duration}`:'none on the page'})()";

/// Opens file `id` in a browser that sends `token`, as a person would open its address, and plays and seeks the video.
async fn plays(base: &str, token: &str, id: i64) -> Result<(), String> {
    let a = Admin::open_sized(base, 1440, 900, false).await?;
    let bearer = serde_json::json!({ "Authorization": format!("Bearer {token}") });
    let headers = SetExtraHttpHeadersParams::new(Headers::new(bearer));
    let result = async {
        a.page.execute(headers).await.map_err(|e| e.to_string())?;
        a.goto(&format!("/assets/{id}")).await?;
        a.wait_until("the video to load", LOADED).await?;
        a.wait_until("the video to play", PLAYED).await?;
        a.wait_until("the video to seek to 2 s", SOUGHT).await
    }
    .await;
    let result = match result {
        Err(e) => Err(format!("{e}; the video: {}", a.eval::<String>(STATE).await.unwrap_or_default())),
        done => done,
    };
    a.close().await;
    result
}

/// The video uploaded by `token`, read over the API and played in a browser: what went wrong.
async fn played(t: &Target, base: &str, token: &str) -> Vec<String> {
    let up = super::api::upload(t, Some(token), NAME, CLIP).await;
    let Some(id) = up.data()["id"].as_i64() else {
        return vec![format!("the upload of the video answered {} {}", up.status, up.text)];
    };
    let mut fails = vec![];
    let got = t.call(Request::new("GET", &format!("/assets/{id}")).token(Some(token))).await;
    let sent = (got.header("content-type"), got.header("content-disposition").split(';').next());
    if sent != ("video/webm", Some("inline")) {
        fails.push(format!("the video was sent as {sent:?}, wanted video/webm inline"));
    }
    if let Err(e) = plays(base, token, id).await {
        fails.push(format!("the browser did not play the video: {e}"));
    }
    fails
}

async fn check(t: &Target, base: &str, r: &mut Report) {
    let token = t.admin().await.unwrap_or_default();
    // What an earlier run left is removed before and after, so a killed run leaves nothing behind.
    let mut fails: Vec<String> = crate::clean::leftovers(t, &token, NAMES).await.err().into_iter().collect();
    fails.extend(played(t, base, &token).await);
    fails.extend(crate::clean::leftovers(t, &token, NAMES).await.err());
    r.record_fails("files-plays", &fails, "a WebM video was uploaded and sent as video/webm inline; a browser opened its address, played it and sought to 2 seconds; the file of the step was removed");
}
