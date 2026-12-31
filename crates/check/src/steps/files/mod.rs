//! Self-test steps of the files domain: the media library over the API (upload, use in an item, resized copies, permissions).
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_files.rs"));
