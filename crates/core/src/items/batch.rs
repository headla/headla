//! A batch of item writes that commit together: an item and the items its relation fields create, link or
//! unlink, so one request is one transaction. Each write carries its own activity entry.

use super::{events, Item, Key, KeyRef, Row, SharedValues};
use crate::access::privileges;
use crate::model::Field;
use crate::{ApiError, ApiResult, Audit};
use std::sync::Arc;

/// What one write does to a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// A new row (with the explicit `id` when one is given).
    Insert(Option<Key>),
    /// Change the row with this key, which an earlier write of the batch may make.
    Update(KeyRef),
    /// Remove the row with this key, which an earlier write of the batch may make.
    Delete(KeyRef),
}

/// What one kind of change needs and says (issue #813): the privilege, a word of the privilege registry, and the event it announces once
/// committed, one of the catalogue of the items domain.
struct Kind {
    privilege: &'static str,
    event: &'static str,
}

/// The one table of the kinds of change, in the order of [`Change`].
const KINDS: [Kind; 3] = [
    Kind {
        privilege: privileges::INSERT,
        event: events::CREATED,
    },
    Kind {
        privilege: privileges::UPDATE,
        event: events::UPDATED,
    },
    Kind {
        privilege: privileges::DELETE,
        event: events::DELETED,
    },
];

impl Change {
    /// The row of [`KINDS`] for this change.
    fn kind(&self) -> &'static Kind {
        match self {
            Change::Insert(_) => &KINDS[0],
            Change::Update(_) => &KINDS[1],
            Change::Delete(_) => &KINDS[2],
        }
    }

    /// The privilege the change needs on its collection.
    pub fn privilege(&self) -> &'static str {
        self.kind().privilege
    }

    /// The event the change announces once it is committed.
    pub fn event(&self) -> &'static str {
        self.kind().event
    }
}

/// How the row of a write is worked out when the write runs. An update reads the row as it is then, under a lock (issue #95): a formula
/// reads the other fields of the stored item, so two writes at once must not each read the old values of the other. A new item has no
/// stored row, but the keys that earlier writes of the batch make are known only then (issue #1038).
#[derive(Clone)]
pub struct Recalc(Arc<RecalcFn>, SharedValues);

type RecalcFn = dyn Fn(Option<&Item>, &Row) -> ApiResult<Row> + Send + Sync;

impl Recalc {
    /// A recalculation from the stored item (None for a new one), and the columns the write already holds (keys of linked items), to
    /// the row that is written.
    /// `sent` holds the values the caller sent, which a refusal by a row policy reads (the row is only worked out under the lock).
    pub fn new(
        sent: SharedValues,
        f: impl Fn(Option<&Item>, &Row) -> ApiResult<Row> + Send + Sync + 'static,
    ) -> Recalc {
        Recalc(Arc::new(f), sent)
    }

    /// The values the caller sent.
    pub fn sent(&self) -> &SharedValues {
        &self.1
    }

    /// The row to write for the stored item, or for a new one (None); `held` are the columns the write already holds, such as the key of a new linked item.
    pub fn row(&self, stored: Option<&Item>, held: &Row) -> ApiResult<Row> {
        (self.0)(stored, held)
    }
}

impl std::fmt::Debug for Recalc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Recalc")
    }
}

/// One write of a batch.
#[derive(Debug, Clone)]
pub struct Write {
    pub collection: String,
    pub change: Change,
    pub row: Row,
    /// Columns that take the key an earlier write of the batch made or changed: (the field, the index of that write).
    pub refs: Vec<(Field, usize)>,
    /// The activity entry; its item is filled in when the write runs, because an earlier write may make the key.
    pub audit: Audit,
    /// For an item with formulas or rules: the row is worked out when the write runs, for an update from the locked stored item.
    /// `row` then holds only columns that are known before (the keys of linked items), which the calculation reads and
    /// answers with the others: its answer is the whole row that is written.
    pub recalc: Option<Recalc>,
}

/// A batch that did not commit: why, and the index of the write that failed (none when the batch as a whole failed, as at
/// the commit), so the refusal can be said as that write on its own would say it (issue #734).
#[derive(Debug)]
pub struct Failed {
    pub at: Option<usize>,
    pub error: ApiError,
}

impl Failed {
    /// Write `at` failed with `error`.
    pub fn at(at: usize, error: ApiError) -> Failed {
        Failed {
            at: Some(at),
            error,
        }
    }
}

impl From<ApiError> for Failed {
    fn from(error: ApiError) -> Failed {
        Failed { at: None, error }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_change_needs_its_own_privilege_and_a_failure_of_the_whole_batch_names_no_write() {
        let changes = [
            Change::Insert(None),
            Change::Update(KeyRef::Known(Key::Number(1))),
            Change::Delete(KeyRef::Known(Key::Number(1))),
        ];
        let privileges: Vec<&str> = changes.iter().map(Change::privilege).collect();
        assert_eq!(privileges, ["insert", "update", "delete"]);
        // Issue #813: the words are the registry's, and each change announces its own event of the catalogue.
        for p in privileges {
            assert_eq!(crate::privilege_of(p), Some(p));
        }
        let events: Vec<&str> = changes.iter().map(Change::event).collect();
        assert_eq!(events, ["item.created", "item.updated", "item.deleted"]);
        for e in events {
            assert!(
                super::super::events::EVENTS.iter().any(|s| s.name == e),
                "{e}"
            );
        }
        let whole = Failed::from(ApiError::internal("commit"));
        assert_eq!(whole.at, None);
        assert_eq!(Failed::at(2, ApiError::forbidden()).at, Some(2));
    }

    // Closest test: the one above, about the kinds of change; this is about the row of an update that is worked out later (issue #95).
    #[test]
    fn a_recalculation_keeps_what_the_caller_sent_and_logs_no_values() {
        let sent = serde_json::json!({"price": 3})
            .as_object()
            .cloned()
            .unwrap_or_default();
        let shared = crate::items::ValuePool::default().share_all(sent.clone());
        let recalc = Recalc::new(shared.clone(), |_, _| Err(ApiError::forbidden()));
        assert_eq!(recalc.sent().to_map(), sent);
        assert!(recalc.row(None, &vec![]).is_err());
        assert_eq!(format!("{recalc:?}"), "Recalc");
        // Issue #1038: the columns the write already holds reach the calculation.
        let key = Field::new("owner", crate::model::FieldType::Integer);
        let held = vec![(
            key,
            crate::items::ColumnValue::Value(serde_json::json!(7).into()),
        )];
        let keeps = Recalc::new(shared, |_, held| Ok(held.clone()));
        let row = keeps.row(None, &held).unwrap_or_default();
        assert_eq!(row.len(), 1);
        assert_eq!((&row[0].0.field, &row[0].1), (&held[0].0.field, &held[0].1));
    }
}
