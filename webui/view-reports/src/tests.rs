use crate::spans::{span_words, spans};

#[test]
fn a_report_offers_only_the_spans_the_server_reports() {
    assert_eq!(spans(24), [3, 6, 12]);
    assert_eq!(spans(6), [3, 6]);
    assert_eq!(spans(2), [2]);
    assert_eq!(spans(0), [1]);
    assert_eq!(
        (span_words(1), span_words(12)),
        ("1 month".into(), "12 months".into())
    );
}
