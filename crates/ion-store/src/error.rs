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
