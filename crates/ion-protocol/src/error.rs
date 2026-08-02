use crate::version::ProtocolVersion;
use serde::{Deserialize, Serialize};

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
