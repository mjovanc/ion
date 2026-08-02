use crate::conversation::new_conversation;
use crate::error::store_error;
use crate::service::AppService;
use ion_protocol::{AppResult, AppSnapshot, CURRENT_PROTOCOL_VERSION};

impl AppService {
    pub async fn load_snapshot(&self) -> AppResult<AppSnapshot> {
        let (models, runtime_status) = self.load_models().await;
        let mut conversations = self.store.list().await.map_err(store_error)?;
        if conversations.is_empty() {
            let selected_model = models.first().map(|model| model.selection.clone());
            let conversation = new_conversation(selected_model);
            self.store
                .save(conversation.clone())
                .await
                .map_err(store_error)?;
            conversations.push(conversation.summary.clone());
        }
        conversations.sort_by_key(|item| std::cmp::Reverse(item.updated_at_ms));
        let active_conversation = if let Some(summary) = conversations.first() {
            self.store
                .get(&summary.conversation_id)
                .await
                .map_err(store_error)?
        } else {
            None
        };

        Ok(AppSnapshot {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            conversations,
            active_conversation,
            models,
            runtime_status,
        })
    }
}
