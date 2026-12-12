//! Words the model writes for a person.

use fgbudget_webui_model::size_words;

#[test]
fn a_size_reads_in_the_largest_unit_that_fits() {
    assert_eq!(size_words(900), "900 B");
    assert_eq!(size_words(12_800), "12 KB");
    assert_eq!(size_words(1_500_000), "1.4 MB");
}
