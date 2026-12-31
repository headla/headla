//! What a grant with a column list reaches in a system area (issue #1140): the fields it names, and nothing the area guards beside them.

use crate::columns::{allowed_columns, column_forbidden};
use crate::enforcer::Access;
use headla_core::*;

impl Access {
    /// 403 unless the caller may use `privilege` on every one of `fields` of `obj`.
    pub fn require_fields(
        &self,
        caller: &Caller,
        (obj, privilege): (&str, &str),
        fields: &[&str],
    ) -> ApiResult<()> {
        self.require(caller, obj, privilege)?;
        let Some(cols) = allowed_columns(&self.snap, caller, obj, privilege) else {
            return Ok(());
        };
        match fields.iter().find(|f| !cols.iter().any(|c| c == *f)) {
            Some(f) => Err(column_forbidden(f, obj)),
            None => Ok(()),
        }
    }

    /// 403 unless the caller holds `privilege` on `obj` without a column list. For what an area guards beside its declared fields: a
    /// list can't name it, so a limited grant does not reach it (issue #1140).
    pub fn require_whole(&self, caller: &Caller, obj: &str, privilege: &str) -> ApiResult<()> {
        self.require(caller, obj, privilege)?;
        match allowed_columns(&self.snap, caller, obj, privilege) {
            None => Ok(()),
            Some(_) => Err(ApiError::ForbiddenBecause(format!(
                "Your permission on \"{obj}\" is limited to some fields, and this is not one of them."
            ))),
        }
    }
}

// Closest existing test of the two below: `columns::tests::column_lists_hide_and_refuse_columns`, which is about the columns of a
// collection a query or a write names; its file is near 300 lines, and these need the engine and several grants on one area.
#[cfg(test)]
mod tests {
    use super::*;

    const AREA: &str = "headla:settings";

    /// The engine, and a caller who holds an `update` grant for each entry of `lists`, limited to it (none: the whole grant).
    async fn holding(lists: &[Option<&[&str]>]) -> (Access, Caller) {
        let grants = lists.iter().map(|columns| {
            let mut g = Grant::whole("editor", AREA, "update", "allow");
            g.columns = columns.map(|c| c.iter().map(|f| f.to_string()).collect());
            g
        });
        let snap = Snapshot {
            user_roles: vec![UserRole {
                user_id: "e".into(),
                role_id: "editor".into(),
            }],
            grants: grants.collect(),
            ..Default::default()
        };
        let access = Access::build(snap).await.unwrap();
        let caller = access.caller_for("e");
        (access, caller)
    }

    #[tokio::test]
    async fn a_limited_grant_reaches_only_the_fields_it_names() {
        let (a, who) = holding(&[Some(&["project_name", "smtp_host"])]).await;
        let on = (AREA, "update");
        assert_eq!(a.require_fields(&who, on, &["project_name"]), Ok(()));
        let both = ["smtp_host", "project_name"];
        assert_eq!(a.require_fields(&who, on, &both), Ok(()));
        let one_more = ["smtp_host", "smtp_port"];
        assert_eq!(
            a.require_fields(&who, on, &one_more),
            Err(column_forbidden("smtp_port", AREA))
        );
        let read = a.require_fields(&who, (AREA, "select"), &["project_name"]);
        assert_eq!(read, Err(ApiError::Forbidden), "no grant to read");
        let limited = ApiError::ForbiddenBecause(
            "Your permission on \"headla:settings\" is limited to some fields, and this is not one of them."
                .into(),
        );
        assert_eq!(a.require_whole(&who, AREA, "update"), Err(limited));
    }

    #[tokio::test]
    async fn a_whole_grant_reaches_everything_also_beside_a_limited_one() {
        for lists in [&[None][..], &[Some(&["project_name"][..]), None]] {
            let (a, who) = holding(lists).await;
            assert_eq!(a.require_whole(&who, AREA, "update"), Ok(()));
            let fields = a.require_fields(&who, (AREA, "update"), &["smtp_port"]);
            assert_eq!(fields, Ok(()));
            let read = a.require_whole(&who, AREA, "select");
            assert_eq!(read, Err(ApiError::Forbidden), "no grant to read");
        }
        let (a, _) = holding(&[]).await;
        assert_eq!(
            a.require_whole(&Caller::system(None), AREA, "update"),
            Ok(())
        );
    }
}
