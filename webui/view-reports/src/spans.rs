/// The spans offered: 3, 6 and 12 months where the server reports that far, else its longest.
pub(crate) fn spans(most: u32) -> Vec<i32> {
    let most = i32::try_from(most).unwrap_or(i32::MAX).max(1);
    let offered: Vec<i32> = [3, 6, 12]
        .into_iter()
        .filter(|span| *span <= most)
        .collect();
    if offered.is_empty() {
        vec![most]
    } else {
        offered
    }
}

pub(crate) fn span_words(months: i32) -> String {
    if months == 1 {
        "1 month".to_owned()
    } else {
        format!("{months} months")
    }
}
