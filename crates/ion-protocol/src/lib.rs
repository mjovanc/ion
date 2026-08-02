mod app;
mod conversation;
mod error;
mod event;
mod identifier;
mod limits;
mod message;
mod model;
mod request;
mod version;

pub use app::AppSnapshot;
pub use conversation::{Conversation, ConversationSummary};
pub use error::{AppResult, ApplicationError};
pub use event::ChatEvent;
pub use identifier::{ConversationId, MessageId, RunId};
pub use limits::{
    MAX_CONVERSATIONS, MAX_MESSAGE_CHARACTERS, MAX_MESSAGES_PER_CONVERSATION,
    MAX_MODEL_IDENTIFIER_CHARACTERS, MAX_PROMPT_CHARACTERS,
};
pub use message::{ChatMessage, MessageRole, MessageStatus, TokenUsage};
pub use model::{LocalRuntimeStatus, ModelDescriptor, ModelSelection, ProviderLocality};
pub use request::{
    CancelChatRunResponse, ConversationRequest, CreateConversationRequest,
    SetConversationModelRequest, StartChatRunRequest, StartChatRunResponse,
};
pub use version::{CURRENT_PROTOCOL_VERSION, ProtocolVersion};
