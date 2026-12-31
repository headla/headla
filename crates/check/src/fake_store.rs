//! The self-test on S3-compatible storage (issue #290): with `HEADLA_FILES_DRIVER=s3` and no store named (`HEADLA_FILES_S3_ENDPOINT` not
//! set), each server of the run keeps its files in a fake store of the testkit on this machine, which checks the signature of every request
//! as a real store does. With a store named, or another driver, the settings are used as they are.

use headla::libs::core::Entry;
use headla::libs::services::files::drivers::s3::{
    self, ACCESS_KEY, BUCKET, ENDPOINT, REGION, SECRET_KEY,
};
use headla::Config;
use headla_testkit::s3_server::{self as fake, FakeS3};

/// `cfg`, pointed at a fake store of its own when it asks for S3 and names none.
pub(crate) async fn s3_when_asked(cfg: Config) -> Result<Config, String> {
    let chosen = &cfg.files_storage;
    if chosen.driver() != s3::ENTRY.id() || chosen.value(ENDPOINT).is_some() {
        return Ok(cfg);
    }
    let store = FakeS3::start().await?;
    let files_storage = chosen
        .clone()
        .with(ENDPOINT, store.base())
        .with(BUCKET, fake::BUCKET)
        .with(REGION, fake::REGION)
        .with(ACCESS_KEY, fake::ACCESS_KEY)
        .with(SECRET_KEY, fake::SECRET_KEY);
    eprintln!(
        "The files are kept in a fake S3-compatible store at {}.",
        store.base()
    );
    // The store serves the server it is given to until the run ends.
    std::mem::forget(store);
    Ok(Config {
        files_storage,
        ..cfg
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla::libs::services::files::choice::{StorageChoice, DRIVER};

    fn asking(driver: &str, endpoint: Option<&str>) -> Config {
        let endpoint = endpoint.map(str::to_string);
        let read = |name: &str| match name {
            DRIVER => Some(driver.to_string()),
            ENDPOINT => endpoint.clone(),
            _ => None,
        };
        Config {
            files_storage: StorageChoice::collect(read, read),
            ..Config::for_check(1, "fake-store", false).unwrap()
        }
    }

    #[tokio::test]
    async fn a_run_on_s3_with_no_store_named_gets_a_fake_store_that_keeps_and_returns_bytes() {
        let cfg = s3_when_asked(asking("s3", None)).await.unwrap();
        let endpoint = cfg.files_storage.value(ENDPOINT).unwrap_or_default();
        assert!(endpoint.starts_with("http://127.0.0.1:"), "{endpoint}");
        let store = cfg
            .files_storage
            .build(&Default::default())
            .unwrap()
            .storage;
        store.put("k1", b"picture".to_vec()).await.unwrap();
        assert_eq!(
            store.get("k1", u64::MAX).await.unwrap(),
            Some(b"picture".to_vec())
        );
        let named = s3_when_asked(asking("s3", Some("https://s3.example.com")))
            .await
            .unwrap();
        assert_eq!(
            named.files_storage.value(ENDPOINT),
            Some("https://s3.example.com")
        );
        let local = s3_when_asked(asking("local", None)).await.unwrap();
        assert_eq!(local.files_storage.value(ENDPOINT), None);
    }
}
