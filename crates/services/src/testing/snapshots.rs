//! Fake snapshot repository: the project as the test set it up.

use super::locked;
use async_trait::async_trait;
use headla_core::*;
use headla_db::SnapshotRepository;
use std::sync::Mutex;

pub struct FakeSnapshots {
    pub snap: Mutex<Snapshot>,
    /// What the project is changed to right after the next read, as by another request.
    pub later: Mutex<Option<Snapshot>>,
    /// How many more reads there are before `later` comes.
    pub reads_before_later: Mutex<usize>,
    /// The project that one read answers instead, after how many others: as a cache that another request gave an old one just before.
    pub stale: Mutex<Option<(usize, Snapshot)>>,
    /// The next reads that fail, as when the database is away for a moment: how many still work first, and how many fail then.
    pub failing: Mutex<(usize, usize)>,
    /// What they answer.
    pub fails_with: Mutex<ApiError>,
}

impl FakeSnapshots {
    pub fn new(snap: Snapshot) -> Self {
        FakeSnapshots {
            snap: Mutex::new(snap),
            later: Mutex::default(),
            reads_before_later: Mutex::default(),
            stale: Mutex::default(),
            failing: Mutex::default(),
            fails_with: Mutex::new(ApiError::internal("the data model cannot be read")),
        }
    }
}

#[async_trait]
impl SnapshotRepository for FakeSnapshots {
    async fn load(&self) -> ApiResult<Snapshot> {
        let mut failing = locked(&self.failing)?;
        match &mut *failing {
            (0, 0) => {}
            (0, fail) => {
                *fail -= 1;
                return Err(locked(&self.fails_with)?.clone());
            }
            (work, _) => *work -= 1,
        }
        let mut stale = locked(&self.stale)?;
        match stale.as_mut() {
            Some((0, _)) => return Ok(stale.take().map(|(_, old)| old).unwrap_or_default()),
            Some((others, _)) => *others -= 1,
            None => {}
        }
        let mut now = locked(&self.snap)?;
        let read = now.clone();
        let mut left = locked(&self.reads_before_later)?;
        if *left > 0 {
            *left -= 1;
        } else if let Some(later) = locked(&self.later)?.take() {
            *now = later;
        }
        Ok(read)
    }
}
