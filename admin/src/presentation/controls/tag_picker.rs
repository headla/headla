//! The `tag-picker` control (admin half): items of another collection linked through a junction (a many-to-many), chosen
//! as tags: chips with a remove button, and a searchable list to add more (the shared multi-select).

use crate::components::MultiSelect;
use crate::i18n::t;
use crate::presentation::prelude::*;
use crate::presentation::shared::many::listed_or_saved;

/// The items of the related collection as chips, added from a searchable list; the form keeps the chosen keys as a list.
#[component]
pub fn TagPickerControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    options: Offered,
) -> Element {
    let chosen = list_of(&value);
    // The chips have no labels yet: none can be taken out, and the list says that it loads (issue #1698).
    let waiting = if matches!(options, Offered::Known(_)) { String::new() } else { t!("common-loading") };
    rsx! {
        MultiSelect {
            options: listed_or_saved(&f, &options, &chosen), value: chosen, testid: "{testid}", aria_label: "{f.field}",
            placeholder: t!("common-add").to_string(), readonly: disabled, select_all: false, waiting,
            onchange: move |l: Vec<String>| onchange.call(list_text(&l)),
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `tag-picker` control.
    TagPicker: "tag-picker"
}

impl ControlView for TagPicker {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, options, disabled, testid, .. } = c.clone();
        labeled(c, rsx! { TagPickerControl { f, value, onchange, testid, disabled, options } })
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("tag-picker", "m2m", serde_json::json!(["1", "3"]))
            .items(&[("1", "news"), ("2", "rust"), ("3", "web")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::press;
    use std::cell::RefCell;

    thread_local!(static SENT: RefCell<Vec<String>> = const { RefCell::new(vec![]) });

    /// The picker on two saved tags, with these choices.
    fn picker(options: Offered) -> Element {
        rsx! {
            TagPickerControl {
                f: FieldInfo::default(), value: "[\"1\",\"3\"]", testid: "tags", disabled: false, options,
                onchange: |v: String| SENT.with_borrow_mut(|s| s.push(v)),
            }
        }
    }

    /// Press everything that answers a click, each on a page of its own: what the picker sent, in order.
    fn sent_by_presses(app: fn() -> Element) -> Vec<String> {
        let _ = (0..).take_while(|nth| press(app, *nth)).count();
        let mut sent = SENT.take();
        sent.sort();
        sent
    }

    // The closest test is `many::tests::saved_tags_are_listed_while_the_choices_are_on_their_way`; it cannot be extended because it is about the
    // options of the picker, and this is about what a press in the drawn picker does (issue #1698).
    #[test]
    fn a_saved_tag_can_be_removed_only_once_its_label_is_there() {
        let nothing: [&str; 0] = [];
        assert_eq!(sent_by_presses(|| picker(Offered::Loading)), nothing);
        let known = || {
            let pair = |v: &str, l: &str| (v.to_string(), l.to_string());
            picker(Offered::Known(vec![pair("1", "news"), pair("3", "web")]))
        };
        assert_eq!(sent_by_presses(known), ["[\"1\"]", "[\"3\"]"]);
    }
}
