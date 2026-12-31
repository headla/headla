//! Self-test steps of the settings domain: The settings: the appearance and the settings API.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_settings.rs"));
