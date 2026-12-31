//! Gallery: the text-like controls (the text box and its typed kinds, text area, tags, colour, password, code, the loading
//! indicator and the file field), each in a labelled field as a form shows it. The copy button and key caps have their own cards in
//! `actions.rs`.

use super::{Demo, Labelled, Section};
use crate::components::{
    ColorInput, FileInput, Loader, PasswordInput, PinInput, TagsInput, TextArea, TextField,
    Textarea,
};
use dioxus::prelude::*;

#[component]
fn TagDemos() -> Element {
    let (mut tags, mut colour) = (
        use_signal(|| vec!["guide".to_string(), "basics".to_string()]),
        use_signal(|| "#2f6fe0".to_string()),
    );
    rsx! {
        Demo { title: "Tags: Enter or comma adds, Backspace removes",
            TagsInput { value: tags(), testid: "g-tags", aria_label: "Tags", onchange: move |v: Vec<String>| tags.set(v) }
        }
        Demo { title: "Tags, read-only",
            TagsInput { value: vec!["news".to_string()], readonly: true, testid: "g-tags-readonly", aria_label: "Read-only tags", onchange: |_| {} }
        }
        Demo { title: "Colour: swatches, hex or rgb()",
            ColorInput { value: colour(), testid: "g-color", aria_label: "Colour", onchange: move |v: String| colour.set(v) }
        }
        Demo { title: "Colour, invalid",
            ColorInput { value: "not a colour", invalid: true, testid: "g-color-invalid", aria_label: "Wrong colour", onchange: |_| {} }
            p { class: "field-error", "Enter a colour as #rrggbb or rgb()." }
        }
    }
}

#[component]
fn SecretDemos() -> Element {
    let (mut password, mut pin, mut done) = (
        use_signal(String::new),
        use_signal(String::new),
        use_signal(String::new),
    );
    rsx! {
        Demo { title: "Password: show or hide, with the policy hint",
            Labelled { label: "Password", for_id: "g-password-field",
                PasswordInput { value: password(), id: "g-password-field", testid: "g-password", placeholder: "Your password", hint: "At least 15 characters, and not a common password.", autocomplete: "new-password", onchange: move |v: String| password.set(v) }
            }
        }
        Demo { title: "Password, invalid",
            Labelled { label: "Password", for_id: "g-password-invalid-field", error: "Use at least 15 characters.",
                PasswordInput { value: "short", invalid: true, id: "g-password-invalid-field", testid: "g-password-invalid", onchange: |_| {} }
            }
        }
        Demo { title: "Password, empty, no hint",
            Labelled { label: "Password", for_id: "g-password-blank-field",
                PasswordInput { value: "", id: "g-password-blank-field", testid: "g-password-blank", onchange: |_| {} }
            }
        }
        Demo { title: "Password, disabled",
            Labelled { label: "Password", for_id: "g-password-disabled-field",
                PasswordInput { value: "a long passphrase", disabled: true, id: "g-password-disabled-field", testid: "g-password-disabled", onchange: |_| {} }
            }
        }
        Demo { title: "Code: six boxes, paste a whole code",
            Labelled { label: "Sign-in code",
                PinInput { value: pin(), testid: "g-pin", aria_label: "Sign-in code", onchange: move |v: String| pin.set(v), oncomplete: move |c: String| done.set(c) }
            }
        }
        Demo { title: "Code, invalid",
            Labelled { label: "Sign-in code", error: "Enter all six digits.",
                PinInput { value: "123", invalid: true, testid: "g-pin-invalid", aria_label: "Sign-in code, invalid", onchange: |_| {} }
            }
        }
        Demo { title: "Code, disabled",
            Labelled { label: "Sign-in code",
                PinInput { value: "123456", disabled: true, testid: "g-pin-disabled", aria_label: "Sign-in code, disabled", onchange: |_| {} }
            }
        }
    }
}

#[component]
fn AreaDemos() -> Element {
    let mut about =
        use_signal(|| "A text area grows with its text.\nTry typing more lines.".to_string());
    rsx! {
        Demo { title: "Text area that grows",
            Labelled { label: "Summary", for_id: "g-textarea-field",
                Textarea { value: about(), id: "g-textarea-field", testid: "g-textarea", oninput: move |v: String| about.set(v) }
            }
        }
        Demo { title: "Text area, read-only",
            Labelled { label: "Summary", for_id: "g-textarea-readonly-field",
                Textarea { value: "Read-only text.", readonly: true, id: "g-textarea-readonly-field", testid: "g-textarea-readonly", oninput: |_| {} }
            }
        }
        Demo { title: "Text area, invalid",
            Labelled { label: "Summary", for_id: "g-textarea-invalid-field", error: "Enter some text.",
                Textarea { value: "", invalid: true, id: "g-textarea-invalid-field", placeholder: "Write a short summary", testid: "g-textarea-invalid", oninput: |_| {} }
            }
        }
        Demo { title: "Text area, disabled",
            Labelled { label: "Summary", for_id: "g-textarea-disabled-field",
                Textarea { value: "This text cannot be changed.", disabled: true, id: "g-textarea-disabled-field", testid: "g-textarea-disabled", oninput: |_| {} }
            }
        }
    }
}

#[component]
fn HelperDemos() -> Element {
    rsx! {
        Demo { title: "Loading indicator",
            Loader { demo: true }
        }
        Demo { title: "File field",
            Labelled { label: "Attachment", for_id: "g-file-field",
                FileInput { id: "g-file-field", testid: "g-file", multiple: true, onchange: |_| {} }
            }
        }
        Demo { title: "File field, invalid",
            Labelled { label: "Attachment", for_id: "g-file-invalid-field", error: "Choose a file.",
                FileInput { id: "g-file-invalid-field", testid: "g-file-invalid", invalid: true, onchange: |_| {} }
            }
        }
        Demo { title: "File field, disabled",
            Labelled { label: "Attachment", for_id: "g-file-disabled-field",
                FileInput { id: "g-file-disabled-field", testid: "g-file-disabled", disabled: true, onchange: |_| {} }
            }
        }
    }
}

#[component]
fn TextFieldDemos() -> Element {
    let mut name = use_signal(|| "Ada".to_string());
    rsx! {
        Demo { title: "Text: label, description and a value",
            TextField { label: "Name", value: name(), description: "Shown on the site", placeholder: "Your name", testid: "g-text", oninput: move |v: String| name.set(v) }
        }
        Demo { title: "Text, empty with a placeholder",
            TextField { label: "Name", value: "", placeholder: "Your name", testid: "g-text-empty", oninput: |_| {} }
        }
        Demo { title: "Text, invalid",
            TextField { label: "Name", value: "", placeholder: "Your name", error: "Enter a name.", testid: "g-text-error", oninput: |_| {} }
        }
        Demo { title: "Text, disabled",
            TextField { label: "Name", value: "Ada", disabled: true, testid: "g-text-disabled", oninput: |_| {} }
        }
        Demo { title: "Text with a note and a message",
            TextField { label: "Address", value: "", description: "Where the parcel goes", placeholder: "Street and number", note: "Used only for this order.", error: "Enter an address.", testid: "g-text-note", oninput: |_| {} }
        }
        Demo { title: "Text area with a label and a description",
            TextArea { label: "About", value: "I write about gardens and the birds that visit them.", description: "Two or three lines about you", testid: "g-area", oninput: |_| {} }
        }
    }
}

/// The text box in its typed kinds: each brings the phone the keyboard of its kind.
#[component]
fn TypedDemos() -> Element {
    rsx! {
        Demo { title: "Email address",
            TextField { label: "Email", kind: "email", value: "", placeholder: "name@example.com", testid: "g-email", oninput: |_| {} }
        }
        Demo { title: "Web address",
            TextField { label: "Website", kind: "url", value: "", placeholder: "https://example.com", testid: "g-url", oninput: |_| {} }
        }
        Demo { title: "Phone number",
            TextField { label: "Phone", kind: "tel", value: "", placeholder: "+44 20 7946 0000", testid: "g-tel", oninput: |_| {} }
        }
        Demo { title: "Search",
            TextField { label: "Search", kind: "search", value: "", placeholder: "Search articles", testid: "g-search", oninput: |_| {} }
        }
    }
}

#[component]
pub fn TextSections() -> Element {
    rsx! {
        Section { id: "text", title: "Text box and text area", note: "A labelled text box in each state, with a description and a message.", TextFieldDemos {} }
        Section { id: "typed", title: "Typed text boxes", note: "Email, web address, phone and search: the same box with the keyboard of its kind.", TypedDemos {} }
        Section { id: "tags", title: "Tags and colour", note: "Free-text chips, and a colour typed or picked.", TagDemos {} }
        Section { id: "secrets", title: "Password and code inputs", note: "A password that can be shown; a one-time code in boxes.", SecretDemos {} }
        Section { id: "areas", title: "Text area", note: "A text box of several lines that grows with its text.", AreaDemos {} }
        Section { id: "misc", title: "File field and loading indicator", note: "A file field in each state, and the loading indicator.", HelperDemos {} }
    }
}
