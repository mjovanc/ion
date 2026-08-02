use crate::error::{model_error, store_error};
use crate::service::{AppService, PreparedChatRun};
use crate::time::now_ms;
use crate::validation::{validate_model_selection, validate_prompt, validate_protocol};
use ion_models::{
    ChatGenerationRequest, ModelError, ModelMessage, ModelMessageRole, ModelStreamEvent,
};
use ion_protocol::{
    AppResult, ApplicationError, CURRENT_PROTOCOL_VERSION, ChatEvent, ChatMessage, Conversation,
    MAX_MESSAGES_PER_CONVERSATION, MessageId, MessageRole, MessageStatus, RunId,
    StartChatRunRequest,
};
use tokio_util::sync::CancellationToken;

impl AppService {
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

fn title_from_prompt(prompt: &str) -> String {
    const MAX_TITLE: usize = 48;
    let trimmed = prompt.trim();
    let mut title = trimmed.chars().take(MAX_TITLE).collect::<String>();
    if trimmed.chars().count() > MAX_TITLE {
        title.push('…');
    }
    title
}
