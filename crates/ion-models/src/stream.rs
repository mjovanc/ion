use crate::ModelError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelStreamEvent {
    TextDelta(String),
}

pub(crate) fn flush_delta(
    pending_delta: &mut String,
    emit: &mut (dyn FnMut(ModelStreamEvent) -> Result<(), ModelError> + Send),
) -> Result<(), ModelError> {
    if !pending_delta.is_empty() {
        emit(ModelStreamEvent::TextDelta(std::mem::take(pending_delta)))?;
    }
    Ok(())
}
