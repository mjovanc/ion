use ion_models::ModelError;
use ion_protocol::ApplicationError;
use ion_store::StoreError;

pub(crate) fn store_error(error: StoreError) -> ApplicationError {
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

pub(crate) fn model_error(error: ModelError) -> ApplicationError {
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
