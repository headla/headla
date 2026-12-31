//! The entries the field types share when several types differ only in their id and order (issue #531): a type whose field
//! has no column, a type whose column holds the id of an item of another collection, a text type and a type written as
//! text cast to its column. Each type keeps its own module in `types/`, whose `ENTRY` is one of these.

use super::types::TypeSql;
use super::value::as_text;
use headla_core::items::search::Shape;
use headla_core::{Entry, Field, FieldType};
use sea_query::{ColumnDef, Expr, ExprTrait};
use serde_json::Value;

/// A type whose field has no column (`m2m`, `o2m`, `o2o-inverse`): what it shows is read from the rows of another collection,
/// so a value never reaches a column. `what` names the field in the error, as in "A many-to-many field".
#[derive(Debug)]
pub struct NoColumn {
    id: &'static str,
    order: u16,
    kind: FieldType,
    what: &'static str,
}

impl NoColumn {
    /// The entry of type `kind` with its id, its place in the list and the name of its field for people.
    pub const fn new(id: &'static str, order: u16, kind: FieldType, what: &'static str) -> Self {
        Self {
            id,
            order,
            kind,
            what,
        }
    }
}

impl Entry for NoColumn {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSql for NoColumn {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn pg_type(&self) -> &'static str {
        "bigint"
    }

    fn column(&self, _c: &mut ColumnDef) {}

    fn typed_value(&self, _v: &Value) -> Result<Expr, String> {
        Err(format!("{} field has no column to write.", self.what))
    }
}

/// A type whose column holds the id of an item of another collection (`m2o`, `o2o`): a whole-number column, written and
/// read as an `integer` (not searched by a term).
#[derive(Debug)]
pub struct IdColumn {
    id: &'static str,
    order: u16,
    kind: FieldType,
}

impl IdColumn {
    /// The entry of type `kind` with its id and its place in the list.
    pub const fn new(id: &'static str, order: u16, kind: FieldType) -> Self {
        Self { id, order, kind }
    }
}

impl Entry for IdColumn {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSql for IdColumn {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn pg_type(&self) -> &'static str {
        super::types::integer::ENTRY.pg_type()
    }

    fn column(&self, c: &mut ColumnDef) {
        super::types::integer::ENTRY.column(c);
    }

    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        super::types::integer::ENTRY.typed_value(v)
    }
}

/// A text type (`string`, `text`): a `text` column on a trigram index, sorted without case. `search` is the condition a term
/// finds the column by, `rank` its weight in the rank of a searched list (issue #29), and a type made with
/// [`TextColumn::full_text`] also has its words searched through a full-text index.
#[derive(Debug)]
pub struct TextColumn {
    id: &'static str,
    order: u16,
    kind: FieldType,
    search: fn(Expr, &str) -> Expr,
    rank: char,
    words: bool,
}

impl TextColumn {
    /// The entry of type `kind` with its id, its place in the list, how a term finds it and its rank weight.
    pub const fn new(
        (id, order, kind): (&'static str, u16, FieldType),
        search: fn(Expr, &str) -> Expr,
        rank: char,
    ) -> Self {
        Self {
            id,
            order,
            kind,
            search,
            rank,
            words: false,
        }
    }

    /// The same entry, with its words searched through a full-text index.
    pub const fn full_text(self) -> Self {
        Self {
            words: true,
            ..self
        }
    }
}

impl Entry for TextColumn {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSql for TextColumn {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn pg_type(&self) -> &'static str {
        "text"
    }

    fn column(&self, c: &mut ColumnDef) {
        c.text();
    }

    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Ok(Expr::val(as_text(v)))
    }

    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        Some((self.search)(col, &term.text))
    }

    fn rank_weight(&self) -> Option<char> {
        Some(self.rank)
    }

    fn full_text(&self) -> bool {
        self.words
    }

    fn trigram(&self) -> bool {
        true
    }

    fn sort_expr(&self, col: Expr) -> Expr {
        Expr::cust_with_exprs("lower($1)", [col])
    }
}

/// A type written as text cast to its column (`dateTime`, `uuid`): `pg` names the column type and the cast, `column` sets it
/// in `CREATE TABLE`, `search` is the condition a term of the search finds the column by, and a type made with
/// [`CastColumn::sorted_as_text`] is sorted by its text.
#[derive(Debug)]
pub struct CastColumn {
    id: &'static str,
    order: u16,
    kind: FieldType,
    pg: &'static str,
    column: fn(&mut ColumnDef) -> &mut ColumnDef,
    search: fn(Expr, &Shape) -> Option<Expr>,
    as_text: bool,
}

impl CastColumn {
    /// The entry of type `kind` with its id, its place in the list, its column type, how the column is made and searched.
    pub const fn new(
        (id, order, kind): (&'static str, u16, FieldType),
        pg: &'static str,
        column: fn(&mut ColumnDef) -> &mut ColumnDef,
        search: fn(Expr, &Shape) -> Option<Expr>,
    ) -> Self {
        Self {
            id,
            order,
            kind,
            pg,
            column,
            search,
            as_text: false,
        }
    }

    /// The same entry, sorted by the text of its column.
    pub const fn sorted_as_text(self) -> Self {
        Self {
            as_text: true,
            ..self
        }
    }
}

impl Entry for CastColumn {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSql for CastColumn {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn pg_type(&self) -> &'static str {
        self.pg
    }

    fn column(&self, c: &mut ColumnDef) {
        (self.column)(c);
    }

    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Ok(Expr::val(as_text(v)).cast_as(self.pg))
    }

    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        (self.search)(col, term)
    }

    fn sort_expr(&self, col: Expr) -> Expr {
        if self.as_text {
            col.cast_as("text")
        } else {
            col
        }
    }
}
