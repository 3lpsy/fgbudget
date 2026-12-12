use serde::Serialize;
use serde_json::{Map, Value as Json, json};

use crate::version::Era;

/// A request's id, given back as it came: a string or an integer, never anything else.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Id {
    Number(i64),
    Text(String),
}

/// Who answers, as every modern result names it.
#[derive(Debug, Clone, Copy)]
pub struct ServerInfo {
    pub name: &'static str,
    pub version: &'static str,
}

impl ServerInfo {
    pub(crate) fn json(self) -> Json {
        json!({ "name": self.name, "version": self.version })
    }
}

/// What the endpoint sends: a status and, but for an accepted notification, a JSON body.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub status: u16,
    pub body: Option<Json>,
}

impl Answer {
    /// A notification or a response, taken: 202 with no body.
    pub fn accepted() -> Self {
        Self {
            status: 202,
            body: None,
        }
    }

    /// A request's result. A modern one also says it is complete and who answered.
    pub fn result(id: &Id, era: Era, server: ServerInfo, mut result: Map<String, Json>) -> Self {
        if era == Era::Modern {
            result.insert("resultType".to_owned(), json!("complete"));
            let meta = json!({ "io.modelcontextprotocol/serverInfo": server.json() });
            result.insert("_meta".to_owned(), meta);
        }
        Self {
            status: 200,
            body: Some(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
        }
    }

    /// An error. Without an id it answers a message whose id could not be read, or that was
    /// refused before it was.
    pub fn error(
        status: u16,
        id: Option<&Id>,
        code: i64,
        message: &str,
        data: Option<Json>,
    ) -> Self {
        let mut error = json!({ "code": code, "message": message });
        if let (Json::Object(map), Some(data)) = (&mut error, data) {
            map.insert("data".to_owned(), data);
        }
        let mut body = json!({ "jsonrpc": "2.0", "error": error });
        if let (Json::Object(map), Some(id)) = (&mut body, id) {
            map.insert("id".to_owned(), json!(id));
        }
        Self {
            status,
            body: Some(body),
        }
    }
}
