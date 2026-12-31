//! The files at start (issues #3 and #290): the storage driver the settings name, built and checked before any connection is made, and
//! the limits of an upload. A driver that cannot be built (an unknown one, a missing setting, a plain `http://` store on another machine
//! nobody allowed) stops the start with a message that names the variable; nothing in it is a secret. Once the database is known, the start
//! claims the place of the files for this project, or stops when it holds those of another one (issue #1863).

use crate::{Config, StartError};
use headla_core::files::Limits;
use headla_core::transport::Allowed;
use headla_core::ApiError;
use headla_services::files::drivers::Given;
use headla_services::files::owner::{Found, Owner};
use headla_services::files::storage::Storage;
use std::sync::Arc;
use std::time::Duration;

/// How long the start waits for the store to say whose files it holds. The other servers of the project wait for this one meanwhile, and
/// one request to a store may take a minute (issue #1961).
const CLAIM_LIMIT: Duration = Duration::from_secs(5);

/// Where the bytes go and what may be uploaded, read from `cfg` and `HEADLA_FILES_*`.
#[derive(Clone)]
pub(crate) struct FilesPlan {
    pub storage: Arc<dyn Storage>,
    pub limits: Limits,
    /// What was accepted that is weaker than it should be.
    pub warning: Option<String>,
    /// How the operator names another place.
    pub own_place: &'static str,
}

/// Build the driver and read the limits.
pub(crate) fn plan(cfg: &Config, allowed: &Allowed) -> Result<FilesPlan, StartError> {
    let (max, types) = crate::config::files_vars();
    let limits = Limits::from_text(max.as_deref(), types.as_deref()).map_err(StartError::Files)?;
    let given = Given {
        allowed: allowed.clone(),
        limits: limits.clone(),
    };
    let built = cfg.files_storage.build(&given).map_err(StartError::Files)?;
    Ok(FilesPlan {
        storage: built.storage,
        limits,
        warning: built.warning,
        own_place: built.own_place,
    })
}

/// Claim the place of the files for this project; the files of another project there stop the start. A store that does not answer within
/// [`CLAIM_LIMIT`] does not: Headla serves everything but the files meanwhile. The first upload claims the place then, before its bytes are
/// kept, and the sweep, which asks again, removes nothing from a place that is not this project's.
pub(crate) async fn claim(owner: &Owner, own_place: &str) -> Result<(), StartError> {
    let claimed = tokio::time::timeout(CLAIM_LIMIT, owner.claim()).await;
    let claimed = claimed.unwrap_or_else(|_| {
        let seconds = CLAIM_LIMIT.as_secs();
        Err(ApiError::internal(format!(
            "it did not answer within {seconds} seconds"
        )))
    });
    match claimed {
        Ok(Found::Other(id)) => Err(StartError::Files(format!(
            "the files in this place belong to another project ({id}), and the nightly clean-up of this one would remove them. Give this \
             project a place of its own: {own_place}. If you moved the project here on purpose, run `headla files take-over` once: this \
             project then removes every file there that it does not know (docs/files.md)"
        ))),
        Ok(_) => Ok(()),
        Err(why) => {
            crate::output::warn(format_args!(
                "warning: could not see whose files the file store holds ({why}). The first file that is uploaded asks again. \
                 Until then the nightly clean-up removes nothing there."
            ));
            Ok(())
        }
    }
}
