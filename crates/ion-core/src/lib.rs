use ion_models::{
    ChatGenerationRequest, ModelError, ModelMessage, ModelMessageRole, ModelProvider,
    ModelStreamEvent,
};
use ion_protocol::{
    AppResult, AppSnapshot, ApplicationError, CURRENT_PROTOCOL_VERSION, ChatEvent, ChatMessage,
    Conversation, ConversationId, ConversationRequest, ConversationSummary,
    CreateConversationRequest, LocalRuntimeStatus, MAX_MESSAGES_PER_CONVERSATION,
    MAX_MODEL_IDENTIFIER_CHARACTERS, MAX_PROMPT_CHARACTERS, MessageId, MessageRole, MessageStatus,
    ModelDescriptor, ModelSelection, ProtocolVersion, RunId, SetConversationModelRequest,
    StartChatRunRequest,
};
use ion_security::PolicyGuard;
use ion_store::{ConversationStore, StoreError};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct AppService {
    store: Arc<dyn ConversationStore>,
    providers: Vec<Arc<dyn ModelProvider>>,
    policy_guard: PolicyGuard,
}

#[derive(Clone)]
pub struct PreparedChatRun {
    run_id: RunId,
    conversation: Conversation,
    user_message: ChatMessage,
    assistant_message: ChatMessage,
    provider: Arc<dyn ModelProvider>,
    generation_request: Option<ChatGenerationRequest>,
}

impl AppService {
    pub fn new(store: Arc<dyn ConversationStore>, providers: Vec<Arc<dyn ModelProvider>>) -> Self {
        Self {
            store,
            providers,
            policy_guard: PolicyGuard,
        }
    }

    pub async fn load_snapshot(&self) -> AppResult<AppSnapshot> {
        let (models, runtime_status) = self.load_models().await;
        let mut conversations = self.store.list().await.map_err(store_error)?;
        if conversations.is_empty() {
            let selected_model = models.first().map(|model| model.selection.clone());
            let conversation = new_conversation(selected_model);
            self.store
                .save(conversation.clone())
                .await
                .map_err(store_error)?;
            conversations.push(conversation.summary.clone());
        }
        conversations.sort_by_key(|item| std::cmp::Reverse(item.updated_at_ms));
        let active_conversation = if let Some(summary) = conversations.first() {
            self.store
                .get(&summary.conversation_id)
                .await
                .map_err(store_error)?
        } else {
            None
        };

        Ok(AppSnapshot {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            conversations,
            active_conversation,
            models,
            runtime_status,
        })
    }

    pub async fn create_conversation(
        &self,
        request: CreateConversationRequest,
    ) -> AppResult<Conversation> {
        validate_protocol(request.protocol_version)?;
        if let Some(model) = &request.selected_model {
            validate_model_selection(model)?;
            self.provider_for(model)?;
        }
        let conversation = new_conversation(request.selected_model);
        self.store
            .save(conversation.clone())
            .await
            .map_err(store_error)?;
        Ok(conversation)
    }

    pub async fn get_conversation(&self, request: ConversationRequest) -> AppResult<Conversation> {
        validate_protocol(request.protocol_version)?;
        self.store
            .get(&request.conversation_id)
            .await
            .map_err(store_error)?
            .ok_or(ApplicationError::ConversationNotFound)
    }

    pub async fn delete_conversation(&self, request: ConversationRequest) -> AppResult<bool> {
        validate_protocol(request.protocol_version)?;
        self.store
            .delete(&request.conversation_id)
            .await
            .map_err(store_error)
    }

    pub async fn set_conversation_model(
        &self,
        request: SetConversationModelRequest,
    ) -> AppResult<ConversationSummary> {
        validate_protocol(request.protocol_version)?;
        validate_model_selection(&request.selected_model)?;
        self.provider_for(&request.selected_model)?;
        let mut conversation = self
            .store
            .get(&request.conversation_id)
            .await
            .map_err(store_error)?
            .ok_or(ApplicationError::ConversationNotFound)?;
        conversation.summary.selected_model = Some(request.selected_model);
        conversation.summary.updated_at_ms = now_ms();
        self.store
            .save(conversation.clone())
            .await
            .map_err(store_error)?;
        Ok(conversation.summary)
    }

    pub async fn prepare_chat_run(
        &self,
        run_id: RunId,
        request: StartChatRunRequest,
    ) -> AppResult<PreparedChatRun> {
        validate_protocol(request.protocol_version)?;
        validate_prompt(&request.prompt)?;
        let mut conversation = self
            .store
            .get(&request.conversation_id)
            .await
            .map_err(store_error)?
            .ok_or(ApplicationError::ConversationNotFound)?;
        if conversation.messages.len().saturating_add(2) > MAX_MESSAGES_PER_CONVERSATION {
            return Err(ApplicationError::InvalidRequest {
                message: "This conversation has reached its message limit.".to_owned(),
            });
        }
        let selected_model = conversation
            .summary
            .selected_model
            .clone()
            .ok_or(ApplicationError::ModelNotSelected)?;
        validate_model_selection(&selected_model)?;
        let provider = self.provider_for(&selected_model)?;

        let has_user_message = conversation
            .messages
            .iter()
            .any(|message| message.role == MessageRole::User);
        let user_message = ChatMessage {
            message_id: MessageId::new(),
            role: MessageRole::User,
            content: request.prompt,
            status: MessageStatus::Complete,
            token_usage: None,
        };
        let assistant_message = ChatMessage {
            message_id: MessageId::new(),
            role: MessageRole::Assistant,
            content: String::new(),
            status: MessageStatus::Streaming,
            token_usage: None,
        };
        if !has_user_message {
            conversation.summary.title = title_from_prompt(&user_message.content);
        }
        conversation.summary.updated_at_ms = now_ms();
        conversation.messages.push(user_message.clone());
        conversation.messages.push(assistant_message.clone());

        let generation_request = ChatGenerationRequest {
            model: selected_model,
            messages: model_messages(&conversation),
        };
        self.store
            .save(conversation.clone())
            .await
            .map_err(store_error)?;

        Ok(PreparedChatRun {
            run_id,
            conversation,
            user_message,
            assistant_message,
            provider,
            generation_request: Some(generation_request),
        })
    }

    pub async fn execute_chat<F>(
        &self,
        mut prepared: PreparedChatRun,
        cancellation: CancellationToken,
        mut emit: F,
    ) -> AppResult<()>
    where
        F: FnMut(ChatEvent) -> AppResult<()> + Send,
    {
        emit(ChatEvent::GenerationStarted {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id: prepared.run_id.clone(),
            conversation: prepared.conversation.summary.clone(),
            user_message: prepared.user_message.clone(),
            assistant_message: prepared.assistant_message.clone(),
        })?;

        let conversation_id = prepared.conversation.summary.conversation_id.clone();
        let message_id = prepared.assistant_message.message_id.clone();
        let run_id = prepared.run_id.clone();
        let mut partial_output = String::new();
        let generation_request =
            prepared
                .generation_request
                .take()
                .ok_or_else(|| ApplicationError::Internal {
                    safe_message: "The local model request was unavailable.".to_owned(),
                })?;
        let generation = prepared
            .provider
            .generate(generation_request, cancellation, &mut |event| match event {
                ModelStreamEvent::TextDelta(delta) => {
                    partial_output.push_str(&delta);
                    emit(ChatEvent::GenerationDelta {
                        protocol_version: CURRENT_PROTOCOL_VERSION,
                        run_id: run_id.clone(),
                        conversation_id: conversation_id.clone(),
                        message_id: message_id.clone(),
                        delta,
                    })
                    .map_err(|_| ModelError::EventSinkUnavailable)
                }
            })
            .await;

        match generation {
            Ok(response) => {
                prepared.assistant_message.content = response.text;
                prepared.assistant_message.status = MessageStatus::Complete;
                prepared.assistant_message.token_usage = Some(response.token_usage);
                prepared
                    .conversation
                    .summary
                    .token_usage
                    .add(response.token_usage);
                self.finish_message(&mut prepared).await?;
                emit(ChatEvent::GenerationCompleted {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    run_id: prepared.run_id,
                    conversation: prepared.conversation.summary,
                    message: prepared.assistant_message,
                })
            }
            Err(ModelError::Cancelled) => {
                prepared.assistant_message.content = partial_output;
                prepared.assistant_message.status = MessageStatus::Cancelled;
                self.finish_message(&mut prepared).await?;
                emit(ChatEvent::GenerationCancelled {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    run_id: prepared.run_id,
                    conversation: prepared.conversation.summary,
                    message: prepared.assistant_message,
                })
            }
            Err(error) => {
                prepared.assistant_message.content = partial_output;
                prepared.assistant_message.status = MessageStatus::Failed;
                self.finish_message(&mut prepared).await?;
                emit(ChatEvent::GenerationFailed {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    run_id: prepared.run_id,
                    conversation_id,
                    message: Some(prepared.assistant_message),
                    error: model_error(error),
                })
            }
        }
    }

    async fn load_models(&self) -> (Vec<ModelDescriptor>, LocalRuntimeStatus) {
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

    fn provider_for(&self, selection: &ModelSelection) -> AppResult<Arc<dyn ModelProvider>> {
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

    async fn finish_message(&self, prepared: &mut PreparedChatRun) -> AppResult<()> {
        let Some(message) = prepared.conversation.messages.last_mut() else {
            return Err(ApplicationError::Internal {
                safe_message: "The generated message could not be saved.".to_owned(),
            });
        };
        *message = prepared.assistant_message.clone();
        prepared.conversation.summary.updated_at_ms = now_ms();
        self.store
            .save(prepared.conversation.clone())
            .await
            .map_err(store_error)
    }
}

fn new_conversation(selected_model: Option<ModelSelection>) -> Conversation {
    let timestamp = now_ms();
    Conversation {
        summary: ConversationSummary {
            conversation_id: ConversationId::new(),
            title: "New conversation".to_owned(),
            selected_model,
            token_usage: Default::default(),
            created_at_ms: timestamp,
            updated_at_ms: timestamp,
        },
        messages: Vec::new(),
    }
}

fn model_messages(conversation: &Conversation) -> Vec<ModelMessage> {
    conversation
        .messages
        .iter()
        .filter(|message| {
            !message.content.is_empty()
                && matches!(
                    message.status,
                    MessageStatus::Complete | MessageStatus::Cancelled
                )
        })
        .map(|message| ModelMessage {
            role: match message.role {
                MessageRole::User => ModelMessageRole::User,
                MessageRole::Assistant => ModelMessageRole::Assistant,
            },
            content: message.content.clone(),
        })
        .collect()
}

fn validate_protocol(version: ProtocolVersion) -> AppResult<()> {
    if version != CURRENT_PROTOCOL_VERSION {
        return Err(ApplicationError::UnsupportedProtocol { received: version });
    }
    Ok(())
}

fn validate_prompt(prompt: &str) -> AppResult<()> {
    if prompt.trim().is_empty() {
        return Err(ApplicationError::InvalidRequest {
            message: "Enter a message before sending.".to_owned(),
        });
    }
    if prompt.chars().count() > MAX_PROMPT_CHARACTERS {
        return Err(ApplicationError::InvalidRequest {
            message: format!("Messages are limited to {MAX_PROMPT_CHARACTERS} characters."),
        });
    }
    Ok(())
}

fn validate_model_selection(selection: &ModelSelection) -> AppResult<()> {
    let invalid = |value: &str| {
        value.is_empty()
            || value.chars().count() > MAX_MODEL_IDENTIFIER_CHARACTERS
            || value.chars().any(char::is_control)
    };
    if invalid(&selection.provider_id) || invalid(&selection.model_id) {
        return Err(ApplicationError::InvalidRequest {
            message: "The selected model identifier is invalid.".to_owned(),
        });
    }
    Ok(())
}

fn title_from_prompt(prompt: &str) -> String {
    const MAX_TITLE: usize = 48;
    let trimmed = prompt.trim();
    let mut title = trimmed.chars().take(MAX_TITLE).collect::<String>();
    if trimmed.chars().count() > MAX_TITLE {
        title.push('…');
    }
    title
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

fn store_error(error: StoreError) -> ApplicationError {
    match error {
        StoreError::NotFound => ApplicationError::ConversationNotFound,
        StoreError::LimitReached => ApplicationError::InvalidRequest {
            message: "The local conversation limit was reached.".to_owned(),
        },
        StoreError::Unavailable | StoreError::InvalidData => ApplicationError::StoreUnavailable {
            safe_message: "ion could not read or save the local conversations file.".to_owned(),
        },
    }
}

fn model_error(error: ModelError) -> ApplicationError {
    match error {
        ModelError::Unavailable => ApplicationError::ModelUnavailable {
            safe_message: "The local model runtime could not be reached.".to_owned(),
        },
        ModelError::ModelUnavailable => ApplicationError::ModelUnavailable {
            safe_message: "The selected model is not installed in the local runtime.".to_owned(),
        },
        ModelError::InvalidResponse => ApplicationError::ModelUnavailable {
            safe_message: "The local model returned an invalid response.".to_owned(),
        },
        ModelError::OutputLimitExceeded => ApplicationError::ModelUnavailable {
            safe_message: "The local model response exceeded ion's output limit.".to_owned(),
        },
        ModelError::EventSinkUnavailable => ApplicationError::Internal {
            safe_message: "The chat interface could not receive the model response.".to_owned(),
        },
        ModelError::Cancelled => ApplicationError::Internal {
            safe_message: "The cancelled generation did not stop cleanly.".to_owned(),
        },
    }
}
