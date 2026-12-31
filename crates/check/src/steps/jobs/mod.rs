//! Self-test steps of the jobs domain: Background jobs: the queue on two instances, and the Jobs page.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_jobs.rs"));
