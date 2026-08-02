use ion_models::{ChatGenerationRequest, ModelProvider};
use ion_protocol::{ChatMessage, Conversation, RunId};
use ion_security::PolicyGuard;
use ion_store::ConversationStore;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppService {
    pub(crate) store: Arc<dyn ConversationStore>,
    pub(crate) providers: Vec<Arc<dyn ModelProvider>>,
    pub(crate) policy_guard: PolicyGuard,
}

#[derive(Clone)]
pub struct PreparedChatRun {
    pub(crate) run_id: RunId,
    pub(crate) conversation: Conversation,
    pub(crate) user_message: ChatMessage,
    pub(crate) assistant_message: ChatMessage,
    pub(crate) provider: Arc<dyn ModelProvider>,
    pub(crate) generation_request: Option<ChatGenerationRequest>,
}

impl AppService {
    pub fn new(store: Arc<dyn ConversationStore>, providers: Vec<Arc<dyn ModelProvider>>) -> Self {
        Self {
            store,
            providers,
            policy_guard: PolicyGuard,
        }
    }
}
