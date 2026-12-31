//! Reading filter JSON without a database: which fields it uses, the operators of the filter language (`operators/`)
//! and the variables a value may name (`variables/`). Both are registries: one module per entry.

mod offset;
mod operator;
pub mod operators;
pub mod variables;

pub use operator::{OperatorMeta, OperatorSpec, ValueShape};

use serde_json::Value;

/// Field names a filter uses on its own collection (not inside relations).
pub fn filter_fields(filter: &Value, out: &mut Vec<String>) {
    if let Value::Object(o) = filter {
        for (k, v) in o {
            match k.as_str() {
                "_and" | "_or" => {
                    for sub in v.as_array().into_iter().flatten() {
                        filter_fields(sub, out);
                    }
                }
                field => out.push(field.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_fields_of_a_filter_are_those_of_its_own_collection() {
        let mut used = vec![];
        filter_fields(
            &json!({"_or": [{"status": {"_eq": "x"}}, {"author": {"name": {"_eq": "y"}}}], "views": 1}),
            &mut used,
        );
        assert_eq!(used, vec!["status", "author", "views"]);
    }
}
