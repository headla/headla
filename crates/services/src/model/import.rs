//! SchemaService: the model import (issue #459). The collections of a model export are planned against the project
//! (`headla_core::model::import`), with the icon and colour of each new collection checked as `POST /collections` checks them, and
//! every other option checked as `POST /collections` and `PATCH /collections` check it (an empty icon is the default icon), and the
//! plan runs as one transaction: everything the project lacks is made, or nothing is. Only a caller who may make collections
//! (`headla:schema` insert) imports or previews; the API asks `may_import` before it reads the body.

use super::layout::check_section;
use super::relations::link_plan_keys;
use super::{
    check_color, check_group, check_icon, check_label, check_name, check_sort, SchemaService,
};
use crate::shared::crud::CrudService;
use headla_core::items::told;
use headla_core::model::import::{self, Import, Kept};
use headla_core::model::import_changes::{changes, Change};
use headla_core::*;
use headla_db::plan_sql;

/// What an import did: the collections it made or changed, and the collections of the export it left as they were, with why.
#[derive(Debug, Default, PartialEq)]
pub struct Imported {
    pub collections: Vec<String>,
    pub kept: Vec<Kept>,
}

/// What a preview of an import shows: the SQL it would run, what it would change per collection, and what it would leave.
#[derive(Debug, Default, PartialEq)]
pub struct ImportPreview {
    pub sql: Vec<String>,
    pub changes: Vec<Change>,
    pub kept: Vec<Kept>,
}

/// The form layout of the fields of an export, checked as `PATCH /fields` checks it (issue #284): a heading is at most 80
/// characters with no control characters and is kept trimmed, and a fold needs a heading. Help Headla wrote is kept in English (#239).
fn checked_fields(c: &Collection) -> ApiResult<Vec<Field>> {
    c.fields
        .iter()
        .map(|f| {
            let section = check_section(&serde_json::Value::from(f.section.clone()))?;
            if f.collapsible && section.is_none() {
                return Err(ApiError::field(
                    "collapsible",
                    "A section folds only under a heading.",
                ));
            }
            Ok(Field {
                section,
                help_text: i18n::builtin::saved_help(c, f, &f.help_text),
                ..f.clone()
            })
        })
        .collect()
}

/// A collection of an export with its options checked as `POST /collections` and `PATCH /collections` check them.
fn checked_options(c: &Collection) -> ApiResult<Collection> {
    check_icon(&c.icon)?;
    check_color(&c.color)?;
    let text = |o: &Option<String>| o.clone().unwrap_or_default();
    let title_field = c.title_field.clone().filter(|t| !t.trim().is_empty());
    if let Some(t) = title_field
        .as_deref()
        .filter(|t| *t != "id" && c.field(t).is_none())
    {
        return Err(ApiError::field(
            "title_field",
            format!(
                "Field \"{t}\" doesn't exist in \"{}\".",
                told(&c.collection),
                t = told(t)
            ),
        ));
    }
    Ok(Collection {
        icon: if c.icon.is_empty() {
            "folder".into()
        } else {
            c.icon.clone()
        },
        label: check_label(&text(&c.label))?,
        group: check_group(&text(&c.group))?,
        sort: check_sort(i64::from(c.sort))?,
        singular: check_name("singular", &text(&c.singular))?,
        plural: check_name("plural", &text(&c.plural))?,
        search_language: headla_core::search::language::checked(&c.search_language)?,
        title_field,
        fields: checked_fields(c)?,
        ..c.clone()
    })
}

impl SchemaService {
    /// The checked plan of importing `export` into the project as `snap` describes it, with the export as it was checked.
    fn import_plan(snap: &Snapshot, export: &[Collection]) -> ApiResult<(Import, Vec<Collection>)> {
        let export: Vec<Collection> = export
            .iter()
            .map(checked_options)
            .collect::<ApiResult<_>>()?;
        let mut planned = import::plan(&export, snap)?;
        link_plan_keys(&mut planned.plan, snap);
        Ok((planned, export))
    }

    /// 403 (401 with no sign-in) unless the caller may make collections: asked before the body of an import is read.
    pub async fn may_import(&self, acc: &Caller) -> ApiResult<()> {
        self.require(acc, "headla:schema", "insert")
            .await
            .map(|_| ())
    }

    /// Make what the project lacks of `export`, in one transaction, and record it in the activity log.
    pub async fn import_model(&self, export: &[Collection], acc: &Caller) -> ApiResult<Imported> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let (planned, _) = Self::import_plan(&a.snap, export)?;
        let made = planned.plan.collections();
        if !made.is_empty() {
            self.refuse_required(&planned.plan).await?;
            let audit = Audit::new(acc, "create", "collections", made.join(", "));
            self.apply_plan(planned.plan, audit).await?;
        }
        Ok(Imported {
            collections: made,
            kept: planned.kept,
        })
    }

    /// The SQL the import would run, after the same checks, with nothing run; what it would change; and what it would leave.
    pub async fn preview_import(
        &self,
        export: &[Collection],
        acc: &Caller,
    ) -> ApiResult<ImportPreview> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let (planned, export) = Self::import_plan(&a.snap, export)?;
        Ok(ImportPreview {
            sql: plan_sql(&planned.plan),
            changes: changes(&planned.plan, &export),
            kept: planned.kept,
        })
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
