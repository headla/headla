//! Keep one enforcer per process and rebuild it only when the snapshot changes.

use crate::enforcer::Access;
use headla_core::*;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

/// The current enforcer, keyed by the SHA-256 of the snapshot it was built from.
#[derive(Default)]
pub struct EnforcerSlot {
    slot: Mutex<Option<(String, Arc<Access>)>>,
}

impl std::fmt::Debug for EnforcerSlot {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnforcerSlot").finish_non_exhaustive()
    }
}

fn digest(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl EnforcerSlot {
    /// The enforcer for this snapshot JSON: the cached one if the snapshot is
    /// unchanged, else a new one.
    pub async fn get_or_build(&self, snapshot_json: &str) -> ApiResult<Arc<Access>> {
        let d = digest(snapshot_json);
        if let Some((key, a)) = self.slot.lock().ok().and_then(|g| g.clone()) {
            if key == d {
                return Ok(a);
            }
        }
        let snap: Snapshot =
            serde_json::from_str(snapshot_json).map_err(|e| ApiError::internal(e.to_string()))?;
        let access = Arc::new(Access::build(snap).await?);
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some((d, access.clone()));
        }
        Ok(access)
    }

    /// Forget the enforcer so the next request rebuilds it.
    pub fn reset(&self) {
        if let Ok(mut slot) = self.slot.lock() {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rebuilds_only_on_change() {
        let slot = EnforcerSlot::default();
        let empty =
            r#"{"collections":[],"roles":[],"grants":[],"row_policies":[],"user_roles":[]}"#;
        let (Ok(a), Ok(b)) = (
            slot.get_or_build(empty).await,
            slot.get_or_build(empty).await,
        ) else {
            panic!("enforcer did not build");
        };
        assert!(Arc::ptr_eq(&a, &b));
        slot.reset();
        let c = slot.get_or_build(empty).await.ok();
        assert!(c.map(|c| !Arc::ptr_eq(&a, &c)).unwrap_or(false));
        assert!(slot.get_or_build("not json").await.is_err());
    }
}
