use crate::conversation::{Conversation, ConversationSummary};
use crate::model::{LocalRuntimeStatus, ModelDescriptor};
use crate::version::ProtocolVersion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub protocol_version: ProtocolVersion,
    pub conversations: Vec<ConversationSummary>,
    pub active_conversation: Option<Conversation>,
    pub models: Vec<ModelDescriptor>,
    pub runtime_status: LocalRuntimeStatus,
}
