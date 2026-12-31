//! What a read keeps of the rows it finds (issue #1687; OWASP ASVS 5.0.0 V15.2.2). A row comes with all its columns, and an answer is built
//! whole in memory, so each row is cut to the fields that are asked for as soon as it is read, and the memory of those that are kept is
//! counted. The row that passes the limit ends the read: the rows after it are never in memory.

use super::max_limit::check_entry_bytes;
use super::{bytes, check_item_bytes, check_shown_bytes, Item, Query};
use crate::error::ApiResult;
use crate::model::Collection;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// The memory that the items shown in others take so far in one answer (issue #1731). Every read of such items, for each field and at each
/// level, counts into it, so all of them together end at the limit. A clone is the same count; each answer has a new one.
#[derive(Clone, Debug, Default)]
pub struct ShownSoFar(Arc<AtomicUsize>);

impl ShownSoFar {
    /// Count `bytes` more; what it is with them.
    fn add(&self, bytes: usize) -> usize {
        self.0
            .fetch_add(bytes, Ordering::Relaxed)
            .saturating_add(bytes)
    }
}

/// The rows a read is for, which says how much memory they may take together.
#[derive(Clone, Debug)]
enum For {
    /// Headla's own work: no limit.
    Work,
    /// The items of an answer. One alone is never refused: there is no smaller answer to ask for.
    Answer,
    /// The entries of the activity or the versions of an item (issue #1723). One alone is never refused either.
    Entries,
    /// The items that the field of this name shows in others, which count with those of the other fields of the answer.
    Field(String, ShownSoFar),
}

/// Which columns of the rows a read keeps, and what the rows are for.
#[derive(Clone, Debug)]
pub struct Keep {
    /// None: every column.
    columns: Option<HashSet<String>>,
    rows: For,
}

impl Keep {
    /// Whole rows without a limit, for Headla's own work.
    pub fn whole() -> Keep {
        Keep {
            columns: None,
            rows: For::Work,
        }
    }

    /// Rows of the columns `names` without a limit, for Headla's own work.
    pub fn columns(names: &[&str]) -> Keep {
        Keep {
            columns: Some(names.iter().map(|n| n.to_string()).collect()),
            rows: For::Work,
        }
    }

    /// The rows an answer to `q` lists, of the collection `seen` (as the caller may see it). A list read by cursor also keeps the fields it is
    /// sorted by, which say where the next page starts.
    pub fn answer(seen: &Collection, q: &Query) -> Keep {
        let mut columns = asked(seen, &q.fields);
        if q.after.is_some() {
            let sorted = q.sort.iter().map(|s| s.trim_start_matches('-').to_string());
            columns.extend(sorted);
        }
        Keep {
            columns: Some(columns),
            rows: For::Answer,
        }
    }

    /// Whole entries of the activity or versions of an item, for an answer that lists them.
    pub fn entries() -> Keep {
        Keep {
            columns: None,
            rows: For::Entries,
        }
    }

    /// The rows the field `field` shows in others with `fields` of their own. `seen` is their collection as the caller may see it; one that
    /// is not known is kept whole. They count into `so_far`, the count of the whole answer.
    pub fn shown(
        field: &str,
        seen: Option<&Collection>,
        fields: &[String],
        so_far: &ShownSoFar,
    ) -> Keep {
        Keep {
            columns: seen.map(|c| asked(c, fields)),
            rows: For::Field(field.to_string(), so_far.clone()),
        }
    }

    /// Is a row cut to these columns read without its `id`, which is kept beside them?
    fn leaves_out_id(&self) -> bool {
        self.columns.as_ref().is_some_and(|c| !c.contains("id"))
    }
}

/// The columns of `seen` that `fields` name: every one for a `*`, and for `author.name` the one of `author`.
fn asked(seen: &Collection, fields: &[String]) -> HashSet<String> {
    let roots: HashSet<&str> = fields.iter().filter_map(|f| f.split('.').next()).collect();
    let all = roots.contains("*");
    let names = seen.fields.iter().map(|f| f.field.as_str());
    names
        .filter(|name| all || roots.contains(name))
        .map(str::to_string)
        .collect()
}

/// The rows a read has kept so far, and the memory they take.
#[derive(Debug)]
pub struct Kept {
    keep: Keep,
    rows: Vec<Item>,
    bytes: usize,
}

impl Kept {
    pub fn new(keep: Keep) -> Kept {
        Kept {
            keep,
            rows: vec![],
            bytes: 0,
        }
    }

    /// Keep `row`, or refuse the read when the rows take more memory than they may. The `id` is always kept, because it says which row it is;
    /// it counts only when it is asked for, as in the answer.
    pub fn add(&mut self, mut row: Item) -> ApiResult<()> {
        let id = match self.keep.leaves_out_id() {
            true => row.remove("id"),
            false => None,
        };
        if let Some(columns) = &self.keep.columns {
            row = row
                .into_iter()
                .filter(|(n, _)| columns.contains(n))
                .collect();
        }
        let bytes = bytes::held_by(&row);
        self.bytes = self.bytes.saturating_add(bytes);
        match &self.keep.rows {
            For::Answer if !self.rows.is_empty() => check_item_bytes(self.bytes)?,
            For::Entries if !self.rows.is_empty() => check_entry_bytes(self.bytes)?,
            For::Field(name, so_far) => check_shown_bytes(name, so_far.add(bytes))?,
            For::Answer | For::Entries | For::Work => {}
        }
        row.extend(id.map(|id| ("id".to_string(), id)));
        self.rows.push(row);
        Ok(())
    }

    /// How many rows there are.
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    pub fn into_rows(self) -> Vec<Item> {
        self.rows
    }
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
