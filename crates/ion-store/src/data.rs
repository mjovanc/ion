use ion_protocol::{Conversation, MessageStatus};
use serde::{Deserialize, Serialize};

pub(crate) const STORE_VERSION: u16 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoreData {
    pub(crate) version: u16,
    pub(crate) conversations: Vec<Conversation>,
}

impl Default for StoreData {
    fn default() -> Self {
        Self {
            version: STORE_VERSION,
            conversations: Vec::new(),
        }
    }
}

pub(crate) fn recover_interrupted_messages(data: &mut StoreData) -> bool {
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
