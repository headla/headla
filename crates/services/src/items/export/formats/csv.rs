//! `format=csv`: RFC 4180 with a header line of the field names, the cells written by `headla_core::items::csv` (a cell
//! that would run as a formula in a spreadsheet is neutralised; a real negative number in a number field is not).

use super::super::{cell, Column};
use headla_core::items::csv::line;
use serde_json::Value;

headla_core::registry_entry! {
    /// The format.
    Csv: "csv", order 10
}

impl super::ExportFormat for Csv {
    fn media_type(&self) -> &'static str {
        "text/csv; charset=utf-8"
    }

    fn extension(&self) -> &'static str {
        "csv"
    }

    fn head(&self, columns: &[Column]) -> String {
        let names: Vec<String> = columns.iter().map(|c| c.path.clone()).collect();
        line(&names, &[])
    }

    fn rows(&self, columns: &[Column], items: &[Value]) -> String {
        let numeric: Vec<bool> = columns.iter().map(|c| c.numeric).collect();
        items
            .iter()
            .map(|item| {
                let cells: Vec<String> = columns.iter().map(|c| cell(item, &c.path)).collect();
                line(&cells, &numeric)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::ExportFormat;
    use super::*;
    use serde_json::json;

    #[test]
    fn a_header_of_the_field_names_then_a_line_a_row_with_formulas_neutralised() {
        let columns = [
            Column { path: "title".into(), numeric: false },
            Column { path: "views".into(), numeric: true },
            Column { path: "author.name".into(), numeric: false },
        ];
        assert_eq!(ENTRY.head(&columns), "title,views,author.name\r\n");
        let items = [
            json!({"title": "=1+1", "views": -3, "author": {"name": "Mara, A."}}),
            json!({"title": null, "views": 12, "author": null}),
        ];
        assert_eq!(
            ENTRY.rows(&columns, &items),
            "\"'=1+1\",-3,\"Mara, A.\"\r\n,12,\r\n"
        );
        assert_eq!(ENTRY.foot(), "");
    }
}
