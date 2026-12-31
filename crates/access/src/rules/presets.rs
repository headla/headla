//! The presets of a grant, checked when the grant is saved (issue #1310). A wrong one would make every write under the grant fail or
//! store a wrong value, so it is refused here. How a write is filled in is `crate::presets`.

use crate::presets::{unfillable, variable_column};
use headla_core::items::told;
use headla_core::items::variables::variable_of;
use headla_core::model::types::{string, text, uuid, FilterClass};
use headla_core::time::iso_of;
use headla_core::*;
use serde_json::{Map, Value};

/// The most presets one grant can have.
const MOST: usize = 50;

/// An id of the form every person has, which stands in for the one that is known only when an item is written.
const SOME_PERSON: &str = "00000000-0000-4000-8000-000000000000";

/// The grant that is to hold the presets.
pub(super) struct Target<'a> {
    /// The id of the role or access policy.
    pub role: &'a str,
    /// The collection; None for a system area.
    pub collection: Option<&'a Collection>,
    /// The name of the collection or system area.
    pub name: &'a str,
    pub privilege: &'a str,
    pub allows: bool,
    /// The time in seconds since 1970, which stands in for the time of a later write.
    pub now: i64,
}

impl Target<'_> {
    /// Refuse (400) the presets this grant can't have: first what is wrong with the grant itself, then each preset.
    pub fn check(&self, presets: &Map<String, Value>) -> ApiResult<()> {
        self.check_all(presets).map_err(ApiError::invalid_payload)
    }

    fn check_all(&self, presets: &Map<String, Value>) -> Result<(), String> {
        let Target {
            name, privilege, ..
        } = self;
        if !self.allows {
            return Err("Only a grant that allows can have presets.".into());
        }
        if ![privileges::INSERT, privileges::UPDATE].contains(privilege) {
            return Err(format!(
                "Presets fill in what is written, so a grant for \"{privilege}\" can't have them; only insert and update can."
            ));
        }
        let Some(c) = self.collection else {
            return Err(format!(
                "\"{name}\" is a system area, so a grant on it can't have presets."
            ));
        };
        if presets.len() > MOST {
            return Err(format!("A grant can have at most {MOST} presets."));
        }
        presets
            .iter()
            .try_for_each(|(field, value)| self.check_one(c, field, value))
    }

    fn check_one(&self, c: &Collection, field: &str, value: &Value) -> Result<(), String> {
        let Some(f) = c.field(field) else {
            return Err(format!(
                "Field \"{field}\" doesn't exist in \"{}\".",
                c.collection,
                field = told(field)
            ));
        };
        if let Some(why) = unfillable(c, f) {
            return Err(format!(
                "Field \"{field}\" {why}, so it can't have a preset.",
                field = told(field)
            ));
        }
        if value.get("_fn").is_some() {
            return self.check_variable(c, f, value);
        }
        // The check of the same value in a write of an item.
        let checked = items::value::coerce(&c.collection, f, value.clone());
        checked.map(|_| ()).map_err(|e| e.public_message())
    }

    /// `call` stands for a value that is known only when an item is written.
    fn check_variable(&self, c: &Collection, f: &Field, call: &Value) -> Result<(), String> {
        let (Some(variable), Some(column)) = (variable_of(call), variable_column(call)) else {
            return Err(format!(
                "The preset of \"{}\" must be a fixed value, {{\"_fn\": \"auth.uid\"}} or {{\"_fn\": \"now\"}}.",
                f.field
            ));
        };
        if self.role == ANON_ROLE && variable.is_about_the_signed_in_person() {
            return Err(format!(
                "The public role has no signed-in person, so the preset of \"{}\" can't be \"{}\".",
                f.field,
                variable.id()
            ));
        }
        let fits = match column {
            ColumnValue::Now if f.field_type.filter_class() == FilterClass::Date => {
                return self.check_now(c, f);
            }
            ColumnValue::Now => false,
            _ => holds_a_person(c, f),
        };
        if fits {
            return Ok(());
        }
        Err(format!(
            "\"{}\" does not fit the type of field \"{}\".",
            variable.id(),
            f.field
        ))
    }

    /// The field's own check of a written value, tried with the present time: one whose latest time is past, or whose earliest is still
    /// ahead, would refuse every write that uses the preset (issue #1411). The limits of a time of day let writes through again each day, so
    /// the hour of the save is not held against them.
    fn check_now(&self, c: &Collection, f: &Field) -> Result<(), String> {
        if f.effective_control().is_time_of_day() {
            return Ok(());
        }
        let tried = items::value::coerce(&c.collection, f, iso_of(self.now).into());
        tried.map(|_| ()).map_err(|e| {
            let why = e.public_message();
            format!("\"now\" can't be the preset of \"{}\": {why}", f.field)
        })
    }
}

/// Can `f` hold the id of any person (a link does only when the linked items have the ids of people as their keys, which the guide says and
/// no check can know): a text, a UUID or a link, and its own check takes such an id (a list of choices, or a link to items
/// with number keys, does not)?
fn holds_a_person(c: &Collection, f: &Field) -> bool {
    let of_an_id = [string::TYPE, text::TYPE, uuid::TYPE].contains(&f.field_type)
        || f.field_type.filter_class() == FilterClass::Relation;
    of_an_id && items::value::coerce(&c.collection, f, SOME_PERSON.into()).is_ok()
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
