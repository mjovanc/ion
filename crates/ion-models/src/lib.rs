mod error;
mod model;
mod ollama;
mod provider;
mod stream;

pub use error::ModelError;
pub use model::{ChatGenerationRequest, ChatGenerationResponse, ModelMessage, ModelMessageRole};
pub use ollama::OllamaProvider;
pub use provider::ModelProvider;
pub use stream::ModelStreamEvent;
