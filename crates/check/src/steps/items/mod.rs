//! Self-test steps of the items domain: Items: the core loop of the game (move, act, hud) and the data table.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_items.rs"));
