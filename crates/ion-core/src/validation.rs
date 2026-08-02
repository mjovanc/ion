use ion_protocol::{
    AppResult, ApplicationError, CURRENT_PROTOCOL_VERSION, MAX_MODEL_IDENTIFIER_CHARACTERS,
    MAX_PROMPT_CHARACTERS, ModelSelection, ProtocolVersion,
};

pub(crate) fn validate_protocol(version: ProtocolVersion) -> AppResult<()> {
    if version != CURRENT_PROTOCOL_VERSION {
        return Err(ApplicationError::UnsupportedProtocol { received: version });
    }
    Ok(())
}

pub(crate) fn validate_prompt(prompt: &str) -> AppResult<()> {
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

pub(crate) fn validate_model_selection(selection: &ModelSelection) -> AppResult<()> {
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
