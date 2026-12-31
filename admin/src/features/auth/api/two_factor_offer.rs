//! The setup's offer to require two-factor sign-in for administrators (issue #1513): what is still open, and the two writes that
//! answer it. The API has nothing of its own for it: the answer is a setting and the requirement is a switch of the role.

use crate::app::state::AppState;
use crate::features::access::api as roles;
use crate::features::settings::api as settings;
use crate::i18n::t;
use headla_wire::access::Role;
use headla_wire::settings::{Settings, SettingsChange};

/// The key of the built-in Administrator role.
const ADMINISTRATOR: &str = "administrator";

/// Is there something to offer: nobody answered, and the Administrator role does not require two-factor sign-in yet? When the role requires
/// it and the answer is missing (its save was refused, maybe on another page), the answer is saved here, so the offer does not come back when
/// the requirement is switched off later (issue #1740). Only for a person who may give the answer.
pub async fn open(st: AppState) -> Result<bool, String> {
    match unanswered(st).await? {
        Some(role) if role.require_two_factor => answer(st).await.map(|()| false),
        role => Ok(role.is_some()),
    }
}

/// The Administrator role while nobody has answered the offer, whether or not it requires two-factor sign-in by now.
async fn unanswered(st: AppState) -> Result<Option<Role>, String> {
    if settings::all(st).await?.two_factor_offer_closed != Some(false) {
        return Ok(None);
    }
    Ok(administrator(roles::all(st).await?))
}

fn administrator(roles: Vec<Role>) -> Option<Role> {
    roles
        .into_iter()
        .find(|r| r.key.as_deref() == Some(ADMINISTRATOR))
}

/// Keep that the offer was answered, so the notice does not come back.
pub async fn answer(st: AppState) -> Result<(), String> {
    settings::save(
        st,
        &SettingsChange {
            settings: Settings {
                two_factor_offer_closed: Some(true),
                ..Settings::default()
            },
            ..SettingsChange::default()
        },
    )
    .await
}

/// Answer yes: the Administrator role requires two-factor sign-in, and the offer is answered. The person asked for the requirement, so it
/// comes on also when somebody else has answered meanwhile. A second try does only what the first left open (issue #1740). Ok only when the
/// requirement is on.
pub async fn require(st: AppState) -> Result<(), String> {
    let role = administrator(roles::all(st).await?).ok_or_else(|| t!("auth-offer-no-role"))?;
    if !role.require_two_factor {
        roles::set_two_factor(st, &role.id, true).await?;
    }
    answer(st).await
}
