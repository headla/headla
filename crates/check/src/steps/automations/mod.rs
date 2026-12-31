//! Self-test steps of the automations domain: webhooks. The API step makes a webhook, changes an item and checks what a local receiver
//! gets (signed, and tried again when it fails); the browser step makes one on the Webhooks page, sends a test and deletes it.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_automations.rs"));
