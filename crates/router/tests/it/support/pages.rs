//! Reading a list a page at a time, as a client following `next` does.

use axum::http::{Method, StatusCode};
use serde_json::Value;

use super::TestApp;

/// `path` with `size` and, for a later page, the cursor of the page before.
pub fn page_path(path: &str, size: u32, after: Option<&str>) -> String {
    let joiner = if path.contains('?') { '&' } else { '?' };
    let mut asked = format!("{path}{joiner}size={size}");
    if let Some(after) = after {
        let escaped: String = url::form_urlencoded::byte_serialize(after.as_bytes()).collect();
        asked.push_str(&format!("&after={escaped}"));
    }
    asked
}

/// A page's `next`, when it has one.
pub fn next_of(page: &Value) -> Option<String> {
    page["next"].as_str().map(str::to_owned)
}

pub fn items_of(page: &Value) -> Vec<Value> {
    page["items"].as_array().unwrap().clone()
}

/// The `field` of each row, as text.
pub fn column(rows: &[Value], field: &str) -> Vec<String> {
    let text = |row: &Value| match &row[field] {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    };
    rows.iter().map(text).collect()
}

impl TestApp {
    /// Every page from `after` on, `size` rows at a time: the rows joined and how many pages.
    pub async fn pages_from(
        &self,
        path: &str,
        token: &str,
        size: u32,
        after: Option<String>,
    ) -> (Vec<Value>, usize) {
        let (mut rows, mut pages, mut after) = (Vec::new(), 0, after);
        loop {
            let asked = page_path(path, size, after.as_deref());
            let page = self.api_get(&asked, token).await;
            let items = items_of(&page);
            assert!(items.len() <= size as usize, "{asked}: more than {size}");
            assert!(pages < 100, "{asked}: the pages never end");
            rows.extend(items);
            pages += 1;
            after = next_of(&page);
            if after.is_none() {
                return (rows, pages);
            }
        }
    }

    /// The whole list, read `size` rows at a time.
    pub async fn pages(&self, path: &str, token: &str, size: u32) -> (Vec<Value>, usize) {
        self.pages_from(path, token, size, None).await
    }

    /// Ensures the list refuses a size of none, one above the most allowed and a cursor it
    /// never gave, each as a bad request and never by answering some other page.
    pub async fn ensure_page_checks(&self, path: &str, token: &str, above_max: u32) {
        let never_given = ["nonsense", "3~ab", "99~short", "-1~x", "~"];
        let mut refused = vec![page_path(path, 0, None), page_path(path, above_max, None)];
        refused.extend(never_given.map(|cursor| page_path(path, 1, Some(cursor))));
        refused.push(page_path(path, 1, Some(&"9".repeat(3000))));
        for asked in refused {
            let bad = StatusCode::BAD_REQUEST;
            self.api_refused(Method::GET, &asked, token, None, bad)
                .await;
        }
        let allowed = page_path(path, above_max - 1, None);
        self.api_get(&allowed, token).await;
    }
}
