//! Recovery codes kept for the sign-in page (#889): turning two-factor sign-in on answers the codes once, and when renewing the
//! session failed, the admin signs out. The codes are kept in memory only (never in the browser's storage) so the sign-in page
//! can show them until the person says they saved them or signs in.

use super::AppState;
use dioxus::prelude::*;

impl AppState {
    /// Keep `codes` for the sign-in page.
    pub fn keep_codes(self, codes: Vec<String>) {
        let mut kept = self.kept_codes;
        kept.set(codes);
    }

    /// The recovery codes kept for the sign-in page; none most of the time.
    pub fn kept_codes(self) -> Vec<String> {
        self.kept_codes.read().clone()
    }

    /// The person saved the codes, or signed in: forget them.
    pub fn forget_codes(self) {
        let mut kept = self.kept_codes;
        if !kept.peek().is_empty() {
            kept.set(vec![]);
        }
    }
}
