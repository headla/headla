//! API tokens: a table of the tokens of apps and scripts, with a dialog to make
//! one (its secret is shown once) and a way to revoke them.

mod api_examples;
mod create;
mod expiry;
mod rows;

use crate::app::state::{AppState, Rights};
use crate::components::data_table::{sort_rows, use_table, BulkAction, DataTable};
use crate::components::icons;
use crate::components::{
    words_match, Action, Confirm, ErrorAlert, ListSearch, PageHead, ReadOnlyNotice,
};
use crate::features::access::api as access_api;
use crate::features::auth::api as auth_api;
use crate::i18n::t;
use api_examples::ApiExamples;
use create::NewTokenModal;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::tokens::ApiToken;

/// Revoke the tokens picked in the table; say how many were revoked.
fn revoke_many(st: AppState, tokens: Vec<ApiToken>, mut picked: Signal<Vec<String>>) {
    let ids = rows::revocable(&tokens, &picked());
    picked.set(vec![]);
    spawn(async move {
        let (mut done, mut last_error) = (0, None);
        for id in &ids {
            match auth_api::tokens::revoke(st, id).await {
                Ok(_) => done += 1,
                Err(e) => last_error = Some(e),
            }
        }
        if done > 0 {
            st.notify(t!("auth-tokens-revoked", count = done), false);
            st.bump();
        }
        if let Some(e) = last_error {
            st.notify(e, true);
        }
    });
}

/// The tokens and the roles, or why they could not be read.
type Loaded = Result<(Vec<ApiToken>, Vec<Role>), String>;

fn use_tokens(st: AppState) -> Resource<Loaded> {
    use_resource(move || async move {
        let _ = (st.version)();
        let tokens = auth_api::tokens::all(st).await?;
        // Without access to roles the dialog has none to offer, and the table says that the role is not shown.
        let roles = access_api::to_name(st).await;
        Ok::<_, String>((tokens, roles))
    })
}

/// The button of the empty table, for a person who may make tokens.
fn empty_action(creates: bool, mut creating: Signal<bool>) -> Element {
    if !creates {
        return rsx! {};
    }
    rsx! {
        div {
            button { class: "btn btn-default", r#type: "button", "data-testid": "empty-new-token", onclick: move |_| creating.set(true),
                {icons::icon("plus", 16)} {t!("auth-tokens-new-token")} }
        }
    }
}

/// The table of tokens with its search; the selection (for the bulk revoke) only for a person who may revoke (`delete`, issue #546).
#[component]
fn TokenTable(
    tokens: Vec<ApiToken>,
    roles: Vec<Role>,
    loading: bool,
    rights: Rights,
    creating: Signal<bool>,
    picked: Signal<Vec<String>>,
) -> Element {
    // A phone's card names every column; a wide table keeps Created in its Columns menu, so it fits its card (issue #109).
    let phone = crate::app::state::prefs::window_width() <= 600;
    let columns = rows::columns(phone, &tokens, &roles);
    let table = use_table(if phone { "tokens.phone" } else { "tokens" }, &columns, 25);
    let search = use_signal(String::new);
    let mut picked = picked;
    let mut found: Vec<&ApiToken> = tokens
        .iter()
        .filter(|t| words_match(&search.read(), &[&t.name]))
        .collect();
    sort_rows(
        &mut found,
        table.sort_param(),
        &rows::SORTABLE,
        |t, column| rows::sort_key(t, &roles, column),
    );
    let shown: Vec<ApiToken> = found.into_iter().cloned().collect();
    rsx! {
        DataTable {
            table,
            columns,
            rows: rows::rows(&shown, &roles),
            loading,
            selectable: rights.delete,
            // A token has no page of its own, so its row is stacked on a phone by the table's own choice (issue #546 review).
            stack: true,
            blank: search.read().trim().is_empty(),
            toolbar: rsx! { ListSearch { value: search, label: t!("auth-tokens-search"), testid: "token-search" } },
            empty_action: empty_action(rights.create, creating),
            bulk: vec![BulkAction::new("revoke", &t!("auth-tokens-revoke")).danger()],
            on_bulk: move |(action, ids): (String, Vec<String>)| {
                if action == "revoke" { picked.set(ids); }
            },
            noun: t!("auth-tokens-noun-token"),
            nouns: t!("auth-tokens-nouns-tokens"),
            empty: if rights.create { t!("auth-tokens-no-api-tokens-yet-create") } else { t!("auth-tokens-no-api-tokens-yet") },
            testid: "tokens-table",
            row_testid: "token-row",
        }
    }
}

#[component]
pub fn TokensPage() -> Element {
    let st = use_context::<AppState>();
    let rights = Rights::of(&st, "headla:tokens");
    let mut creating = use_signal(|| false);
    let mut picked = use_signal(Vec::<String>::new);
    let data = use_tokens(st);
    let (tokens, roles, loading) = match &*data.read() {
        None => (vec![], vec![], true),
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok((t, r))) => (t.clone(), r.clone(), false),
    };
    let to_revoke = tokens.clone();
    rsx! {
        PageHead { icon: "key-round",
            title: t!("common-api-tokens"),
            subtitle: t!("auth-tokens-let-apps-and-scripts-use"),
            // Two buttons and the panel button: on a phone the title has the first row to itself (issue #341).
            stacked: true,
            action: rights.create.then(|| Action::new(&t!("auth-tokens-new-token"), "new-token", EventHandler::new(move |_| creating.set(true))).labelled()),
            ApiExamples {}
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("auth-tokens-read-only"), text: t!("common-read-only-why") }
        }
        TokenTable { tokens, roles: roles.clone(), loading, rights, creating, picked }
        if creating() { NewTokenModal { open: creating, roles } }
        if !picked().is_empty() {
            Confirm { title: t!("auth-tokens-revoke-selected-tokens"), text: t!("auth-tokens-apps-and-scripts-using-them"),
                confirm_label: t!("auth-tokens-revoke-tokens"),
                on_confirm: move |_| revoke_many(st, to_revoke.clone(), picked),
                on_close: move |_| picked.set(vec![]) }
        }
    }
}
