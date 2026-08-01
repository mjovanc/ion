use async_trait::async_trait;
use futures_util::StreamExt;
use ion_protocol::{
    MAX_MESSAGE_CHARACTERS, ModelDescriptor, ModelSelection, ProviderLocality, TokenUsage,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

const OLLAMA_PROVIDER_ID: &str = "ollama";
const OLLAMA_BASE_URL: &str = "http://127.0.0.1:11434";
const MAX_STREAM_BUFFER_BYTES: usize = 256 * 1024;
const MAX_MODELS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelMessage {
    pub role: ModelMessageRole,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelMessageRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatGenerationRequest {
    pub model: ModelSelection,
    pub messages: Vec<ModelMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelStreamEvent {
    TextDelta(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatGenerationResponse {
    pub text: String,
    pub token_usage: TokenUsage,
}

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

#[derive(Debug, Clone)]
pub struct OllamaProvider {
    client: reqwest::Client,
}

impl OllamaProvider {
    pub fn local() -> Result<Self, ModelError> {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ModelError::Unavailable)?;
        Ok(Self { client })
    }
}

#[async_trait]
impl ModelProvider for OllamaProvider {
    fn provider_id(&self) -> &'static str {
        OLLAMA_PROVIDER_ID
    }

    fn locality(&self) -> ProviderLocality {
        ProviderLocality::LocalLoopback
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ModelError> {
        let response = self
            .client
            .get(format!("{OLLAMA_BASE_URL}/api/tags"))
            .timeout(Duration::from_secs(4))
            .send()
            .await
            .map_err(|_| ModelError::Unavailable)?
            .error_for_status()
            .map_err(|_| ModelError::Unavailable)?;
        let payload = response
            .json::<OllamaTagsResponse>()
            .await
            .map_err(|_| ModelError::InvalidResponse)?;

        let mut models = payload
            .models
            .into_iter()
            .take(MAX_MODELS)
            .map(|model| ModelDescriptor {
                display_name: model.name.clone(),
                selection: ModelSelection {
                    provider_id: OLLAMA_PROVIDER_ID.to_owned(),
                    model_id: model.name,
                },
                locality: ProviderLocality::LocalLoopback,
            })
            .collect::<Vec<_>>();
        models.sort_by(|left, right| left.display_name.cmp(&right.display_name));
        Ok(models)
    }

    async fn generate(
        &self,
        request: ChatGenerationRequest,
        cancellation: CancellationToken,
        emit: &mut (dyn FnMut(ModelStreamEvent) -> Result<(), ModelError> + Send),
    ) -> Result<ChatGenerationResponse, ModelError> {
        if request.model.provider_id != OLLAMA_PROVIDER_ID || request.model.model_id.is_empty() {
            return Err(ModelError::ModelUnavailable);
        }

        let body = OllamaChatRequest {
            model: request.model.model_id,
            messages: request.messages,
            stream: true,
        };
        let send = self
            .client
            .post(format!("{OLLAMA_BASE_URL}/api/chat"))
            .json(&body)
            .send();
        let response = tokio::select! {
            () = cancellation.cancelled() => return Err(ModelError::Cancelled),
            result = send => result.map_err(|_| ModelError::Unavailable)?,
        };
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ModelError::ModelUnavailable);
        }
        let response = response
            .error_for_status()
            .map_err(|_| ModelError::Unavailable)?;

        let mut stream = response.bytes_stream();
        let mut buffer = Vec::<u8>::new();
        let mut output = String::new();
        let mut pending_delta = String::new();
        let mut usage = TokenUsage::default();
        let mut saw_done = false;
        let mut event_interval = tokio::time::interval(Duration::from_millis(50));
        event_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            let next = tokio::select! {
                () = cancellation.cancelled() => {
                    flush_delta(&mut pending_delta, emit)?;
                    return Err(ModelError::Cancelled);
                }
                _ = event_interval.tick() => {
                    flush_delta(&mut pending_delta, emit)?;
                    continue;
                }
                item = stream.next() => item,
            };
            let Some(chunk) = next else {
                break;
            };
            let chunk = chunk.map_err(|_| ModelError::Unavailable)?;
            buffer.extend_from_slice(&chunk);
            if buffer.len() > MAX_STREAM_BUFFER_BYTES {
                return Err(ModelError::InvalidResponse);
            }

            while let Some(newline) = buffer.iter().position(|byte| *byte == b'\n') {
                let line = buffer.drain(..=newline).collect::<Vec<_>>();
                if let Some(delta) =
                    process_ollama_line(&line, &mut output, &mut usage, &mut saw_done)?
                {
                    pending_delta.push_str(&delta);
                }
            }
        }

        if !buffer.is_empty()
            && let Some(delta) =
                process_ollama_line(&buffer, &mut output, &mut usage, &mut saw_done)?
        {
            pending_delta.push_str(&delta);
        }
        flush_delta(&mut pending_delta, emit)?;
        if output.is_empty() || !saw_done {
            return Err(ModelError::InvalidResponse);
        }

        Ok(ChatGenerationResponse {
            text: output,
            token_usage: usage,
        })
    }
}

fn process_ollama_line(
    line: &[u8],
    output: &mut String,
    usage: &mut TokenUsage,
    saw_done: &mut bool,
) -> Result<Option<String>, ModelError> {
    let line = line
        .strip_suffix(b"\n")
        .unwrap_or(line)
        .strip_suffix(b"\r")
        .unwrap_or(line);
    if line.is_empty() {
        return Ok(None);
    }
    let chunk =
        serde_json::from_slice::<OllamaChatChunk>(line).map_err(|_| ModelError::InvalidResponse)?;
    if chunk.error.is_some() {
        return Err(ModelError::ModelUnavailable);
    }
    let delta = if let Some(message) = chunk.message
        && !message.content.is_empty()
    {
        if output
            .chars()
            .count()
            .saturating_add(message.content.chars().count())
            > MAX_MESSAGE_CHARACTERS
        {
            return Err(ModelError::OutputLimitExceeded);
        }
        output.push_str(&message.content);
        Some(message.content)
    } else {
        None
    };
    if chunk.done {
        *saw_done = true;
        usage.input_tokens = chunk.prompt_eval_count.unwrap_or(0);
        usage.output_tokens = chunk.eval_count.unwrap_or(0);
    }
    Ok(delta)
}

fn flush_delta(
    pending_delta: &mut String,
    emit: &mut (dyn FnMut(ModelStreamEvent) -> Result<(), ModelError> + Send),
) -> Result<(), ModelError> {
    if !pending_delta.is_empty() {
        emit(ModelStreamEvent::TextDelta(std::mem::take(pending_delta)))?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
struct OllamaChatRequest {
    model: String,
    messages: Vec<ModelMessage>,
    stream: bool,
}

#[derive(Debug, Deserialize)]
struct OllamaTagsResponse {
    models: Vec<OllamaModel>,
}

#[derive(Debug, Deserialize)]
struct OllamaModel {
    name: String,
}

#[derive(Debug, Deserialize)]
struct OllamaChatChunk {
    message: Option<OllamaChatMessage>,
    #[serde(default)]
    done: bool,
    prompt_eval_count: Option<u64>,
    eval_count: Option<u64>,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OllamaChatMessage {
    content: String,
}
