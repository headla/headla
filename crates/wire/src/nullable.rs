//! A field that may be null on purpose, apart from being absent: `Option<Option<T>>` with this reader says absent (`None`), `null`
//! (`Some(None)`) or a value (`Some(Some(v))`). Written back with `skip_serializing_if = "Option::is_none"`, absent stays absent and
//! `null` stays `null`.

use serde::{Deserialize, Deserializer};

/// Read a field that is there (so `null` is `Some(None)`); an absent field is left to `#[serde(default)]`.
pub fn nullable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

#[cfg(test)]
mod tests {
    use super::nullable;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Probe {
        #[serde(
            default,
            deserialize_with = "nullable",
            skip_serializing_if = "Option::is_none"
        )]
        value: Option<Option<String>>,
    }

    #[test]
    fn absent_null_and_a_value_stay_what_they_were() {
        for (text, parsed) in [
            ("{}", None),
            (r#"{"value":null}"#, Some(None)),
            (r#"{"value":"x"}"#, Some(Some("x".to_string()))),
        ] {
            let p: Probe = serde_json::from_str(text).unwrap();
            assert_eq!(p.value, parsed, "{text}");
            assert_eq!(serde_json::to_string(&p).unwrap(), text);
        }
    }
}
