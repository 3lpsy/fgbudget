use async_trait::async_trait;
use fgbudget_webui_model::{
    AskInput, AssistantApi, AssistantInfo, Conversation, ConversationDetail, Page, PageRequest,
    Turn,
};

use crate::client::{HttpBackend, Outcome};
use crate::query::segment;
use crate::{Method, Transport};

fn conversation_path(id: &str) -> String {
    format!("/assistant/conversations/{}", segment(id))
}

fn ask(text: &str) -> AskInput {
    AskInput {
        text: text.to_owned(),
    }
}

#[async_trait(?Send)]
impl<T: Transport> AssistantApi for HttpBackend<T> {
    async fn assistant(&self) -> Outcome<AssistantInfo> {
        self.get(self.plain("/assistant")).await
    }

    async fn conversations_page(&self, page: PageRequest) -> Outcome<Page<Conversation>> {
        let path = self
            .scoped("/assistant/conversations/page")
            .with_some("size", page.size.map(|size| size.to_string()))
            .with_some("after", page.after.as_deref());
        self.get(path).await
    }

    async fn conversation(&self, id: &str) -> Outcome<ConversationDetail> {
        self.get(self.scoped(&conversation_path(id))).await
    }

    async fn start_conversation(&self, text: &str) -> Outcome<Turn> {
        let path = self.scoped("/assistant/conversations");
        self.send(Method::Post, path.long(), &ask(text)).await
    }

    async fn take_turn(&self, id: &str, text: &str) -> Outcome<Turn> {
        let path = self.scoped(&format!("{}/turns", conversation_path(id)));
        self.send(Method::Post, path.long(), &ask(text)).await
    }

    async fn stream_turn(
        &self,
        id: Option<&str>,
        text: &str,
        update: std::rc::Rc<dyn Fn(fgbudget_webui_model::TurnUpdate)>,
    ) -> Outcome<Turn> {
        let path = id.map_or_else(
            || "/assistant/conversations".into(),
            |id| format!("{}/turns", conversation_path(id)),
        );
        let request = crate::ApiRequest {
            method: Method::Post,
            is_long: true,
            path: self.scoped(&path).finish(),
            token: self.token.borrow().clone(),
            body: Some(Self::envelope(&ask(text))?),
        };
        let response = self
            .transport
            .assistant_stream(request, update)
            .await
            .map_err(|_| {
                fgbudget_webui_model::BackendError::Unavailable(
                    "The Assistant stream was interrupted".into(),
                )
            })?;
        Self::required(crate::envelope::read(response.status, &response.body)?)
    }

    async fn delete_conversation(&self, id: &str) -> Outcome {
        self.bare(Method::Delete, self.scoped(&conversation_path(id)))
            .await
    }
}
