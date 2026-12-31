//! The save of the side panel: the row policy and the grant of one cell of the Access table. The save goes on to its end when the panel is
//! closed or the page is left (issue #1350), so what it says and does afterwards reaches the panel only while that shows the same cell.

use super::access_table::resources_of;
use super::actions::Steps;
use super::level::{action_label, CellDraft, Plan, PolicyChange, Refusal, Step};
use super::turns::{held_policies, in_turn, CellKey};
use crate::app::state::AppState;
use crate::features::access::api as access_api;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::access::{GrantBody, PolicyBody};

/// Save the side panel, whose draft `sent` made `plan`: the row policy, then the grant it limits, so a refused rule never leaves access without a limit (issue #1288);
/// a policy to take away goes after the grant. A refusal is shown in the panel, and says which part was saved before it.
pub fn save_plan(st: AppState, plan: Plan, sent: CellDraft, panel: Signal<Option<CellDraft>>) {
    // Not a task of the panel: it would end with the panel, with the rule saved and the grant never sent.
    dioxus::core::spawn_forever(save_plan_now(st, plan, sent, panel));
}

async fn save_plan_now(
    st: AppState,
    plan: Plan,
    sent: CellDraft,
    panel: Signal<Option<CellDraft>>,
) {
    in_turn(&CellKey::of(&plan.grant), async {
        let mut steps = Steps::default();
        let r = send(st, &plan, &mut steps).await;
        steps.reload(st);
        match r {
            Ok(()) => {
                on_cell(panel, &plan.grant, |open| went_through(open, &sent));
                st.notify(t!("access-panel-saved"), false);
            }
            Err(stopped) => say(st, &plan.grant, panel, stopped),
        }
    })
    .await;
}

/// The save of the draft `sent` went through: its panel closes. A panel of the same cell with other choices (changed, or opened again,
/// while the save ran) was not saved, so it stays open; only what an earlier refusal said in it is over.
fn went_through(open: &mut Option<CellDraft>, sent: &CellDraft) {
    match open {
        Some(d) if !d.same_choices(sent) => d.error = Refusal::default(),
        _ => *open = None,
    }
}

/// Show a refusal in the panel of its cell, or as a message when that is closed.
fn say(st: AppState, grant: &GrantBody, panel: Signal<Option<CellDraft>>, stopped: Stopped) {
    let Stopped { refusal, rule } = stopped;
    let said = |open: &mut Option<CellDraft>| {
        if let Some(d) = open {
            d.error = refusal.clone();
            // The next try changes the rule that was saved. Set here and not before, so a cell that was opened again has it too.
            d.policy = rule.or(d.policy);
        }
    };
    if !on_cell(panel, grant, said) {
        st.notify(named(st, grant, refusal.line()), true);
    }
}

/// A save that was refused: what to say, and the rule that was saved before it.
struct Stopped {
    refusal: Refusal,
    rule: Option<i64>,
}

impl Stopped {
    fn at(step: Step, e: String) -> Stopped {
        Stopped {
            refusal: Refusal::of(step, e),
            rule: None,
        }
    }
}

impl From<String> for Stopped {
    fn from(e: String) -> Stopped {
        Stopped {
            refusal: e.into(),
            rule: None,
        }
    }
}

/// The rule to save (the row policy it changes, None: a new one) and the row policies to take away, when the cell has the row policies
/// `held` now. The panel may have been opened before the last change of the cell was read, so what it knew is not always so.
fn rules<'a>(
    change: &'a PolicyChange,
    held: &[i64],
) -> (Option<(Option<i64>, &'a PolicyBody)>, Vec<i64>) {
    let known = |id: &i64| held.iter().find(|h| *h == id).copied();
    let first = held.first().copied();
    match change {
        PolicyChange::Create(body) => (Some((first, body)), vec![]),
        PolicyChange::Update(id, body) => (Some((known(id).or(first), body)), vec![]),
        // The panel showed no rule and asks for none: one that was made since goes.
        PolicyChange::Keep => (None, held.to_vec()),
        // No rule is asked for: when the known one was replaced meanwhile, those the cell has now go.
        PolicyChange::Remove(id) => (None, known(id).map_or_else(|| held.to_vec(), |id| vec![id])),
    }
}

/// Send the requests of `plan`, one after the other.
async fn send(st: AppState, plan: &Plan, steps: &mut Steps) -> Result<(), Stopped> {
    let held = held_policies(st, &CellKey::of(&plan.grant)).await?;
    let (save, remove) = rules(&plan.policy, &held);
    let mut rule = None;
    if let Some((id, body)) = save {
        let saved = access_api::save_policy(st, id, body).await;
        let noted = steps.note(saved.as_ref().map(|_| ()).map_err(Clone::clone));
        noted.map_err(|e| Stopped::at(Step::Policy, e))?;
        rule = saved.ok();
    }
    let granted = steps.note(access_api::set_grant(st, &plan.grant).await);
    granted.map_err(|e| Stopped {
        refusal: match rule {
            Some(_) => Refusal {
                title: t!("access-panel-only-rule-saved-title"),
                text: t!("access-panel-only-rule-saved", reason = isolate(&e)),
                step: Some(Step::Grant),
            },
            None => Refusal::of(Step::Grant, e),
        },
        rule,
    })?;
    for id in remove {
        access_api::delete_policy(st, id)
            .await
            .map_err(|e| Stopped {
                refusal: Refusal {
                    title: t!("access-panel-rule-not-removed-title"),
                    text: t!("access-panel-rule-not-removed", reason = isolate(&e)),
                    step: Some(Step::Policy),
                },
                rule: None,
            })?;
    }
    Ok(())
}

/// Change the open draft when it is still the one of the cell of `grant`; false, and nothing changed, when the panel was closed, shows
/// another cell, or went with its page.
fn on_cell(
    mut panel: Signal<Option<CellDraft>>,
    grant: &GrantBody,
    change: impl FnOnce(&mut Option<CellDraft>),
) -> bool {
    let same = panel.try_peek().is_ok_and(|open| {
        open.as_ref()
            .is_some_and(|d| d.collection == grant.collection && d.privilege == grant.privilege)
    });
    if !same {
        return false;
    }
    panel.try_write().map(|mut open| change(&mut open)).is_ok()
}

/// A refusal said outside the panel names its cell: "Edit Articles: …".
fn named(st: AppState, grant: &GrantBody, refusal: String) -> String {
    let title = resources_of(st)
        .into_iter()
        .find(|(id, _)| *id == grant.collection)
        .map_or_else(|| grant.collection.clone(), |(_, title)| title);
    t!(
        "access-cell-label",
        action = action_label(&grant.privilege),
        resource = isolate(&title),
        level = isolate(&refusal)
    )
}

#[cfg(test)]
#[path = "save_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "save_left_tests.rs"]
mod left_tests;
