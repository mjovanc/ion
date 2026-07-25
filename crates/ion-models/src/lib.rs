use async_trait::async_trait;
use ion_protocol::ProviderLocality;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelCapabilities {
    pub text_generation: bool,
    pub streaming: bool,
    pub structured_output: bool,
    pub tool_calling: bool,
    pub vision: bool,
    pub embeddings: bool,
    pub reranking: bool,
    pub maximum_context_tokens: u32,
    pub concurrency: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDescriptor {
    pub provider_id: String,
    pub model_id: String,
    pub locality: ProviderLocality,
    pub capabilities: ModelCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMessage {
    pub role: ModelMessageRole,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelMessageRole {
    System,
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationRequest {
    pub messages: Vec<ModelMessage>,
    pub maximum_output_tokens: u32,
    pub require_structured_output: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationResponse {
    pub text: String,
    pub finish_reason: GenerationFinishReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenerationFinishReason {
    Completed,
    LengthLimit,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    TextGeneration,
    Streaming,
    StructuredOutput,
    ToolCalling,
    Vision,
    Embeddings,
    Reranking,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("the required model capability is unavailable")]
    CapabilityUnavailable { capability: ModelCapability },
    #[error("the model provider is unavailable")]
    Unavailable,
    #[error("the model operation was cancelled")]
    Cancelled,
    #[error("the model response was invalid")]
    InvalidResponse,
}

#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn descriptor(&self) -> ModelDescriptor;

    async fn generate(
        &self,
        request: GenerationRequest,
        cancellation: CancellationToken,
    ) -> Result<GenerationResponse, ModelError>;
}
