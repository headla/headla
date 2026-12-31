//! The options of a control or a format. They are a document that each entry of the registry owns (`core::presentation` lists them as
//! `OptionSpec`), so `FieldInfo` keeps them as a `serde_json::Value` for the data model editor, which edits them by the key of an
//! `OptionSpec`. Each entry reads them as a struct of its own, declared next to its code and read with `json_read!` through [`read`];
//! the admin reads no value by a key anywhere (the architecture rule of issue #233, `json_key_reads`).

use headla_wire::read::FromJson;
use serde_json::Value;

/// The options of a control or a format as the shape the entry declares next to its code (issue #233): each entry of the registry owns
/// its options, so each lists the ones it reads as a struct and reads them with `json_read!`. A member that is `null` or of the wrong type is the
/// entry's default for it; the other members are kept.
pub fn read<T: FromJson + Default>(options: &Value) -> T {
    let mut options = options.clone();
    if let Some(object) = options.as_object_mut() {
        // `null` is a member that is not set.
        object.retain(|_, member| !member.is_null());
    }
    // A member of the wrong type is left out (its entry's default) and the others are kept: the error names the member.
    for _ in 0..16 {
        match T::from_json(&options) {
            Ok(read) => return read,
            Err(e) => {
                let text = e.to_string();
                let name = text.split_once(':').map(|(name, _)| name.trim());
                let removed = name
                    .zip(options.as_object_mut())
                    .is_some_and(|(name, object)| object.remove(name).is_some());
                if !removed {
                    break;
                }
            }
        }
    }
    T::default()
}

/// Write the text `text` at `key` of the options `v` (they become an object when they were not one).
pub fn put_text(v: &mut Value, key: &str, text: String) {
    if !v.is_object() {
        *v = Value::Object(Default::default());
    }
    if let Some(object) = v.as_object_mut() {
        object.insert(key.to_string(), Value::String(text));
    }
}
