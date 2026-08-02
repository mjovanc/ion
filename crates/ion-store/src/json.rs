use crate::{
    ConversationStore, StoreError,
    data::{StoreData, recover_interrupted_messages},
    validation::{validate_conversation, validate_store},
};
use async_trait::async_trait;
use ion_protocol::{Conversation, ConversationId, ConversationSummary, MAX_CONVERSATIONS};
use std::path::PathBuf;
use tokio::sync::Mutex;

const MAX_STORE_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Debug)]
pub struct JsonConversationStore {
    path: PathBuf,
    data: Mutex<StoreData>,
}

impl JsonConversationStore {
    pub fn open(path: PathBuf) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|_| StoreError::Unavailable)?;
        }
        let mut data = if path.exists() {
            let metadata = std::fs::metadata(&path).map_err(|_| StoreError::Unavailable)?;
            if metadata.len() > MAX_STORE_BYTES {
                return Err(StoreError::InvalidData);
            }
            let bytes = std::fs::read(&path).map_err(|_| StoreError::Unavailable)?;
            serde_json::from_slice::<StoreData>(&bytes).map_err(|_| StoreError::InvalidData)?
        } else {
            StoreData::default()
        };
        validate_store(data.version, &data.conversations)?;
        if recover_interrupted_messages(&mut data) {
            let bytes = serde_json::to_vec(&data).map_err(|_| StoreError::InvalidData)?;
            std::fs::write(&path, bytes).map_err(|_| StoreError::Unavailable)?;
        }
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    async fn persist(&self, data: &StoreData) -> Result<(), StoreError> {
        let bytes = serde_json::to_vec(data).map_err(|_| StoreError::InvalidData)?;
        if bytes.len() as u64 > MAX_STORE_BYTES {
            return Err(StoreError::LimitReached);
        }
        tokio::fs::write(&self.path, bytes)
            .await
            .map_err(|_| StoreError::Unavailable)
    }
}

#[async_trait]
impl ConversationStore for JsonConversationStore {
    async fn list(&self) -> Result<Vec<ConversationSummary>, StoreError> {
        let data = self.data.lock().await;
        let mut conversations = data
            .conversations
            .iter()
            .map(|conversation| conversation.summary.clone())
            .collect::<Vec<_>>();
        conversations.sort_by_key(|item| std::cmp::Reverse(item.updated_at_ms));
        Ok(conversations)
    }

    async fn get(
        &self,
        conversation_id: &ConversationId,
    ) -> Result<Option<Conversation>, StoreError> {
        let data = self.data.lock().await;
        Ok(data
            .conversations
            .iter()
            .find(|conversation| &conversation.summary.conversation_id == conversation_id)
            .cloned())
    }

    async fn save(&self, conversation: Conversation) -> Result<(), StoreError> {
        validate_conversation(&conversation)?;
        let mut data = self.data.lock().await;
        if let Some(existing) = data
            .conversations
            .iter_mut()
            .find(|stored| stored.summary.conversation_id == conversation.summary.conversation_id)
        {
            *existing = conversation;
        } else {
            if data.conversations.len() >= MAX_CONVERSATIONS {
                return Err(StoreError::LimitReached);
            }
            data.conversations.push(conversation);
        }
        self.persist(&data).await
    }

    async fn delete(&self, conversation_id: &ConversationId) -> Result<bool, StoreError> {
        let mut data = self.data.lock().await;
        let original_len = data.conversations.len();
        data.conversations
            .retain(|conversation| &conversation.summary.conversation_id != conversation_id);
        let deleted = data.conversations.len() != original_len;
        if deleted {
            self.persist(&data).await?;
        }
        Ok(deleted)
    }
}
