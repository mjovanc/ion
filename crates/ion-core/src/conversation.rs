use crate::error::store_error;
use crate::service::AppService;
use crate::time::now_ms;
use crate::validation::{validate_model_selection, validate_protocol};
use ion_protocol::{
    AppResult, ApplicationError, Conversation, ConversationId, ConversationRequest,
    ConversationSummary, CreateConversationRequest, ModelSelection, SetConversationModelRequest,
};

impl AppService {
    pub async fn create_conversation(
        &self,
        request: CreateConversationRequest,
    ) -> AppResult<Conversation> {
        validate_protocol(request.protocol_version)?;
        if let Some(model) = &request.selected_model {
            validate_model_selection(model)?;
            self.provider_for(model)?;
        }
        let conversation = new_conversation(request.selected_model);
        self.store
            .save(conversation.clone())
            .await
            .map_err(store_error)?;
        Ok(conversation)
    }

    pub async fn get_conversation(&self, request: ConversationRequest) -> AppResult<Conversation> {
        validate_protocol(request.protocol_version)?;
        self.store
            .get(&request.conversation_id)
            .await
            .map_err(store_error)?
            .ok_or(ApplicationError::ConversationNotFound)
    }

    pub async fn delete_conversation(&self, request: ConversationRequest) -> AppResult<bool> {
        validate_protocol(request.protocol_version)?;
        self.store
            .delete(&request.conversation_id)
            .await
            .map_err(store_error)
    }

    pub async fn set_conversation_model(
        &self,
        request: SetConversationModelRequest,
    ) -> AppResult<ConversationSummary> {
        validate_protocol(request.protocol_version)?;
        validate_model_selection(&request.selected_model)?;
        self.provider_for(&request.selected_model)?;
        let mut conversation = self
            .store
            .get(&request.conversation_id)
            .await
            .map_err(store_error)?
            .ok_or(ApplicationError::ConversationNotFound)?;
        conversation.summary.selected_model = Some(request.selected_model);
        conversation.summary.updated_at_ms = now_ms();
        self.store
            .save(conversation.clone())
            .await
            .map_err(store_error)?;
        Ok(conversation.summary)
    }
}

pub(crate) fn new_conversation(selected_model: Option<ModelSelection>) -> Conversation {
    let timestamp = now_ms();
    Conversation {
        summary: ConversationSummary {
            conversation_id: ConversationId::new(),
            title: "New conversation".to_owned(),
            selected_model,
            token_usage: Default::default(),
            created_at_ms: timestamp,
            updated_at_ms: timestamp,
        },
        messages: Vec::new(),
    }
}
