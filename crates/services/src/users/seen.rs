//! What a caller may read of a person (issue #1142). A grant to read people can be limited to some fields; every read of `UserService`
//! that ends in an answer goes through here, so each route that shows a person leaves the hidden fields out. A hidden value is taken out
//! of the record itself, not only marked: an answer that forgets to ask has nothing to give away.

use super::{sort_key, UserService, UserWithRoles};
use crate::shared::crud::CrudService;
use headla_access::{allowed_columns, Access};
use headla_core::users::resources::FIELDS;
use headla_core::*;

impl UserWithRoles {
    /// May the caller read `field` of this person? The `id` is always read.
    pub fn shows(&self, field: &str) -> bool {
        self.fields
            .as_ref()
            .is_none_or(|fields| fields.iter().any(|f| f == field))
    }

    /// The person with only the values of `fields` (None: all of them), and the id.
    fn limited_to(self, fields: Option<Vec<String>>) -> UserWithRoles {
        if fields.is_none() {
            return self;
        }
        let seen = UserWithRoles { fields, ..self };
        let text = |field: &str, value: &String| match seen.shows(field) {
            true => value.clone(),
            false => String::new(),
        };
        let u = &seen.user;
        // Named one by one, so a new field of an account is hidden until somebody shows it.
        let user = User {
            id: u.id.clone(),
            email: text("email", &u.email),
            first_name: text("first_name", &u.first_name),
            last_name: text("last_name", &u.last_name),
            status: text("status", &u.status),
            last_access: u.last_access.clone().filter(|_| seen.shows("last_access")),
            time_zone: u.time_zone.clone().filter(|_| seen.shows("time_zone")),
            ..User::default()
        };
        UserWithRoles {
            user,
            roles: match seen.shows("roles") {
                true => seen.roles.clone(),
                false => vec![],
            },
            locked_until: seen.locked_until.filter(|_| seen.shows("locked_until")),
            fields: seen.fields,
        }
    }
}

/// The fields `acc` may read of the person `id`; None: all of them. Their own record is theirs in full; without the grant to read people
/// they read nothing but the id.
fn readable(a: &Access, acc: &Caller, id: &str) -> Option<Vec<String>> {
    if acc.user.as_deref() == Some(id) {
        None
    } else if a.can(acc, "headla:users", "select") {
        allowed_columns(a, acc, "headla:users", "select")
    } else {
        Some(vec![])
    }
}

impl UserService {
    /// Every user, sorted by `sort` (needs `headla:users` select). Sort keys: email, first_name, last_name, status, last_access. A field
    /// the caller may not read is empty, and sorting by it is refused.
    pub async fn list(&self, sort: &[String], acc: &Caller) -> ApiResult<Vec<UserWithRoles>> {
        self.list_by(&Query::sorted_by(sort), acc).await
    }

    /// The people for the query `ask`, of which `sort`, `limit`, `offset` and `page` are applied. A filter is not applied, but one
    /// that names a field the caller may not read is refused, as for the items of a collection.
    pub async fn list_by(&self, ask: &Query, acc: &Caller) -> ApiResult<Vec<UserWithRoles>> {
        let a = self.require(acc, "headla:users", "select").await?;
        let mut named: Vec<String> = ask
            .sort
            .iter()
            .map(|s| s.trim_start_matches('-').to_string())
            .collect();
        if let Some(filter) = &ask.filter {
            filter_fields(filter, &mut named);
        }
        // A name that is no field of a person is not hidden: the sort says it does not exist.
        let named: Vec<&str> = FIELDS
            .into_iter()
            .filter(|f| named.iter().any(|n| n == f))
            .collect();
        a.require_fields(acc, ("headla:users", "select"), &named)?;
        let mut all = self.users.list().await?;
        let fields = allowed_columns(&a, acc, "headla:users", "select");
        // The repository orders by address. Whoever may not read the address gets the people by id, also where the sort leaves a tie, or
        // the order of the answer would tell the order of the addresses (issue #1356).
        if fields
            .as_ref()
            .is_some_and(|f| !f.iter().any(|name| name == "email"))
        {
            all.sort_by(|a, b| a.id.cmp(&b.id));
        }
        sort_by_keys(&mut all, &ask.sort, &USER_SORT, sort_key)?;
        // The page is cut first: the roles are read of the people it shows only (issue #1656).
        let mut page = vec![];
        for u in ask.page_of(all)? {
            page.push(self.with_roles(u).await.limited_to(fields.clone()));
        }
        Ok(page)
    }

    /// One user: yourself, or anyone with `headla:users` select, with the fields the caller may read.
    pub async fn get(&self, id: &str, acc: &Caller) -> ApiResult<UserWithRoles> {
        if acc.user.as_deref() != Some(id) {
            self.require(acc, "headla:users", "select").await?;
        }
        self.seen(id, acc).await
    }

    /// A user as the caller may read them, for the answer of a change the caller made: the right to change people is not the right to
    /// read them.
    pub async fn seen(&self, id: &str, acc: &Caller) -> ApiResult<UserWithRoles> {
        let a = self.access().await?;
        let person = self.find(id).await?;
        Ok(person.limited_to(readable(&a, acc, id)))
    }
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;
