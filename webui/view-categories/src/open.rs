/// The sheet that is open over the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Open {
    /// A new category, starting on this group when one is named.
    NewCategory(Option<String>),
    NewGroup,
    Category(String),
    Group(String),
}
