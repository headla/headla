//! The session timeouts of the project settings, kept for a few seconds so that checking a
//! session on every request does not read the settings every time. A change of the settings
//! reaches every request within `KEEP`.

use headla_core::SessionSettings;
use headla_db::SettingsRepository;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a read of the settings is reused.
const KEEP: Duration = Duration::from_secs(10);

pub(super) struct Timeouts {
    settings: Arc<dyn SettingsRepository>,
    last: Mutex<Option<(Instant, SessionSettings)>>,
}

impl Timeouts {
    pub(super) fn new(settings: Arc<dyn SettingsRepository>) -> Timeouts {
        Timeouts {
            settings,
            last: Mutex::new(None),
        }
    }

    /// The timeouts now. When the settings cannot be read the last known ones (or the
    /// defaults) are used, never "no timeout".
    pub(super) async fn get(&self) -> SessionSettings {
        let known = self.last.lock().ok().and_then(|l| *l);
        if let Some((_, s)) = known.filter(|(at, _)| at.elapsed() < KEEP) {
            return s;
        }
        match self.settings.get().await {
            Ok(all) => {
                if let Ok(mut l) = self.last.lock() {
                    *l = Some((Instant::now(), all.session));
                }
                all.session
            }
            Err(e) => {
                tracing::warn!(error = %e, "could not read the session timeouts");
                known.map_or_else(SessionSettings::default, |(_, s)| s)
            }
        }
    }
}
