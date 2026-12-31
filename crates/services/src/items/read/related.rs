//! What the relation fields of the rows of one level of a read hold: the keys, the targets found for them, and how many items the lists
//! of the answer hold because of them (issue #1490), how many it writes in all (issue #1565) and the memory they take (issue #1632). A
//! target is read once and put into every row that points to it, so the items are counted here, where they are put in, and a read that
//! would hold too many is refused before any of them is copied.

use headla_core::model::relations::{self, Shape};
use headla_core::*;
use serde_json::Value;
use std::collections::HashMap;

/// An item as the caller sees it, and how many items it holds.
pub(super) struct Shown {
    pub value: Value,
    pub holds: Count,
}

/// How many items a part of the answer holds, and the memory of those shown in others. An item counts each time it is shown.
#[derive(Clone, Copy, Default)]
pub(super) struct Count {
    /// Those in lists of linked items, at every level.
    listed: usize,
    /// Those, the items that a field holds alone, and the item itself.
    in_all: usize,
    /// The bytes of the items put into others. For a target it is all of it ([`Shown::counted_whole`]).
    bytes: usize,
}

impl Shown {
    /// The item as a target, which counts with the memory all of it takes: each row that shows it holds a copy.
    pub fn counted_whole(self) -> Shown {
        let holds = Count {
            bytes: held_bytes(&self.value),
            ..self.holds
        };
        Shown { holds, ..self }
    }
}

impl Count {
    /// One item, before anything is put into it.
    pub const ONE: Count = Count {
        listed: 0,
        in_all: 1,
        bytes: 0,
    };

    fn plus(self, more: Count) -> Count {
        Count {
            listed: self.listed.saturating_add(more.listed),
            in_all: self.in_all.saturating_add(more.in_all),
            bytes: self.bytes.saturating_add(more.bytes),
        }
    }
}

/// The relation fields of one level, by field name.
#[derive(Default)]
pub(super) struct Related {
    /// The targets found for each expanded field, by key.
    found: HashMap<String, HashMap<Key, Value>>,
    /// How many items each of these targets holds, itself included.
    inside: HashMap<String, HashMap<Key, Count>>,
    /// For a field with no column: the keys of the targets of each row, by the key of the row.
    held: HashMap<String, HashMap<Key, Vec<Key>>>,
}

impl Related {
    /// The keys `by_row` holds for the field `name`, which has no column.
    pub fn hold(&mut self, name: &str, by_row: HashMap<Key, Vec<Key>>) {
        self.held.insert(name.to_string(), by_row);
    }

    /// The field `name` is expanded into the targets `found`.
    pub fn expand(&mut self, name: &str, found: Vec<(Key, Shown)>) {
        let inside = found.iter().map(|(key, s)| (*key, s.holds)).collect();
        let values = found.into_iter().map(|(key, s)| (key, s.value)).collect();
        self.inside.insert(name.to_string(), inside);
        self.found.insert(name.to_string(), values);
    }

    pub fn is_expanded(&self, name: &str) -> bool {
        self.found.contains_key(name)
    }

    /// Every key the rows hold for the field `name`, once, in order; None for a field that has a column.
    pub fn held_keys(&self, name: &str) -> Option<Vec<Key>> {
        let mut keys: Vec<Key> = self.held.get(name)?.values().flatten().copied().collect();
        keys.sort_unstable();
        keys.dedup();
        Some(keys)
    }

    /// The keys `row` holds for `f`; None for a field that has a column.
    fn keys_of(&self, f: &Field, row: &Item) -> Option<&[Key]> {
        let by_row = self.held.get(&f.field)?;
        Some(by_row.get(&pk(row)?).map_or(&[][..], |keys| keys))
    }

    /// What the answer holds for `f` of `row`.
    pub fn value(&self, f: &Field, row: &Item) -> Value {
        match (
            relations::of(f),
            self.keys_of(f, row),
            self.found.get(&f.field),
        ) {
            // Expanded: the kind puts the targets that were found where the keys are.
            (Some(kind), Some(keys), Some(found)) => kind.attach(&keys_list(keys), found),
            // A name without a dot: the keys, as the kind gives them (a list, or one key for a field that holds one target).
            (Some(kind), Some(keys), None) => kind.keys_value(keys),
            (Some(kind), None, Some(found)) => {
                kind.attach(row.get(&f.field).unwrap_or(&Value::Null), found)
            }
            _ => row.get(&f.field).cloned().unwrap_or(Value::Null),
        }
    }

    /// How many items [`Related::value`] writes. One that is no part of a list (a field that holds one target) counts among all the items,
    /// and among the listed ones only with the lists in it.
    fn holds(&self, f: &Field, row: &Item) -> Count {
        let in_list = usize::from(relations::of(f).is_some_and(|k| k.shape() == Shape::Many));
        let held = self.keys_of(f, row);
        let Some(inside) = self.inside.get(&f.field) else {
            let keys = in_list * held.map_or(0, <[Key]>::len);
            return Count {
                listed: keys,
                in_all: keys,
                bytes: 0,
            };
        };
        let own = row.get(&f.field).and_then(Key::read_value);
        let listed = Count {
            listed: in_list,
            ..Count::default()
        };
        // A target that was not found (hidden, deleted) is not in the answer either.
        held.unwrap_or(own.as_slice())
            .iter()
            .filter_map(|key| inside.get(key))
            .fold(Count::default(), |sum, target| {
                sum.plus(*target).plus(listed)
            })
    }

    /// How many items each of `rows` holds in `fields`, itself included, or a refusal when that is more than `most`, or more
    /// memory than an answer holds, for all the rows together. The rows alone are never refused: they are there already, and only what is
    /// put into them makes the answer grow.
    pub fn count(&self, fields: &[&Field], rows: &[Item], most: MaxLimit) -> ApiResult<Vec<Count>> {
        let mut total = Count {
            listed: 0,
            in_all: rows.len(),
            bytes: 0,
        };
        let mut counts = Vec::with_capacity(rows.len());
        for row in rows {
            let mut own = Count::ONE;
            for f in fields {
                let more = self.holds(f, row);
                if more.in_all == 0 {
                    continue;
                }
                (own, total) = (own.plus(more), total.plus(more));
                most.check_linked(&f.field, total.listed)?;
                most.check_in_all(&f.field, total.in_all)?;
                check_shown_bytes(&f.field, total.bytes)?;
            }
            counts.push(own);
        }
        Ok(counts)
    }
}

/// The keys of one row's targets as the list the kind attaches targets to.
fn keys_list(keys: &[Key]) -> Value {
    Value::Array(keys.iter().map(|k| k.to_value()).collect())
}
