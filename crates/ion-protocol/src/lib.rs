use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use uuid::Uuid;

pub const CURRENT_PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion(1);
pub const MAX_PROMPT_CHARACTERS: usize = 16_000;
pub const MAX_MESSAGE_CHARACTERS: usize = 100_000;
pub const MAX_CONVERSATIONS: usize = 100;
pub const MAX_MESSAGES_PER_CONVERSATION: usize = 500;
pub const MAX_MODEL_IDENTIFIER_CHARACTERS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProtocolVersion(pub u16);

impl Default for ProtocolVersion {
    fn default() -> Self {
        CURRENT_PROTOCOL_VERSION
    }
}

macro_rules! identifier {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(Uuid);

        impl $name {
            pub fn new() -> Self {
                Self(Uuid::new_v4())
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                Display::fmt(&self.0, formatter)
            }
        }
    };
}

identifier!(ConversationId);
identifier!(MessageId);
identifier!(RunId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderLocality {
    LocalLoopback,
    Remote,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModelSelection {
    pub provider_id: String,
    pub model_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub selection: ModelSelection,
    pub display_name: String,
    pub locality: ProviderLocality,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl TokenUsage {
    pub const fn total_tokens(self) -> u64 {
        self.input_tokens.saturating_add(self.output_tokens)
    }

    pub fn add(&mut self, other: Self) {
        self.input_tokens = self.input_tokens.saturating_add(other.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(other.output_tokens);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageStatus {
    Complete,
    Streaming,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub message_id: MessageId,
    pub role: MessageRole,
    pub content: String,
    pub status: MessageStatus,
    pub token_usage: Option<TokenUsage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub conversation_id: ConversationId,
    pub title: String,
    pub selected_model: Option<ModelSelection>,
    pub token_usage: TokenUsage,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub summary: ConversationSummary,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LocalRuntimeStatus {
    Ready,
    Unavailable { safe_message: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub protocol_version: ProtocolVersion,
    pub conversations: Vec<ConversationSummary>,
    pub active_conversation: Option<Conversation>,
    pub models: Vec<ModelDescriptor>,
    pub runtime_status: LocalRuntimeStatus,
}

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApplicationError {
    #[error("the request cannot be run: {message}")]
    InvalidRequest { message: String },
    #[error("protocol version {received:?} is unsupported")]
    UnsupportedProtocol { received: ProtocolVersion },
    #[error("the conversation was not found")]
    ConversationNotFound,
    #[error("select a model before sending a message")]
    ModelNotSelected,
    #[error("the selected local model is unavailable")]
    ModelUnavailable { safe_message: String },
    #[error("the selected model connection is not permitted")]
    ModelConnectionDenied,
    #[error("the local conversation store is unavailable")]
    StoreUnavailable { safe_message: String },
    #[error("a generation is already active")]
    RunAlreadyActive,
    #[error("an internal application error occurred")]
    Internal { safe_message: String },
}

pub type AppResult<T> = Result<T, ApplicationError>;
