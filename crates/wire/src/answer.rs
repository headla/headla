//! The envelope of an answer: `{"data": …}` and, for a list asked with `count=`, `"count": {"all": n, "matching": m}`.

use crate::read::{ReadError, Reader};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The error code of an answer that says the thing asked for is not there. The server's `ApiError::NotFound` answers with it
/// (`crates/api/tests/wire_codes.rs` holds the two equal), and the admin compares against it to show a not-found page.
pub const RESOURCE_NOT_FOUND: &str = "RESOURCE_NOT_FOUND";

/// The counts a list answer carries when they were asked for (`count=all,matching`): the ones not asked for are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Count {
    /// Every item the caller may read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub all: Option<u64>,
    /// The items the filter and the search find.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matching: Option<u64>,
    /// About how many items the filter and the search find, from the database's statistics (issue #525).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<u64>,
}

crate::json_read!(Count {
    all,
    matching,
    estimate
});

/// The `data` and the counts of an answer, read without the generic [`Answer`], so a reader that holds many shapes carries the
/// code that opens the envelope once and not for each of them. The counts are empty when the answer has none.
pub fn open(v: &Value) -> Result<(Value, Count), ReadError> {
    let mut reader = Reader::of(v)?;
    let data: Value = reader.get("data")?;
    let count: Option<Count> = reader.get("count")?;
    Ok((data, count.unwrap_or_default()))
}

/// A successful answer: the data, and the counts when there are any.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer<T> {
    pub data: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Count>,
}

impl<T> Answer<T> {
    /// An answer with no counts.
    pub fn of(data: T) -> Answer<T> {
        Answer { data, count: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_opened_into_its_data_and_counts() {
        let v: Value =
            serde_json::from_str(r#"{"data":[1,2],"count":{"all":6,"matching":2}}"#).unwrap();
        let (data, count) = open(&v).unwrap();
        assert_eq!(data, serde_json::json!([1, 2]));
        assert_eq!((count.all, count.matching), (Some(6), Some(2)));
        let (_, none) = open(&serde_json::json!({"data": null})).unwrap();
        assert_eq!(none, Count::default());
        assert_eq!(
            open(&serde_json::json!({"count": {}}))
                .unwrap_err()
                .to_string(),
            "data: the field is missing"
        );
    }

    #[test]
    fn a_list_with_counts_is_read_and_written_as_the_server_wrote_it() {
        let recorded = r#"{"data":[1,2],"count":{"all":6,"matching":2}}"#;
        let a: Answer<Vec<u32>> = serde_json::from_str(recorded).unwrap();
        assert_eq!(a.data, vec![1, 2]);
        assert_eq!(
            a.count,
            Some(Count {
                all: Some(6),
                matching: Some(2),
                estimate: None,
            })
        );
        assert_eq!(serde_json::to_string(&a).unwrap(), recorded);
    }

    #[test]
    fn counts_that_were_not_asked_for_are_left_out() {
        let a: Answer<Vec<u32>> = serde_json::from_str(r#"{"data":[]}"#).unwrap();
        assert_eq!(a.count, None);
        assert_eq!(serde_json::to_string(&a).unwrap(), r#"{"data":[]}"#);
        let only: Answer<u32> =
            serde_json::from_str(r#"{"data":1,"count":{"matching":3}}"#).unwrap();
        assert_eq!(
            only.count,
            Some(Count {
                all: None,
                matching: Some(3),
                estimate: None,
            })
        );
        assert_eq!(
            serde_json::to_string(&only).unwrap(),
            r#"{"data":1,"count":{"matching":3}}"#
        );
    }
}
