//! Self-test steps of the system domain: The server as a whole: the REST API, the problem documents, storage, the cache, the admin's pages and routes.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_system.rs"));
