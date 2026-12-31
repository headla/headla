//! Dates and times, once: the calendar arithmetic (`civil`), a moment in UTC read and written as text
//! (`stamp`), an exact moment with any offset (`instant`), the end of a day in a zone (`day_end`), a time zone (`zone`) and the order a locale writes a day in (`date_order`). Pure and wasm-safe, so the admin, the server and the exports agree.
//! Only the clock and the zone of the browser are asked from the platform layer of the admin.

pub mod civil;
pub mod date_order;
pub mod day_end;
pub mod instant;
pub mod stamp;
pub mod zone;
pub mod zones;

pub use civil::{days_in_month, Date, Time};
pub use date_order::DateOrder;
pub use day_end::day_end;
pub use instant::{parse_rfc3339, utc_of, utc_text};
pub use stamp::{
    ago, english, epoch, epoch_of, is_date, iso_of, iso_with_offset, offset_text, parse_iso,
    rfc3339, stamp_of, Stamp,
};
pub use zone::Zone;
