//! The layout of a field in the item form, in the requests of the data model (issue #284).

use super::dto::reset_or;
use headla_services::FieldPatch;
use headla_wire::model_field as shapes;

/// The width, section heading and fold the request names (issue #284); `null` resets one to its default.
pub(super) fn layout_from_meta(meta: &shapes::FieldMetaChange) -> FieldPatch {
    FieldPatch {
        width: reset_or(meta.width.clone()),
        section: reset_or(meta.section.clone()),
        collapsible: meta.collapsible,
        ..FieldPatch::default()
    }
}
