//! Self-test steps of the model domain: The data model editor: collections, fields and relations made from the admin.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_model.rs"));
