use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub tool_id: String,
    pub display_name: String,
    pub side_effect: ToolSideEffect,
    pub data_access: Vec<ToolDataAccess>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolSideEffect {
    ReadOnly,
    ReversibleWrite,
    IrreversibleWrite,
    Network,
    CodeExecution,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolDataAccess {
    None,
    Conversation,
    Evidence,
    LocalFiles,
    Network,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolInvocation {
    pub tool_id: String,
    pub arguments_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolOutput {
    pub content: String,
    pub is_untrusted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("the requested tool is unavailable")]
    Unavailable,
    #[error("the tool arguments are invalid")]
    InvalidArguments,
    #[error("the tool operation was cancelled")]
    Cancelled,
    #[error("the tool operation is not permitted")]
    PermissionDenied,
}

#[async_trait]
pub trait ToolRuntime: Send + Sync {
    fn definition(&self) -> ToolDefinition;

    async fn invoke(
        &self,
        invocation: ToolInvocation,
        cancellation: CancellationToken,
    ) -> Result<ToolOutput, ToolError>;
}
