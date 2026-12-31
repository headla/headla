//! Repairs made at every start for projects that were made before a rule: they change stored rows without a new migration.

use super::SchemaService;
use crate::shared::crud::CrudService;
use headla_core::search::words;
use headla_core::*;

impl SchemaService {
    /// Switch the search off for every hidden field whose value Headla fills in (the key of a file, the stamps, the order of a junction's
    /// links). A project made before hiding a field switched its search off stored them with the search on, so a UUID or a day still
    /// matched them. Any other hidden field keeps its switch as it was set. A long text whose stored `full_text` switch is on although it may
    /// not have it (issue #1008) loses the switch and its index: one that is not searched, whose index no search used, and one that is hidden
    /// with its search on, which was found by its words and is found by its letters only from then on. Only these switches are written: the
    /// rest of the field is not checked again, so an option or a default that today's checks refuse never keeps the server from starting
    /// (issue #1116). Each field is named in the log. Gives the fields changed (`collection.field`); safe at every start.
    pub async fn repair_search(&self) -> ApiResult<Vec<String>> {
        let sys = Caller::system(None);
        let a = self.access().await?;
        let mut changed = vec![];
        for c in &a.collections {
            for old in &c.fields {
                let Some(new) = repaired(c, old) else {
                    continue;
                };
                let name = format!("{}.{}", c.collection, old.field);
                let audit = Audit::new(&sys, "update", "fields", &name);
                self.schema
                    .update_field(&c.collection, old, &new, audit)
                    .await?;
                self.written().await;
                tracing::warn!(
                    field = %name,
                    search_off = old.searchable && !new.searchable,
                    words_off = old.full_text && !new.full_text,
                    "the start repaired the search switches of a field"
                );
                changed.push(name);
            }
        }
        Ok(changed)
    }
}

/// The field `old` of `c` with its search switches as the rules want them; None when they already are.
fn repaired(c: &Collection, old: &Field) -> Option<Field> {
    let mut f = old.clone();
    f.searchable = f.searchable && !(f.hidden && f.filled_by_headla(c));
    f.full_text = f.full_text && words::allowed(&f);
    ((f.searchable, f.full_text) != (old.searchable, old.full_text)).then_some(f)
}

#[cfg(test)]
#[path = "repair_tests.rs"]
mod tests;
