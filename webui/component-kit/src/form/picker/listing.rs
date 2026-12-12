/// One thing a picker offers. `group` is the heading it stands under; an option without one
/// (such as "No category") is listed first, above every group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickOption {
    pub value: String,
    pub label: String,
    pub group: String,
}

impl PickOption {
    pub fn new(
        value: impl Into<String>,
        label: impl Into<String>,
        group: impl Into<String>,
    ) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            group: group.into(),
        }
    }
}

impl From<(String, String)> for PickOption {
    fn from((value, label): (String, String)) -> Self {
        Self::new(value, label, "")
    }
}

/// One line of an open picker: a heading, or the option at this index of what it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    Heading(String),
    Option(usize),
}

/// The most recently used options shown above the groups.
const MOST_RECENT: usize = 5;
/// The most options drawn at once; a longer list says to type.
pub(crate) const MOST_ROWS: usize = 60;

fn is_word_prefix(text: &str, query: &str) -> bool {
    text.split(|letter: char| !letter.is_alphanumeric())
        .any(|word| word.starts_with(query))
}

/// How well an option answers what was typed, best first; `None` when it does not. A name
/// beats its group, a start beats the start of a later word, and that beats any substring.
fn rank(option: &PickOption, query: &str) -> Option<u8> {
    let (label, group) = (option.label.to_lowercase(), option.group.to_lowercase());
    let words: Vec<&str> = query.split_whitespace().collect();
    if label.starts_with(query) {
        Some(0)
    } else if words.iter().all(|word| is_word_prefix(&label, word)) {
        Some(1)
    } else if label.contains(query) {
        Some(2)
    } else if words.iter().all(|word| is_word_prefix(&group, word)) {
        Some(3)
    } else if group.contains(query) {
        Some(4)
    } else {
        None
    }
}

/// What an open picker lists. With nothing typed: the ungrouped options, the recently used
/// ones, then every group in the order given. With a query: the matches alone, best first.
pub(crate) fn listed(options: &[PickOption], query: &str, recent: &[String]) -> Vec<Row> {
    let query = query.trim().to_lowercase();
    if !query.is_empty() {
        let mut found: Vec<(u8, usize)> = options
            .iter()
            .enumerate()
            .filter_map(|(index, option)| rank(option, &query).map(|rank| (rank, index)))
            .collect();
        found.sort();
        return found
            .into_iter()
            .map(|(_, index)| Row::Option(index))
            .collect();
    }
    let position = |value: &String| options.iter().position(|option| option.value == *value);
    let mut rows: Vec<Row> = (0..options.len())
        .filter(|index| options[*index].group.is_empty())
        .map(Row::Option)
        .collect();
    let used: Vec<usize> = recent
        .iter()
        .filter_map(position)
        .filter(|index| !options[*index].group.is_empty())
        .take(MOST_RECENT)
        .collect();
    if !used.is_empty() {
        rows.push(Row::Heading("Recent".to_owned()));
        rows.extend(used.into_iter().map(Row::Option));
    }
    let mut groups: Vec<&str> = Vec::new();
    for option in options.iter().filter(|option| !option.group.is_empty()) {
        if !groups.contains(&option.group.as_str()) {
            groups.push(&option.group);
        }
    }
    for group in groups {
        rows.push(Row::Heading(group.to_owned()));
        let members = (0..options.len()).filter(|index| options[*index].group == group);
        rows.extend(members.map(Row::Option));
    }
    rows
}

/// What a picker offers.
pub type Picks = Vec<PickOption>;

/// Options under their groups' names, from `(group, value, label)`.
pub fn picks<G: Into<String>, V: Into<String>, L: Into<String>>(
    grouped: impl IntoIterator<Item = (G, V, L)>,
) -> Picks {
    grouped
        .into_iter()
        .map(|(group, value, label)| PickOption::new(value, label, group))
        .collect()
}

/// `rest` behind one ungrouped choice, such as "No category".
pub fn picks_after(value: &str, label: &str, rest: &[PickOption]) -> Picks {
    std::iter::once(PickOption::new(value, label, ""))
        .chain(rest.iter().cloned())
        .collect()
}
