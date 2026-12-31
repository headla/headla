//! What a job is: a typed struct with a stable name and a version, stored as a
//! JSON envelope; the error a handler returns; what a handler may know about
//! the run it is in.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A background job. Implement it for a struct whose fields are the payload.
///
/// ```ignore
/// #[derive(Serialize, Deserialize)]
/// struct SendWebhook { url: String }
/// impl Job for SendWebhook { const NAME: &'static str = "webhook.send"; }
/// ```
pub trait Job: Serialize + DeserializeOwned + Send + Sync + 'static {
    /// The stable name. It is stored with every queued job, so never rename it.
    const NAME: &'static str;
    /// The version of the payload. Raise it when the struct changes in a way an
    /// old payload can no longer be read as (a worker never runs a version newer
    /// than its own; it leaves that job for a newer worker).
    const VERSION: u32 = 1;
    /// How many times a job runs in all (the first run and the retries) before it
    /// goes to the failed list.
    const MAX_ATTEMPTS: u32 = 5;
}

/// A job as it is stored: its name, its version and its payload as JSON.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub name: String,
    pub version: u32,
    pub payload: Value,
}

/// Why a handler did not finish.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JobError {
    /// A problem that may pass (a service that is down): run again after a wait,
    /// until the attempts are used up.
    #[error("{0}")]
    Retry(String),
    /// A problem that will not pass (a payload that makes no sense): no retry,
    /// the job goes to the failed list at once.
    #[error("{0}")]
    Fatal(String),
}

impl JobError {
    pub fn retry(why: impl std::fmt::Display) -> JobError {
        JobError::Retry(why.to_string())
    }

    pub fn fatal(why: impl std::fmt::Display) -> JobError {
        JobError::Fatal(why.to_string())
    }
}

/// What a handler may know about the run it is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobContext {
    /// The job's id (as in the Jobs page).
    pub id: String,
    /// Which run this is, from 1.
    pub attempt: u32,
    /// How many runs the job gets in all.
    pub max_attempts: u32,
    /// The worker running it.
    pub worker: String,
}

impl Envelope {
    /// The envelope of `job`.
    pub fn of<J: Job>(job: &J) -> Result<Envelope, JobError> {
        let payload = serde_json::to_value(job)
            .map_err(|e| JobError::fatal(format!("job {} can't be written: {e}", J::NAME)))?;
        Ok(Envelope {
            name: J::NAME.into(),
            version: J::VERSION,
            payload,
        })
    }

    /// Read the payload as a `J`. A newer version than this build knows is a
    /// retryable problem (a newer worker will run it); a payload that does not fit is fatal.
    pub fn decode<J: Job>(&self) -> Result<J, JobError> {
        if self.name != J::NAME {
            return Err(JobError::fatal(format!(
                "job {} was given to the handler of {}",
                self.name,
                J::NAME
            )));
        }
        if self.version > J::VERSION {
            return Err(JobError::retry(format!(
                "job {} has version {}; this worker knows up to {}",
                self.name,
                self.version,
                J::VERSION
            )));
        }
        serde_json::from_value(self.payload.clone()).map_err(|e| {
            JobError::fatal(format!(
                "job {} version {} can't be read: {e}",
                self.name, self.version
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(crate) struct Greet {
        pub who: String,
        #[serde(default)]
        pub loud: bool,
    }
    impl Job for Greet {
        const NAME: &'static str = "test.greet";
        const VERSION: u32 = 2;
    }

    #[test]
    fn a_job_is_written_with_its_name_and_version() {
        let e = Envelope::of(&Greet {
            who: "Ann".into(),
            loud: true,
        });
        let e = e.unwrap_or_else(|_| Envelope {
            name: String::new(),
            version: 0,
            payload: Value::Null,
        });
        assert_eq!((e.name.as_str(), e.version), ("test.greet", 2));
        assert_eq!(e.payload, serde_json::json!({"who": "Ann", "loud": true}));
    }

    #[test]
    fn an_envelope_survives_json_and_decodes_to_the_same_job() {
        let job = Greet {
            who: "Bo".into(),
            loud: false,
        };
        let text = Envelope::of(&job)
            .and_then(|e| serde_json::to_string(&e).map_err(JobError::fatal))
            .unwrap_or_default();
        let back: Envelope = serde_json::from_str(&text).unwrap_or(Envelope {
            name: String::new(),
            version: 0,
            payload: Value::Null,
        });
        assert_eq!(back.decode::<Greet>(), Ok(job));
    }

    #[test]
    fn an_older_version_is_read_with_the_defaults_of_the_new_fields() {
        let old = Envelope {
            name: "test.greet".into(),
            version: 1,
            payload: serde_json::json!({"who": "Cy"}),
        };
        assert_eq!(
            old.decode::<Greet>(),
            Ok(Greet {
                who: "Cy".into(),
                loud: false
            })
        );
    }

    #[test]
    fn a_newer_version_waits_for_a_newer_worker_and_a_bad_payload_is_fatal() {
        let mut e = Envelope {
            name: "test.greet".into(),
            version: 3,
            payload: serde_json::json!({"who": "Di"}),
        };
        assert!(matches!(e.decode::<Greet>(), Err(JobError::Retry(_))));
        e.version = 2;
        e.payload = serde_json::json!({"who": 5});
        assert!(matches!(e.decode::<Greet>(), Err(JobError::Fatal(_))));
        e.name = "other".into();
        assert!(matches!(e.decode::<Greet>(), Err(JobError::Fatal(_))));
    }
}
