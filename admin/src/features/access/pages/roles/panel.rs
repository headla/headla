//! The side panel of a Some cell (issue #106): which items (all, only their own, those that match a rule built from rows), which fields
//! and, for Add and Edit, what the person may save (a system area asks only which fields), then one sentence that says what the choice means.
//! The answers become the grant (with its fields) and one row policy (`level::plan`); each question has a line of help. Footer: Remove access, Cancel, Done.

use super::actions;
use super::fill_in::FillIn;
use super::level::{
    asks_fields, asks_items, asks_save, plan, scope_kind, with_kind, CellDraft, Scope,
};
use super::owner::{guess_owner, offered_paths, OwnerChoice};
use super::panel_facts::Facts;
use super::person_fit;
use super::preset;
use super::rule::Op;
use super::rule_builder::RuleBuilder;
use super::save;
use super::turns::CellKey;
use crate::app::state::{AppState, Schema};
use crate::components::{Checkbox, ErrorAlert, Modal, Opt, RadioGroup, SelectField, TextArea};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::access::resources;

fn edit(mut draft: Signal<Option<CellDraft>>, f: impl FnOnce(&mut CellDraft)) {
    if let Some(d) = draft.write().as_mut() {
        f(d);
    }
}

/// The three answers to a question about items: all, only their own, or those that match a rule.
fn scope_options(own: String, all: String, rule: String) -> Vec<Opt> {
    vec![
        Opt::new("all", all),
        Opt::new("own", own),
        Opt::new("rule", rule),
    ]
}

/// The picker of the owner: "No field chosen" first, then the fields that can hold a person, by the words that name them.
fn owner_options(owners: &[OwnerChoice]) -> Vec<(String, String)> {
    let mut all = vec![(String::new(), t!("access-panel-owner-pick"))];
    all.extend(owners.iter().map(|c| (c.path.clone(), c.label.clone())));
    all
}

/// The note under the owner picker: "Choose a field" while none is chosen, else the words that say a saved owner cannot hold a person
/// (issue #1343), which the rows of a rule say beside the row.
fn owner_note(facts: &Facts, field: &str) -> String {
    if field.is_empty() {
        return t!("access-panel-choose-owner-field");
    }
    person_fit::blocked(&facts.unfit, &facts.contains_only, field, Op::Is)
        .unwrap_or_default()
        .to_string()
}

/// The block under the chosen answer: the picker of the owner, the rows of the rule, or the text of a rule the rows cannot show.
fn answer_block(
    scope: Scope,
    facts: &Facts,
    testid: &str,
    onchange: EventHandler<Scope>,
) -> Element {
    match scope {
        Scope::Own(field) => {
            let note = owner_note(facts, &field);
            rsx! {
                SelectField {
                    label: t!("access-panel-owner-question"), value: field, testid: "{testid}-owner", required: true,
                    options: owner_options(&facts.owners), description: facts.owner_help(),
                    note_missing: !note.is_empty(), note,
                    onchange: move |f: String| onchange.call(Scope::Own(f)),
                }
            }
        }
        Scope::Rule(rows) => {
            let (rule_fields, rule_labels) = facts.rule_choices();
            rsx! {
            RuleBuilder { rows, fields: rule_fields, labels: rule_labels, choices: facts.choices.clone(), hint: facts.hint.clone(), unfit: facts.unfit.clone(), contains_only: facts.contains_only.clone(), testid: "{testid}-rule", onchange: move |r| onchange.call(Scope::Rule(r)) }
            }
        }
        // A rule the rows cannot show is a filter written in JSON, so it is shown in the code font (issue #432).
        Scope::Custom(text) => rsx! {
            TextArea {
                label: t!("access-panel-rule-text"), value: text.clone(), mono: true, rows: 2, testid: "{testid}-text",
                description: t!("access-panel-rule-help"),
                oninput: move |v: String| onchange.call(Scope::Custom(v)),
            }
        },
        Scope::All => rsx! {},
    }
}

/// A question about items with its answer: the choice, and under it the block of the chosen answer (issue #245), so it reads as
/// part of it. The owner is picked from the fields that can hold a person; a field not chosen yet says so once, in the missing style.
#[component]
fn ScopeQuestion(
    title: String,
    help: String,
    options: Vec<Opt>,
    scope: Scope,
    facts: Facts,
    testid: String,
    onchange: EventHandler<Scope>,
) -> Element {
    let kind = scope_kind(&scope).to_string();
    let owner = guess_owner(&offered_paths(&facts.owners));
    let (for_kind, all_fields) = (scope.clone(), facts.fields.clone());
    // "All" asks for nothing more: an empty block under it would push the next choice away (issue #1350).
    let under_value = if scope == Scope::All {
        String::new()
    } else {
        kind.clone()
    };
    let block = answer_block(scope, &facts, &testid, onchange);
    rsx! {
        div { class: "panel-question",
            h3 { class: "panel-q-title", "{title}" }
            p { class: "panel-q-help dimmed", "{help}" }
            RadioGroup {
                label: title.clone(), options, value: kind, testid: "{testid}", under_value,
                under: block,
                onchange: move |k: String| onchange.call(with_kind(&for_kind, &k, (&owner, &all_fields))),
            }
        }
    }
}

/// Which fields: all of them, or the ones that are ticked.
#[component]
fn FieldsQuestion(
    draft: Signal<Option<CellDraft>>,
    chosen: Option<Vec<String>>,
    /// The key and the words of each field.
    fields: Vec<(String, String)>,
) -> Element {
    let options = vec![
        Opt::new("all", t!("access-panel-all-fields")),
        Opt::new("some", t!("access-panel-some-fields")),
    ];
    let kind = if chosen.is_some() { "some" } else { "all" };
    let all: Vec<String> = fields.iter().map(|(key, _)| key.clone()).collect();
    rsx! {
        div { class: "panel-question",
            h3 { class: "panel-q-title", {t!("access-panel-which-fields")} }
            p { class: "panel-q-help dimmed", {t!("access-panel-help-fields")} }
            RadioGroup {
                label: t!("access-panel-which-fields"), options, value: kind.to_string(), testid: "panel-fields",
                onchange: move |k: String| edit(draft, |d| d.fields = (k == "some").then(|| all.clone())),
            }
            if let Some(picked) = chosen {
                div { class: "grid-2", "data-testid": "panel-field-list",
                    for (f, label) in fields {
                        Checkbox {
                            key: "{f}",
                            label,
                            checked: picked.contains(&f),
                            testid: "panel-field-{f}",
                            onchange: move |on: bool| {
                                let name = f.clone();
                                edit(draft, |d| {
                                    let list = d.fields.get_or_insert_with(Vec::new);
                                    list.retain(|c| *c != name);
                                    if on { list.push(name); }
                                });
                            },
                        }
                    }
                }
            }
        }
    }
}

/// The foot of the panel: the sentence that says the choice in words, then Remove access on the left, Cancel and Done on the right.
#[component]
fn PanelFoot(
    summary: String,
    waiting: bool,
    onremove: EventHandler<()>,
    oncancel: EventHandler<()>,
    onsave: EventHandler<()>,
) -> Element {
    rsx! {
        div { class: "modal-foot panel-foot",
            // The sentence stays above the buttons, in view whatever is scrolled.
            div { class: "panel-summary", role: "status", "aria-live": "polite", "data-testid": "panel-summary",
                span { class: "panel-summary-title", {t!("access-panel-summary")} }
                "{summary}"
            }
            div { class: "panel-foot-row",
                button { class: "btn btn-danger", r#type: "button", "data-testid": "panel-remove", onclick: move |_| onremove.call(()), {t!("access-panel-remove")} }
                div { class: "panel-foot-right",
                    button { class: "btn btn-default", r#type: "button", "data-testid": "panel-cancel", onclick: move |_| oncancel.call(()), {t!("common-cancel")} }
                    // Done waits while a rule has no value yet: it looks so, and a press says what is missing (it stays on the Tab order).
                    button { class: if waiting { "btn btn-filled is-waiting" } else { "btn btn-filled" }, r#type: "button", "aria-disabled": if waiting { "true" } else { "false" },
                        "data-testid": "panel-save", onclick: move |_| onsave.call(()), {t!("access-panel-done")} }
                }
            }
        }
    }
}

/// The panel of one cell.
#[component]
pub fn AccessPanel(
    draft: Signal<Option<CellDraft>>,
    role: String,
    who: String,
    schema: Schema,
) -> Element {
    let st = use_context::<AppState>();
    let mut draft = draft;
    let Some(d) = draft() else { return rsx! {} };
    let (mut facts, said) = Facts::of(&schema, &d, &who);
    facts.fill = preset::fill_fields(&schema, &role, &d.collection, &d.privilege);
    let privilege = d.privilege.clone();
    // A system area has no items: only its fields are asked about (issue #1141).
    let area = resources::is_resource(&d.collection);
    // The refusal of the server that names a field of the block is said under its row.
    let refused_at = d.refused_row().map(String::from);
    let (for_save, for_remove, save_role) = (d.clone(), d.clone(), role.clone());
    let misfit = facts.misfit.clone();
    let save = move |_| match plan(&save_role, &for_save) {
        // A rule that compares a field with the signed-in person where it cannot is not sent: the server would refuse it in its words.
        Ok(_) if !misfit.is_empty() => edit(draft, |d| d.error = misfit.clone().into()),
        Ok(p) => save::save_plan(st, p, for_save.clone(), draft),
        Err(e) => edit(draft, |d| d.error = e.into()),
    };
    let remove = move |_| {
        let cell = CellKey {
            role: role.clone(),
            collection: for_remove.collection.clone(),
            privilege: for_remove.privilege.clone(),
        };
        actions::choose_no(st, cell);
        draft.set(None);
    };
    rsx! {
        Modal { title: said.heading, side: true, on_close: move |_| draft.set(None), testid: "access-panel",
            if !area && asks_items(&privilege) {
                ScopeQuestion {
                    title: t!("access-panel-which-items"), help: t!("access-panel-help-items"), facts: facts.clone(), scope: d.items.clone(), testid: "panel-items",
                    options: scope_options(t!("access-panel-own-items"), t!("access-panel-all-items"), t!("access-panel-rule-items")),
                    onchange: move |s: Scope| edit(draft, |d| d.items = s),
                }
            }
            if asks_fields(&privilege) {
                FieldsQuestion { draft, chosen: d.fields.clone(), fields: facts.labels.clone() }
            }
            if !area && asks_save(&privilege) {
                ScopeQuestion {
                    title: t!("access-panel-what-save"), help: t!("access-panel-help-save"), facts: facts.clone(), scope: d.save.clone(), testid: "panel-save-scope",
                    options: scope_options(t!("access-panel-save-own"), t!("access-panel-save-anything"), t!("access-panel-save-rule")),
                    onchange: move |s: Scope| edit(draft, |d| d.save = s),
                }
            }
            if preset::asks_fill_in(&privilege, &d.collection) && !(facts.fill.is_empty() && d.presets.is_empty()) {
                FillIn {
                    rows: d.presets.clone(), fields: facts.fill.clone(), writable: d.fields.clone(), hint: facts.hint.clone(), refused: d.error.text.clone(),
                    refused_at: refused_at.clone(), schema: schema.clone(), onchange: move |r| edit(draft, |d| d.presets = r),
                }
            }
            if !d.error.text.is_empty() && refused_at.is_none() { ErrorAlert { title: d.error.title.clone(), text: d.error.text.clone() } }
            PanelFoot { summary: said.summary, waiting: said.waiting, onremove: remove, oncancel: move |_| draft.set(None), onsave: save }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // No closest test: the panel has no unit test of its own; the self-test step `access-panel` covers it in the browser.
    #[test]
    fn the_owner_picker_says_why_a_saved_owner_cannot_hold_a_person() {
        let facts = Facts {
            unfit: vec![(
                "author".into(),
                "Author cannot hold a person. Use Author's User.".into(),
            )],
            ..Facts::default()
        };
        assert_eq!(
            owner_note(&facts, "author"),
            "Author cannot hold a person. Use Author's User."
        );
        assert_eq!(owner_note(&facts, "owner"), "");
        assert_eq!(
            owner_note(&facts, ""),
            "Choose the field that holds the owner."
        );
    }
}
