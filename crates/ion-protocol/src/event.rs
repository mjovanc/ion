use crate::conversation::ConversationSummary;
use crate::error::ApplicationError;
use crate::identifier::{ConversationId, MessageId, RunId};
use crate::message::ChatMessage;
use crate::version::ProtocolVersion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChatEvent {
    GenerationStarted {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        conversation: ConversationSummary,
        user_message: ChatMessage,
        assistant_message: ChatMessage,
    },
    GenerationDelta {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        conversation_id: ConversationId,
        message_id: MessageId,
        delta: String,
    },
    GenerationCompleted {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        conversation: ConversationSummary,
        message: ChatMessage,
    },
    GenerationCancelled {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        conversation: ConversationSummary,
        message: ChatMessage,
    },
    GenerationFailed {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        conversation_id: ConversationId,
        message: Option<ChatMessage>,
        error: ApplicationError,
    },
}

impl ChatEvent {
    pub fn run_id(&self) -> &RunId {
        match self {
            Self::GenerationStarted { run_id, .. }
            | Self::GenerationDelta { run_id, .. }
            | Self::GenerationCompleted { run_id, .. }
            | Self::GenerationCancelled { run_id, .. }
            | Self::GenerationFailed { run_id, .. } => run_id,
        }
    }
}
