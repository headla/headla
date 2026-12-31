//! The `s3` driver: the bytes in a bucket of an S3-compatible store (S3, MinIO, R2), so several servers share them. The endpoint, the
//! bucket and the two keys are required; the region is `us-east-1` and the prefix of the objects `headla/` when they are not set. A plain `http://` endpoint on another machine is
//! refused unless `HEADLA_ALLOW_PLAINTEXT` names `files` or its host (docs/connections.md).

use super::{secret, variable, Built, DriverKind, Given, Values, Variable};
use crate::files::s3::{prefix_of, S3Settings, S3};
use headla_core::transport::plain_http_check;
use std::sync::Arc;

headla_core::registry_entry! {
    /// The S3-compatible driver.
    S3Driver: "s3", order 20
}

/// The variables of the driver.
pub const ENDPOINT: &str = "HEADLA_FILES_S3_ENDPOINT";
pub const BUCKET: &str = "HEADLA_FILES_S3_BUCKET";
pub const PREFIX: &str = "HEADLA_FILES_S3_PREFIX";
pub const REGION: &str = "HEADLA_FILES_S3_REGION";
pub const ACCESS_KEY: &str = "HEADLA_FILES_S3_ACCESS_KEY";
pub const SECRET_KEY: &str = "HEADLA_FILES_S3_SECRET_KEY";

/// The region when none is named (what MinIO answers to).
const DEFAULT_REGION: &str = "us-east-1";

/// The prefix when none is named.
const DEFAULT_PREFIX: &str = "headla/";

const VARIABLES: &[Variable] = &[
    variable(ENDPOINT, "The address of the store: `https://s3.eu-central-1.amazonaws.com`, `https://<account>.r2.cloudflarestorage.com`, `http://127.0.0.1:9000`"),
    variable(BUCKET, "The bucket the files are kept in"),
    variable(PREFIX, "What the name of every object starts with (default `headla/`); projects that share a bucket each need their own"),
    variable(REGION, "The region of the bucket (default `us-east-1`; `auto` for R2)"),
    secret(ACCESS_KEY, "The access key id"),
    secret(SECRET_KEY, "The secret access key (never printed)"),
];

impl DriverKind for S3Driver {
    fn about(&self) -> &'static str {
        "A bucket of an S3-compatible store (S3, MinIO, R2), addressed by host for S3 and by path for any other store or a bucket with a dot in its name; every request is signed with AWS Signature Version 4."
    }

    fn variables(&self) -> &'static [Variable] {
        VARIABLES
    }

    fn build(&self, values: &Values, given: &Given) -> Result<Built, String> {
        let need = |name: &str| {
            values
                .get(name)
                .cloned()
                .ok_or_else(|| format!("HEADLA_FILES_DRIVER is s3, but {name} is not set"))
        };
        let prefix = values.get(PREFIX).map_or(DEFAULT_PREFIX, String::as_str);
        let settings = S3Settings {
            endpoint: need(ENDPOINT)?,
            bucket: need(BUCKET)?,
            prefix: prefix_of(prefix).map_err(|why| format!("{PREFIX}: {why}"))?,
            region: values.get(REGION).map_or(DEFAULT_REGION.into(), String::clone),
            access_key: need(ACCESS_KEY)?,
            secret_key: need(SECRET_KEY)?,
            max_bytes: given.limits.max_bytes,
        };
        let warning = plain_http_check(
            &settings.endpoint,
            &given.allowed,
            (ENDPOINT, "files"),
            "the files and the signed requests travel unencrypted",
        )?;
        let storage = S3::new(&settings).map_err(|why| format!("{ENDPOINT}: {why}"))?;
        Ok(Built {
            storage: Arc::new(storage),
            warning,
            own_place: "another bucket in HEADLA_FILES_S3_BUCKET, or another prefix in HEADLA_FILES_S3_PREFIX",
        })
    }
}
