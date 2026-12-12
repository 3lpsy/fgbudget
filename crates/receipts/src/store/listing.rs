use roxmltree::{Document, Node, ParsingOptions};

use crate::store::StoreError;
use crate::store::key::ensure_key;

// A page holds at most 1000 keys of about a dozen nodes each.
const MAX_XML_NODES: u32 = 100_000;

/// One object of the inbound prefix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectRef {
    pub key: String,
    /// As listed; `get` enforces its own limit whatever this says.
    pub size: u64,
}

/// What one bounded listing found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    pub objects: Vec<ObjectRef>,
    /// More keys remain beyond the page limit; the next run sees them.
    pub is_truncated: bool,
    /// Keys left out because they are folder markers or not plain keys.
    pub skipped: usize,
}

pub(crate) struct Page {
    pub(crate) objects: Vec<ObjectRef>,
    pub(crate) skipped: usize,
    pub(crate) next_token: Option<String>,
}

/// Reads one `ListObjectsV2` answer. The XML is the store's, but nothing in it is trusted:
/// no DTD, a node limit, and every key is checked against the prefix again.
pub(crate) fn parse_page(body: &[u8], prefix: &str) -> Result<Page, StoreError> {
    let text = std::str::from_utf8(body).map_err(|_| StoreError::Malformed("not UTF-8"))?;
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_XML_NODES,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(text, options)
        .map_err(|_| StoreError::Malformed("not XML"))?;
    let root = document.root_element();
    if !root.has_tag_name("ListBucketResult") {
        return Err(StoreError::Malformed("not a bucket listing"));
    }
    let mut page = Page {
        objects: Vec::new(),
        skipped: 0,
        next_token: None,
    };
    for contents in root.children().filter(|node| node.has_tag_name("Contents")) {
        let key =
            child_text(contents, "Key").ok_or(StoreError::Malformed("an object has no key"))?;
        let size = child_text(contents, "Size")
            .and_then(|size| size.trim().parse::<u64>().ok())
            .ok_or(StoreError::Malformed("an object has no size"))?;
        if ensure_key(key, prefix).is_ok() {
            page.objects.push(ObjectRef {
                key: key.to_owned(),
                size,
            });
        } else {
            page.skipped += 1;
        }
    }
    let is_truncated = child_text(root, "IsTruncated").is_some_and(|flag| flag.trim() == "true");
    if is_truncated {
        let token = child_text(root, "NextContinuationToken")
            .filter(|token| !token.is_empty())
            .ok_or(StoreError::Malformed("a truncated listing has no token"))?;
        page.next_token = Some(token.to_owned());
    }
    Ok(page)
}

fn child_text<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.children()
        .find(|child| child.has_tag_name(name))
        .and_then(|child| child.text())
}
