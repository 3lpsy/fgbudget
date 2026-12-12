/// `120 rules` when all are shown, `The first 50` when the list goes on.
pub(crate) fn count_line(shown: usize, has_more: bool) -> String {
    match (shown, has_more) {
        (_, true) => format!("The first {shown}"),
        (1, false) => "1 rule".to_owned(),
        _ => format!("{shown} rules"),
    }
}
