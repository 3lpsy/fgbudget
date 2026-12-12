/// A table of this budget that sync may write, named as the database names it. Only `Schema`
/// makes one, so SQL is never built from a name a peer sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Table<'a> {
    name: &'a str,
}

/// A column of such a table, other than `id`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cell<'a> {
    table: Table<'a>,
    column: &'a str,
}

impl<'a> Table<'a> {
    pub(super) fn new(name: &'a str) -> Self {
        Self { name }
    }

    pub(crate) fn name(&self) -> &'a str {
        self.name
    }

    /// The name as an SQL identifier. Schema names are trusted, and quoted all the same.
    pub(crate) fn quoted(&self) -> String {
        quote(self.name)
    }
}

impl<'a> Cell<'a> {
    pub(super) fn new(table: Table<'a>, column: &'a str) -> Self {
        Self { table, column }
    }

    pub(crate) fn table(&self) -> Table<'a> {
        self.table
    }

    pub(crate) fn quoted_column(&self) -> String {
        quote(self.column)
    }
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
