//! The sections of the item form (issue #284): a field with a heading starts a section that runs to the next heading; the fields before the
//! first heading stand in a section with no title. Nothing here draws; the form turns each section into a card with its heading.

use crate::app::state::FieldInfo;

/// One run of fields under a heading (or under none, at the top).
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub title: Option<String>,
    /// Can a person fold the section?
    pub collapsible: bool,
    pub fields: Vec<FieldInfo>,
}

/// Cut the fields of one area into sections: a field with a heading (not only spaces) starts a new one.
pub fn sections(fields: Vec<FieldInfo>) -> Vec<Section> {
    let mut out: Vec<Section> = vec![];
    for f in fields {
        let title = f
            .section
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        match (title, out.last_mut()) {
            (None, Some(last)) => last.fields.push(f),
            (title, _) => {
                let (title, collapsible) = (title.map(str::to_string), f.collapsible);
                out.push(Section {
                    collapsible: title.is_some() && collapsible,
                    title,
                    fields: vec![f],
                });
            }
        }
    }
    out
}

/// The fields the form shows, from all the fields of the model, with the heading of a field the form does not show moved to the next
/// shown field of the same area, so a heading on an automatic field, one the role may not use, or one in the other area still starts
/// its section (issue #284). A shown field with a heading of its own keeps it.
pub fn carry_headings(all: &[FieldInfo], shown: &[FieldInfo]) -> Vec<FieldInfo> {
    // The shown field is taken as the form gives it (the key of a collection shows differently), not as the model has it.
    let kept: std::collections::HashMap<&str, &FieldInfo> =
        shown.iter().map(|f| (f.field.as_str(), f)).collect();
    // The pending heading and fold, one for each area (the writing column and the details rail).
    let mut pending: [Option<(String, bool)>; 2] = [None, None];
    let mut out = vec![];
    for f in all {
        let area = usize::from(f.place != headla_core::Place::Main);
        let title = f
            .section
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let show = kept.get(f.field.as_str()).copied();
        match (title, show) {
            (Some(t), None) => pending[area] = Some((t.to_string(), f.collapsible)),
            (_, None) => {}
            (Some(_), Some(f)) => {
                pending[area] = None;
                out.push(f.clone());
            }
            (None, Some(f)) => {
                let mut f = f.clone();
                if let Some((t, fold)) = pending[area].take() {
                    (f.section, f.collapsible) = (Some(t), fold);
                }
                out.push(f);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::Width;

    fn field(name: &str, section: Option<&str>, collapsible: bool) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            section: section.map(Into::into),
            collapsible,
            ..FieldInfo::default()
        }
    }

    // The closest test is `the_fields_are_split_into_the_writing_column_and_the_details_rail_keeping_the_order_of_the_model` (rows.rs); it
    // cannot be extended, because it splits the fields by area and this cuts one area into sections.
    #[test]
    fn a_heading_starts_a_section_and_the_fields_before_the_first_heading_have_none() {
        let all = vec![
            field("title", None, false),
            field("slug", None, false),
            field("email", Some("Contact"), true),
            field("phone", None, false),
            field("notes", Some("More"), false),
        ];
        fn names(s: &Section) -> Vec<&str> {
            s.fields.iter().map(|f| f.field.as_str()).collect()
        }
        let got = sections(all);
        assert_eq!(got.len(), 3);
        assert_eq!(
            (got[0].title.as_deref(), names(&got[0])),
            (None, vec!["title", "slug"])
        );
        assert_eq!(
            (got[1].title.as_deref(), got[1].collapsible, names(&got[1])),
            (Some("Contact"), true, vec!["email", "phone"])
        );
        assert_eq!(
            (got[2].title.as_deref(), got[2].collapsible, names(&got[2])),
            (Some("More"), false, vec!["notes"])
        );
        // A form whose first field has a heading has no section without a title; a form with no heading is one section.
        assert_eq!(sections(vec![field("a", Some("A"), false)]).len(), 1);
        assert_eq!(
            sections(vec![field("a", None, false), field("b", None, false)]).len(),
            1
        );
        assert!(sections(vec![]).is_empty());
        // A heading of only spaces starts nothing.
        assert_eq!(
            sections(vec![field("a", None, false), field("b", Some("  "), false)]).len(),
            1
        );
    }

    // The closest test is `a_heading_starts_a_section_and_the_fields_before_the_first_heading_have_none` above; it cannot be extended,
    // because it starts from the shown fields and this starts from all the fields of the model.
    #[test]
    fn the_heading_of_a_field_the_form_does_not_show_goes_to_the_next_shown_field_of_its_area() {
        let mut hidden = field("created", Some("Dates"), true);
        hidden.place = headla_core::Place::Details;
        let mut rail = field("status", None, false);
        rail.place = headla_core::Place::Details;
        let all = vec![
            field("title", None, false),
            field("auto", Some("Contact"), true),
            hidden,
            field("email", None, false),
            rail,
            field("phone", Some("Own"), false),
        ];
        let show: Vec<FieldInfo> = all
            .iter()
            .filter(|f| f.field != "auto" && f.field != "created")
            .cloned()
            .collect();
        let got = carry_headings(&all, &show);
        let at = |n: &str| {
            got.iter()
                .find(|f| f.field == n)
                .map(|f| (f.section.clone(), f.collapsible))
        };
        assert_eq!(at("title"), Some((None, false)));
        assert_eq!(
            at("email"),
            Some((Some("Contact".into()), true)),
            "the main area's heading lands on its next shown field"
        );
        assert_eq!(
            at("status"),
            Some((Some("Dates".into()), true)),
            "the rail keeps its own heading, apart from the main area"
        );
        assert_eq!(
            at("phone"),
            Some((Some("Own".into()), false)),
            "a heading of its own is kept"
        );
        assert!(at("auto").is_none() && at("created").is_none());
    }

    // The closest test is `only_a_field_beside_one_with_a_help_text_gets_its_room` (rows.rs); it cannot be extended, because it takes slots
    // that are already wide or not, and this decides that from the width a field names or, with none, from its control.
    #[test]
    fn a_field_takes_the_width_it_names_else_the_one_its_control_needs() {
        let mut f = FieldInfo {
            control: "text".into(),
            ..FieldInfo::default()
        };
        assert!(!super::super::rows::wide(&f), "a short text is half a row");
        f.control = "long-text".into();
        assert!(super::super::rows::wide(&f), "a long text is the whole row");
        f.width = Some(Width::Half);
        assert!(
            !super::super::rows::wide(&f),
            "the width a field names wins"
        );
        f.control = "text".into();
        f.width = Some(Width::Full);
        assert!(super::super::rows::wide(&f));
    }
}
