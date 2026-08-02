use async_trait::async_trait;
use ion_protocol::{ModelDescriptor, ProviderLocality};
use tokio_util::sync::CancellationToken;

use crate::{ChatGenerationRequest, ChatGenerationResponse, ModelError, ModelStreamEvent};

#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;

    fn locality(&self) -> ProviderLocality;

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ModelError>;

    async fn generate(
        &self,
        request: ChatGenerationRequest,
        cancellation: CancellationToken,
        emit: &mut (dyn FnMut(ModelStreamEvent) -> Result<(), ModelError> + Send),
    ) -> Result<ChatGenerationResponse, ModelError>;
}
