/// One upstream migration. `file` is upstream's file name; `id` is its leading integer, the value
/// a client stores in `__migrations__`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Migration {
    pub id: i64,
    pub file: &'static str,
    pub change: Change,
}

/// What a migration runs: upstream's SQL text as shipped, or code the client compiles in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Sql(&'static str),
    Code(Code),
}

/// The six migrations upstream wrote in JavaScript, reimplemented in `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    RemoveCache,
    ReportsMoveSelectedCategories,
    CreateDashboardTable,
    Prefs,
    MultipleDashboards,
    AddMessagesPending,
}
