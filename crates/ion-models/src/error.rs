#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("the local model runtime is unavailable")]
    Unavailable,
    #[error("the selected model is unavailable")]
    ModelUnavailable,
    #[error("the model operation was cancelled")]
    Cancelled,
    #[error("the model response was invalid")]
    InvalidResponse,
    #[error("the model response exceeded the output limit")]
    OutputLimitExceeded,
    #[error("the model event could not be delivered")]
    EventSinkUnavailable,
}
