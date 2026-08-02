use crate::service::AppService;
use ion_models::ModelProvider;
use ion_protocol::{
    AppResult, ApplicationError, LocalRuntimeStatus, ModelDescriptor, ModelSelection,
};
use std::sync::Arc;

impl AppService {
    pub(crate) async fn load_models(&self) -> (Vec<ModelDescriptor>, LocalRuntimeStatus) {
        let mut models = Vec::new();
        let mut reached_provider = false;
        for provider in &self.providers {
            if self
                .policy_guard
                .authorize_model(provider.locality())
                .is_err()
            {
                continue;
            }
            if let Ok(mut provider_models) = provider.list_models().await {
                reached_provider = true;
                models.append(&mut provider_models);
            }
        }
        models.truncate(100);
        let status = if reached_provider {
            LocalRuntimeStatus::Ready
        } else {
            LocalRuntimeStatus::Unavailable {
                safe_message: "Ollama is not running or could not be reached on this device."
                    .to_owned(),
            }
        };
        (models, status)
    }

    pub(crate) fn provider_for(
        &self,
        selection: &ModelSelection,
    ) -> AppResult<Arc<dyn ModelProvider>> {
        let provider = self
            .providers
            .iter()
            .find(|provider| provider.provider_id() == selection.provider_id)
            .cloned()
            .ok_or_else(|| ApplicationError::ModelUnavailable {
                safe_message: "The selected model provider is not configured.".to_owned(),
            })?;
        self.policy_guard.authorize_model(provider.locality())?;
        Ok(provider)
    }
}
