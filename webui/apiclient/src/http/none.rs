use async_trait::async_trait;

use crate::{ApiRequest, ApiResponse, Transport};

/// The host build exists for tests of the mapping; a request made there has nowhere to go.
#[derive(Default)]
pub struct FetchTransport;

#[async_trait(?Send)]
impl Transport for FetchTransport {
    async fn send(&self, _request: ApiRequest) -> Result<ApiResponse, String> {
        Err("the web client runs in a browser only".to_owned())
    }
}
