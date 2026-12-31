//! Tests of the marker of a project beside its files (issue #1863), without a database. The closest tests, those of the sweep in
//! `crates/server/tests/files.rs`, run one project on one store; these need two projects on one store, and a store that changes meanwhile.

use super::*;
use crate::files::storage::{Kept, Memory};
use crate::files::tests::uploads_allowed;
use crate::files::Upload;
use crate::testing::{services, FakeSettings, Log};
use async_trait::async_trait;
use headla_core::files::Limits;
use headla_jobs::{Envelope, JobContext, JobError, Registry};
use std::time::Duration;

const STRAY: &str = "0190a5b2-7c3d-7e4f-8a9b-0c1d2e3f4a5b";

/// A project of its own on `store`, and what its activity list says.
fn project(store: &Arc<dyn Storage>) -> (Owner, Arc<FakeSettings>, Log) {
    let log = Log::default();
    let settings = Arc::new(FakeSettings::new(log.clone()));
    (Owner::new(store.clone(), settings.clone()), settings, log)
}

async fn marker(store: &Arc<dyn Storage>) -> Option<String> {
    let bytes = store.get(MARKER, u64::MAX).await.unwrap();
    bytes.map(|b| String::from_utf8(b).unwrap())
}

#[tokio::test]
async fn the_first_project_gets_the_place_and_another_only_takes_it_over_by_command() {
    // The second store holds a file from before the marker was known.
    for old in [None, Some(STRAY)] {
        let store: Arc<dyn Storage> = Arc::new(Memory::default());
        if let Some(key) = old {
            store.put(key, b"old".to_vec()).await.unwrap();
        }
        let ((first, one, _), (second, two, log)) = (project(&store), project(&store));
        let (one, two) = (
            one.project_id().await.unwrap(),
            two.project_id().await.unwrap(),
        );
        assert_eq!(first.claim().await, Ok(Found::Own));
        assert_eq!(marker(&store).await, Some(one.clone()));
        assert_eq!(first.claim().await, Ok(Found::Own), "the next start");
        assert_eq!(second.claim().await, Ok(Found::Other(one.clone())));
        assert_eq!(marker(&store).await, Some(one.clone()), "it is not touched");
        assert!(log.lock().unwrap().is_empty());

        assert_eq!(second.take_over().await, Ok(Found::Other(one.clone())));
        assert_eq!(marker(&store).await, Some(two.clone()));
        assert_eq!(second.take_over().await, Ok(Found::Own));
        let entries = log.lock().unwrap().clone();
        assert_eq!(entries.len(), 1, "nothing to take over the second time");
        assert_eq!(entries[0].before, Some(json!({"files_of_project": one})));
        assert_eq!(entries[0].after, Some(json!({"files_of_project": two})));
        assert_eq!(first.claim().await, Ok(Found::Other(two)));
        assert_eq!(
            store.get(STRAY, u64::MAX).await.unwrap().is_some(),
            old.is_some()
        );
    }
}

#[tokio::test]
async fn a_marker_that_holds_no_id_is_somebody_elses_and_white_space_around_an_id_does_no_harm() {
    let store: Arc<dyn Storage> = Arc::new(Memory::default());
    let (owner, settings, _) = project(&store);
    let own = settings.project_id().await.unwrap();
    for wrong in ["", "mine", &format!("{own}x")] {
        store.put(MARKER, wrong.into()).await.unwrap();
        let found = owner.claim().await;
        assert_eq!(found, Ok(Found::Other(UNREADABLE.into())), "{wrong:?}");
        assert!(owner.check().await.is_err());
    }
    let edited = format!("{}\n", own.to_uppercase());
    store.put(MARKER, edited.into()).await.unwrap();
    assert_eq!(owner.claim().await, Ok(Found::Own));
    assert_eq!(owner.check().await, Ok(()));
}

#[tokio::test]
async fn a_new_id_makes_the_copy_a_project_of_its_own() {
    let store: Arc<dyn Storage> = Arc::new(Memory::default());
    let (owner, settings, log) = project(&store);
    owner.claim().await.unwrap();
    let (before, after) = new_id(settings.as_ref()).await.unwrap();
    assert_ne!(before, after);
    assert_eq!(settings.project_id().await, Ok(after.clone()));
    assert_eq!(owner.claim().await, Ok(Found::Other(before.clone())));
    let entries = log.lock().unwrap().clone();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].before, Some(json!({"project_id": before})));
    assert_eq!(entries[0].after, Some(json!({"project_id": after})));
}

/// What a worker is told by the job `files.sweep` on `store`, claimed when `claimed` says so.
async fn job_on(store: Arc<dyn Storage>, claimed: bool) -> Result<(), JobError> {
    let (s, _) = services(uploads_allowed());
    let s = Arc::new(s.with_files(store, Limits::default()));
    if claimed {
        s.files.owner().claim().await.unwrap();
    }
    let ctx = JobContext {
        id: "1".into(),
        attempt: 1,
        max_attempts: 3,
        worker: "w".into(),
    };
    let sweep = Envelope::of(&crate::files::sweep::SweepFiles).unwrap();
    let registry = crate::files::sweep::register(&s, Registry::new());
    registry.dispatch(sweep, ctx).await
}

#[tokio::test]
async fn the_job_fails_at_once_without_the_marker_and_is_tried_again_when_the_store_fails() {
    assert_eq!(job_on(Arc::new(Memory::default()), true).await, Ok(()));
    let unclaimed = job_on(Arc::new(Memory::default()), false).await;
    assert!(
        matches!(&unclaimed, Err(JobError::Fatal(why)) if why.contains(MARKER)),
        "{unclaimed:?}"
    );
    // The folder of this store is a file: the test program.
    let broken = crate::files::local::LocalDisk::new(std::env::current_exe().unwrap());
    let failed = job_on(Arc::new(broken), false).await;
    assert!(matches!(failed, Err(JobError::Retry(_))), "{failed:?}");
}

/// A store where something happens at one moment.
enum Moment {
    /// The marker becomes this one (None: it goes) when the keys were listed.
    Listed(Option<&'static str>),
    /// Another project writes its marker just before this one does.
    Claimed(&'static str),
    /// What is written is lost.
    Lost,
    /// A file cannot be forgotten, and the marker becomes this one.
    Forgotten(&'static str),
}

struct Meddled(Memory, Moment);

#[async_trait]
impl Storage for Meddled {
    async fn put(&self, key: &str, bytes: Vec<u8>) -> ApiResult<()> {
        self.0.put(key, bytes).await
    }
    async fn put_new(&self, key: &str, bytes: Vec<u8>) -> ApiResult<bool> {
        match self.1 {
            Moment::Lost => return Ok(true),
            Moment::Claimed(other) => self.0.put(key, other.into()).await?,
            Moment::Listed(_) | Moment::Forgotten(_) => {}
        }
        self.0.put_new(key, bytes).await
    }
    async fn get(&self, key: &str, most: u64) -> ApiResult<Option<Vec<u8>>> {
        self.0.get(key, most).await
    }
    async fn size(&self, key: &str) -> ApiResult<Option<u64>> {
        self.0.size(key).await
    }
    async fn read_range(&self, key: &str, start: u64, len: u64) -> ApiResult<Option<Vec<u8>>> {
        self.0.read_range(key, start, len).await
    }
    async fn forget(&self, key: &str) -> ApiResult<()> {
        let own = self.0.get(MARKER, u64::MAX).await?;
        match self.1 {
            Moment::Forgotten(other) if own != Some(other.into()) => {
                self.0.put(MARKER, other.into()).await?;
                Err(ApiError::internal("not forgotten"))
            }
            _ => self.0.forget(key).await,
        }
    }
    async fn keys(&self) -> ApiResult<Vec<Kept>> {
        let kept = self.0.keys().await;
        match self.1 {
            Moment::Listed(Some(other)) => self.0.put(MARKER, other.into()).await?,
            Moment::Listed(None) => self.0.forget(MARKER).await?,
            _ => {}
        }
        kept
    }
}

const OTHER: &str = "11111111-2222-4333-8444-555555555555";

#[tokio::test]
async fn a_project_that_loses_the_race_for_a_place_or_whose_marker_is_lost_does_not_own_it() {
    let store: Arc<dyn Storage> = Arc::new(Meddled(Memory::default(), Moment::Claimed(OTHER)));
    let (owner, ..) = project(&store);
    assert_eq!(owner.claim().await, Ok(Found::Other(OTHER.into())));
    let store: Arc<dyn Storage> = Arc::new(Meddled(Memory::default(), Moment::Lost));
    let (owner, ..) = project(&store);
    assert!(owner.claim().await.is_err());
}

#[tokio::test]
async fn a_sweep_removes_nothing_without_the_marker_of_its_project() {
    // Changed before the sweep.
    for (now, reason) in [(None, "is missing"), (Some(OTHER), OTHER)] {
        let store: Arc<dyn Storage> = Arc::new(Memory::default());
        let (s, _) = services(uploads_allowed());
        let s = s.with_files(store.clone(), Limits::default());
        s.files.owner().claim().await.unwrap();
        store.forget(MARKER).await.unwrap();
        if let Some(other) = now {
            store.put(MARKER, other.into()).await.unwrap();
        }
        // With nothing to remove it is told too, so the operator hears of it.
        assert!(s.files.sweep(Duration::ZERO).await.is_err());
        store.put(STRAY, b"x".to_vec()).await.unwrap();
        let why = s.files.sweep(Duration::ZERO).await.unwrap_err();
        assert!(matches!(why, ApiError::Conflict(_)), "{why:?}");
        assert!(why.to_string().contains(reason), "{why}");
        assert!(store.get(STRAY, u64::MAX).await.unwrap().is_some());
        s.files.owner().take_over().await.unwrap();
        assert_eq!(s.files.sweep(Duration::ZERO).await, Ok(1));
    }
    // Changed while the sweep runs.
    for now in [
        Moment::Listed(None),
        Moment::Listed(Some(OTHER)),
        // Read again after each file that cannot be forgotten, so a store that is gone is not asked for every other file (issue #1985).
        Moment::Forgotten(OTHER),
    ] {
        let store: Arc<dyn Storage> = Arc::new(Meddled(Memory::default(), now));
        let (s, _) = services(uploads_allowed());
        let s = s.with_files(store.clone(), Limits::default());
        s.files.owner().claim().await.unwrap();
        for key in [STRAY, OTHER] {
            store.put(key, b"x".to_vec()).await.unwrap();
        }
        let why = s.files.sweep(Duration::ZERO).await.unwrap_err();
        assert!(matches!(why, ApiError::Conflict(_)), "{why:?}");
        for key in [STRAY, OTHER] {
            assert!(store.get(key, u64::MAX).await.unwrap().is_some());
        }
    }
}

/// The store did not answer at the start, so nothing was claimed there. The first file claims the place: without the marker another project
/// could take it later, and its sweep would remove that file.
#[tokio::test]
async fn a_file_is_kept_only_in_a_place_that_is_claimed_for_its_project() {
    let upload = async |s: &crate::Services| {
        let up = Upload {
            filename: "a.txt".into(),
            bytes: b"words".to_vec(),
            ..Upload::default()
        };
        let ada = Caller::system(Some("ada".into()));
        s.files.upload(up, &ada).await
    };
    let store: Arc<dyn Storage> = Arc::new(Memory::default());
    let (s, fakes) = services(uploads_allowed());
    let s = s.with_files(store.clone(), Limits::default());
    upload(&s).await.unwrap();
    assert_eq!(s.files.owner().check().await, Ok(()));
    assert_eq!(fakes.items.rows.lock().unwrap().len(), 1);

    let (second, fakes) = services(uploads_allowed());
    let second = second.with_files(store.clone(), Limits::default());
    let kept = store.keys().await.unwrap().len();
    assert!(upload(&second).await.is_err());
    assert_eq!(store.keys().await.unwrap().len(), kept);
    assert!(fakes.items.rows.lock().unwrap().is_empty(), "no item");
    // Once the place is this project's, the same process keeps files there.
    second.files.owner().take_over().await.unwrap();
    upload(&second).await.unwrap();
}
