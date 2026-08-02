use async_trait::async_trait;
use ion_protocol::{
    Conversation, ConversationId, ConversationSummary, MAX_CONVERSATIONS, MAX_MESSAGE_CHARACTERS,
    MAX_MESSAGES_PER_CONVERSATION, MAX_MODEL_IDENTIFIER_CHARACTERS, MessageStatus,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::sync::Mutex;

const STORE_VERSION: u16 = 1;
const MAX_STORE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_TITLE_CHARACTERS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("the local conversation store is unavailable")]
    Unavailable,
    #[error("the conversation was not found")]
    NotFound,
    #[error("the conversation store limit was reached")]
    LimitReached,
    #[error("the stored conversation data is invalid")]
    InvalidData,
}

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
        validate_store(&data)?;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoreData {
    version: u16,
    conversations: Vec<Conversation>,
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            conversations: Vec::new(),
        }
    }
}

fn validate_store(data: &StoreData) -> Result<(), StoreError> {
    if data.version != STORE_VERSION || data.conversations.len() > MAX_CONVERSATIONS {
        return Err(StoreError::InvalidData);
    }
    data.conversations
        .iter()
        .try_for_each(validate_conversation)
}

fn validate_conversation(conversation: &Conversation) -> Result<(), StoreError> {
    if conversation.summary.title.chars().count() > MAX_TITLE_CHARACTERS
        || conversation.messages.len() > MAX_MESSAGES_PER_CONVERSATION
    {
        return Err(StoreError::LimitReached);
    }
    if let Some(model) = &conversation.summary.selected_model
        && (invalid_identifier(&model.provider_id) || invalid_identifier(&model.model_id))
    {
        return Err(StoreError::InvalidData);
    }
    if conversation
        .messages
        .iter()
        .any(|message| message.content.chars().count() > MAX_MESSAGE_CHARACTERS)
    {
        return Err(StoreError::LimitReached);
    }
    Ok(())
}

fn invalid_identifier(value: &str) -> bool {
    value.is_empty()
        || value.chars().count() > MAX_MODEL_IDENTIFIER_CHARACTERS
        || value.chars().any(char::is_control)
}

fn recover_interrupted_messages(data: &mut StoreData) -> bool {
    let mut changed = false;
    for conversation in &mut data.conversations {
        for message in &mut conversation.messages {
            if message.status == MessageStatus::Streaming {
                message.status = MessageStatus::Cancelled;
                changed = true;
            }
        }
    }
    changed
}
