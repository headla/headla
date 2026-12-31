//! Issue #288: a file removed as an item (by a cascade, or by SQL) loses its bytes at the sweep. A picture is uploaded and resized, its item is
//! removed by the item service, because `/items/files` answers nobody (issue #1378, checked here too), and the sweep the nightly job `files.sweep` runs forgets its bytes and its copy; a second sweep finds nothing left, and a file that
//! is still there is still served. The closest step, `files` (`api.rs`), runs over HTTP only and cannot start the sweep, which needs the server in
//! this process, so this is a step of its own.

use super::api::{get, picture, upload};
use crate::report::Report;
use crate::target::{Request, Target};
use headla::libs::core::{files::COLLECTION, Caller};
use headla::Started;
use serde_json::Value;
use std::time::Duration;

crate::steps::auto_step!(local "files-sweep", 536, |c, r| {
    if let Some(local) = c.target.local() {
        check(c.target, local, r).await;
    }
});

/// A picture uploaded by `admin`: its id.
async fn uploaded(t: &Target, admin: Option<&str>, name: &str) -> Option<i64> {
    upload(t, admin, name, &picture()).await.data()["id"].as_i64()
}

async fn remove(t: &Target, admin: Option<&str>, path: &str) -> u16 {
    let req = Request::new("DELETE", path).token(admin).body(Value::Null);
    t.call(req).await.status
}

/// The storage key of file `id`, read as the system.
async fn key_of(local: &Started, id: i64) -> Option<String> {
    let item = local.services.files.get(id, &Caller::system(None)).await.ok()?;
    item["storage"].as_str().map(str::to_string)
}

/// How many keys the store holds for the file under `key`: its bytes and its copies (`key.` and the transform).
async fn held(local: &Started, key: &str) -> Result<(bool, usize), String> {
    let kept = local.services.files.storage().keys().await.map_err(|e| format!("{e:?}"))?;
    let dotted = format!("{key}.");
    let copies = kept.iter().filter(|k| k.key.starts_with(&dotted)).count();
    Ok((kept.iter().any(|k| k.key == key), copies))
}

/// The sweep: the removed file goes, nothing else, and nothing is left for a second one.
async fn swept(t: &Target, local: &Started, admin: Option<&str>, (gone, kept): (i64, i64)) -> Vec<String> {
    let mut fails = vec![];
    get(t, admin, &format!("/assets/{gone}?width=4")).await;
    let Some(key) = key_of(local, gone).await else {
        return vec![format!("file {gone} has no storage key")];
    };
    match held(local, &key).await {
        Ok((true, copies)) if copies >= 1 => {}
        other => fails.push(format!("before the sweep the store held (bytes, copies) {other:?} of the file, wanted its bytes and a copy")),
    }
    let refused = remove(t, admin, &format!("/items/files/{gone}")).await;
    if refused != 404 {
        fails.push(format!("/items/files answered {refused}, wanted 404"));
    }
    let sys = Caller::system(None);
    if let Err(e) = local.services.items.delete(COLLECTION, gone.into(), &sys).await {
        fails.push(format!("removing the item failed: {e:?}"));
    }
    let files = &local.services.files;
    match (files.sweep(Duration::ZERO).await, files.sweep(Duration::ZERO).await) {
        (Ok(first), Ok(0)) if first >= 1 => {}
        other => fails.push(format!("the sweeps forgot {other:?}, wanted at least 1 and then 0")),
    }
    match held(local, &key).await {
        Ok((false, 0)) => {}
        other => fails.push(format!("after the sweep the store held (bytes, copies) {other:?} of the removed file, wanted none")),
    }
    let left = get(t, admin, &format!("/assets/{kept}")).await;
    if left.status != 200 || left.bytes != picture() {
        fails.push(format!("the file that is still there answered {}", left.status));
    }
    fails
}

async fn check(t: &Target, local: &Started, r: &mut Report) {
    let admin = t.admin().await;
    let admin = admin.as_deref();
    let ids = (
        uploaded(t, admin, "swept.png").await,
        uploaded(t, admin, "kept.png").await,
    );
    let fails = match ids {
        (Some(gone), Some(kept)) => {
            let fails = swept(t, local, admin, (gone, kept)).await;
            remove(t, admin, &format!("/files/{kept}")).await;
            fails
        }
        other => vec![format!("the uploads answered {other:?}")],
    };
    r.record_fails("files-sweep", &fails, "/items/files answered 404; a file removed as an item lost its bytes and its copy at the sweep; a second sweep found nothing; the other file was still served");
}
