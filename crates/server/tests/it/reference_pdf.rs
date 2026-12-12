use fgbudget_reference_pdf::{Error, MAX_BYTES, SUPPORTED, extract, reserve};
use std::path::Path;

async fn extract_file(input: &[u8], max_chars: usize) -> Result<String, Error> {
    let executable = Path::new(env!("CARGO_BIN_EXE_fgbudget-server"));
    extract(reserve()?, executable, input.to_vec(), max_chars).await
}

#[tokio::test]
async fn the_confined_child_reads_selectable_text_and_refuses_unsupported_documents() {
    if !SUPPORTED {
        assert!(matches!(reserve(), Err(Error::Unavailable)));
        return;
    }
    let permit = reserve().unwrap();
    assert!(matches!(reserve(), Err(Error::Busy)));
    drop(permit);
    let order = include_bytes!("../../../reference-pdf/fixtures/order.pdf");
    let scan = include_bytes!("../../../reference-pdf/fixtures/scan.pdf");
    let protected = include_bytes!("../../../reference-pdf/fixtures/protected.pdf");
    let open_protected = include_bytes!("../../../reference-pdf/fixtures/restricted.pdf");
    let pages = include_bytes!("../../../reference-pdf/fixtures/pages.pdf");
    assert_eq!(
        extract_file(order, 100).await.unwrap().trim(),
        "Harbor Books order"
    );
    assert_eq!(extract_file(scan, 100).await, Err(Error::NoText));
    assert_eq!(extract_file(protected, 100).await, Err(Error::Invalid));
    assert_eq!(extract_file(open_protected, 100).await, Err(Error::Invalid));
    assert_eq!(extract_file(pages, 100).await, Err(Error::TooLarge));
    assert_eq!(extract_file(order, 5).await, Err(Error::TooLarge));
    assert_eq!(extract_file(b"%PDF-1.4\n", 100).await, Err(Error::Invalid));
    assert!(extract_file(&vec![0; MAX_BYTES + 1], 100).await.is_err());
}
