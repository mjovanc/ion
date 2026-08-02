use crate::StoreError;
use async_trait::async_trait;
use ion_protocol::{Conversation, ConversationId, ConversationSummary};

#[async_trait]
pub trait ConversationStore: Send + Sync {
    async fn list(&self) -> Result<Vec<ConversationSummary>, StoreError>;

    async fn get(
        &self,
        conversation_id: &ConversationId,
    ) -> Result<Option<Conversation>, StoreError>;

    async fn save(&self, conversation: Conversation) -> Result<(), StoreError>;

    async fn delete(&self, conversation_id: &ConversationId) -> Result<bool, StoreError>;
}
