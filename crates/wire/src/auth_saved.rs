//! What the answer of a saved change says about the caller's own session and, for turning two-factor sign-in on, the recovery codes
//! (issue #233). The admin reads the answer as these shapes and not by key. Every member is read leniently: one that is missing or
//! of another type is none, because an answer of another request (an item with a field called `session`) must never fail to read.

use crate::auth::SESSION_ENDED;
use crate::read::{Field, FromJson, ReadError, Reader};
use serde_json::Value;

/// A member that is none when it is missing or not of the shape `T`.
#[derive(Debug, Clone, PartialEq)]
pub struct Lenient<T>(pub Option<T>);

impl<T> Default for Lenient<T> {
    fn default() -> Self {
        Lenient(None)
    }
}

impl<T: Field> Field for Lenient<T> {
    fn read(at: Option<&Value>) -> Result<Self, ReadError> {
        Ok(Lenient(T::read(at).ok()))
    }
}

/// The session as a saved change answers it: the word `ended`, or a renewed access token.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionSlot {
    Ended,
    /// A non-empty access token with a numeric `expires`.
    Renewed(String),
}

impl Field for SessionSlot {
    fn read(at: Option<&Value>) -> Result<Self, ReadError> {
        match at {
            Some(Value::String(word)) if word == SESSION_ENDED => Ok(SessionSlot::Ended),
            Some(v @ Value::Object(_)) => {
                let mut r = Reader::of(v)?;
                let token: String = r.get("access_token")?;
                let _expires: f64 = r.get("expires")?;
                if token.is_empty() {
                    return Err(crate::read::missing());
                }
                Ok(SessionSlot::Renewed(token))
            }
            _ => Err(crate::read::missing()),
        }
    }
}

/// The `data` of the answer of a change that can renew the session, besides being the session itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedData {
    pub session: Lenient<SessionSlot>,
    /// The recovery codes of turning two-factor sign-in on, as the server wrote them (a code that is not text is dropped later).
    pub recovery_codes: Lenient<Vec<Value>>,
}

crate::json_read!(SavedData {
    session: default,
    recovery_codes: default
});

/// The answer of a saved change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedAnswer {
    /// The `data` as it came: it is the session itself for a password change.
    pub data: Lenient<Value>,
    /// The `session` of a problem answer (a role delete whose later step failed).
    pub session: Lenient<SessionSlot>,
}

crate::json_read!(SavedAnswer {
    data: default,
    session: default
});

impl SavedAnswer {
    /// The answer in `body`; an answer that is not an object says nothing.
    pub fn of(body: &Value) -> SavedAnswer {
        SavedAnswer::from_json(body).unwrap_or_default()
    }

    /// The members of `data` that matter here; none of them when `data` is not an object.
    pub fn members(&self) -> SavedData {
        self.data
            .0
            .as_ref()
            .and_then(|data| SavedData::from_json(data).ok())
            .unwrap_or_default()
    }

    /// `data` read as the session itself (an object with an access token), as a password change answers.
    pub fn data_as_session(&self) -> Option<SessionSlot> {
        let data = self.data.0.as_ref().filter(|d| d.is_object())?;
        SessionSlot::read(Some(data)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_saved_answer_is_read_by_its_shape_and_never_fails() {
        let body = json!({"data": {"session": "ended", "recovery_codes": ["a", 1]}});
        let answer = SavedAnswer::of(&body);
        assert_eq!(answer.members().session.0, Some(SessionSlot::Ended));
        assert_eq!(answer.members().recovery_codes.0.map(|c| c.len()), Some(2));
        let renewed = SavedAnswer::of(&json!({"data": {"access_token": "t", "expires": 900}}));
        assert_eq!(
            renewed.data_as_session(),
            Some(SessionSlot::Renewed("t".into()))
        );
        for odd in [json!(null), json!([1]), json!({"data": 5, "session": 7})] {
            let answer = SavedAnswer::of(&odd);
            assert_eq!(answer.members(), SavedData::default(), "{odd}");
            assert!(answer.data_as_session().is_none() && answer.session.0.is_none());
        }
        for other in [json!("renewed"), json!(""), json!("Ended")] {
            assert!(SessionSlot::read(Some(&other)).is_err(), "{other}");
        }
        assert!(matches!(
            SessionSlot::read(Some(&json!("ended"))),
            Ok(SessionSlot::Ended)
        ));
        assert!(
            SavedAnswer::of(&json!({"data": {"access_token": "", "expires": 1}}))
                .data_as_session()
                .is_none()
        );
    }
}
