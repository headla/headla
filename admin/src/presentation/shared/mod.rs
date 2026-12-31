//! What the views of the entries share: the form around an editor (`form`), the readers of options and
//! of the list values (`opts`), the sentences and diagrams of the relation recipes (`relation`), the three date controls (`dates`), the pure parts of formats (`values`), the swatch of a colour (`swatch`), the editor of the file and image controls (`files`), the badge and the cells that every format falls back on (`cells`).

pub mod badge;
pub mod cells;
pub mod dates;
pub mod draft;
pub mod files;
mod form;
pub mod many;
mod offered;
pub mod opts;
mod own_zone;
pub mod relation;
pub mod swatch;
mod unread;
pub mod values;

pub use badge::ValueBadge;
pub use cells::{exact_number, exact_number_cell, number_cell, plain_cell, related_label, spoken};
pub use form::{labeled, labeled_for, labeled_with, Ctl, Heading};
pub use offered::Offered;
pub use opts::{
    choice_opts, in_a_row, kept, list_of, list_text, max_choices, sample_list, writing_hint,
    TextOptions,
};
pub use own_zone::{ChangeZone, OwnZone};
pub use swatch::{colour_code, colour_of_field, ColourSwatch};
pub use unread::{held, refused_note, unread};
