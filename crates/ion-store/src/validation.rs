use crate::{StoreError, data::STORE_VERSION};
use ion_protocol::{
    Conversation, MAX_CONVERSATIONS, MAX_MESSAGE_CHARACTERS, MAX_MESSAGES_PER_CONVERSATION,
    MAX_MODEL_IDENTIFIER_CHARACTERS,
};

const MAX_TITLE_CHARACTERS: usize = 100;

pub(crate) fn validate_store(
    version: u16,
    conversations: &[Conversation],
) -> Result<(), StoreError> {
    if version != STORE_VERSION || conversations.len() > MAX_CONVERSATIONS {
        return Err(StoreError::InvalidData);
    }
    conversations.iter().try_for_each(validate_conversation)
}

pub(crate) fn validate_conversation(conversation: &Conversation) -> Result<(), StoreError> {
    if conversation.summary.title.chars().count() > MAX_TITLE_CHARACTERS
        || conversation.messages.len() > MAX_MESSAGES_PER_CONVERSATION
    {
        return Err(StoreError::LimitReached);
    }
    if let Some(model) = &conversation.summary.selected_model
        && (invalid_identifier(&model.provider_id) || invalid_identifier(&model.model_id))
    {
        return Err(StoreError::InvalidData);
    }
    if conversation
        .messages
        .iter()
        .any(|message| message.content.chars().count() > MAX_MESSAGE_CHARACTERS)
    {
        return Err(StoreError::LimitReached);
    }
    Ok(())
}

fn invalid_identifier(value: &str) -> bool {
    value.is_empty()
        || value.chars().count() > MAX_MODEL_IDENTIFIER_CHARACTERS
        || value.chars().any(char::is_control)
}
