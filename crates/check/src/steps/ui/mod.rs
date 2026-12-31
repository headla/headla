//! Self-test steps of the ui domain: The admin's shell and components: layout, header, icons, tooltips, popovers, the sweeps for accessibility and the gallery.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_ui.rs"));
