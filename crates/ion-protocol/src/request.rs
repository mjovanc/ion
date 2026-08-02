use crate::identifier::{ConversationId, RunId};
use crate::model::ModelSelection;
use crate::version::ProtocolVersion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateConversationRequest {
    pub protocol_version: ProtocolVersion,
    pub selected_model: Option<ModelSelection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationRequest {
    pub protocol_version: ProtocolVersion,
    pub conversation_id: ConversationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetConversationModelRequest {
    pub protocol_version: ProtocolVersion,
    pub conversation_id: ConversationId,
    pub selected_model: ModelSelection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartChatRunRequest {
    pub protocol_version: ProtocolVersion,
    pub conversation_id: ConversationId,
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartChatRunResponse {
    pub run_id: RunId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelChatRunResponse {
    pub cancelled: bool,
    pub run_id: Option<RunId>,
}
