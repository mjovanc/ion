use ion_core::{AppService, CancellationToken};
use ion_models::{ModelProvider, OllamaProvider};
use ion_protocol::{
    AppResult, AppSnapshot, ApplicationError, CURRENT_PROTOCOL_VERSION, CancelChatRunResponse,
    ChatEvent, Conversation, ConversationId, ConversationRequest, ConversationSummary,
    CreateConversationRequest, RunId, SetConversationModelRequest, StartChatRunRequest,
    StartChatRunResponse,
};
use ion_store::{ConversationStore, JsonConversationStore};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

const CHAT_EVENT_NAME: &str = "ion://chat-event";
// Keep the restored v1 store isolated from data written by newer store formats.
const STORE_FILE_NAME: &str = "conversations-v1.json";

#[derive(Clone)]
struct DesktopState {
    service: AppService,
    active_run: Arc<Mutex<Option<ActiveRun>>>,
}

#[derive(Clone)]
struct ActiveRun {
    run_id: RunId,
    conversation_id: ConversationId,
    cancellation: CancellationToken,
}

impl DesktopState {
    fn new(service: AppService) -> Self {
        Self {
            service,
            active_run: Arc::new(Mutex::new(None)),
        }
    }
}

#[tauri::command]
async fn load_app(state: State<'_, DesktopState>) -> AppResult<AppSnapshot> {
    state.service.load_snapshot().await
}

#[tauri::command]
async fn create_conversation(
    state: State<'_, DesktopState>,
    input: CreateConversationRequest,
) -> AppResult<Conversation> {
    state.service.create_conversation(input).await
}

#[tauri::command]
async fn get_conversation(
    state: State<'_, DesktopState>,
    input: ConversationRequest,
) -> AppResult<Conversation> {
    state.service.get_conversation(input).await
}

#[tauri::command]
async fn delete_conversation(
    state: State<'_, DesktopState>,
    input: ConversationRequest,
) -> AppResult<bool> {
    {
        let active = state.active_run.lock().map_err(|_| state_lock_error())?;
        if active
            .as_ref()
            .is_some_and(|run| run.conversation_id == input.conversation_id)
        {
            return Err(ApplicationError::InvalidRequest {
                message: "Cancel the active response before deleting this conversation.".to_owned(),
            });
        }
    }
    state.service.delete_conversation(input).await
}

#[tauri::command]
async fn set_conversation_model(
    state: State<'_, DesktopState>,
    input: SetConversationModelRequest,
) -> AppResult<ConversationSummary> {
    state.service.set_conversation_model(input).await
}

#[tauri::command]
async fn begin_chat_run(
    state: State<'_, DesktopState>,
    app: AppHandle,
    input: StartChatRunRequest,
) -> AppResult<StartChatRunResponse> {
    let run_id = RunId::new();
    let conversation_id = input.conversation_id.clone();
    let cancellation = CancellationToken::new();
    {
        let mut active = state.active_run.lock().map_err(|_| state_lock_error())?;
        if active.is_some() {
            return Err(ApplicationError::RunAlreadyActive);
        }
        *active = Some(ActiveRun {
            run_id: run_id.clone(),
            conversation_id: conversation_id.clone(),
            cancellation: cancellation.clone(),
        });
    }

    let prepared = match state.service.prepare_chat_run(run_id.clone(), input).await {
        Ok(prepared) => prepared,
        Err(error) => {
            clear_active_run(&state.active_run, &run_id);
            return Err(error);
        }
    };

    let service = state.service.clone();
    let active_run = Arc::clone(&state.active_run);
    let app_for_run = app.clone();
    let run_id_for_task = run_id.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = service
            .execute_chat(prepared, cancellation, |event| {
                app_for_run
                    .emit(CHAT_EVENT_NAME, event)
                    .map_err(|_| ApplicationError::Internal {
                        safe_message: "The chat interface could not receive a generation event."
                            .to_owned(),
                    })
            })
            .await;

        if let Err(error) = outcome {
            let _ = app.emit(
                CHAT_EVENT_NAME,
                ChatEvent::GenerationFailed {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    run_id: run_id_for_task.clone(),
                    conversation_id,
                    message: None,
                    error,
                },
            );
        }
        clear_active_run(&active_run, &run_id_for_task);
    });

    Ok(StartChatRunResponse { run_id })
}

#[tauri::command]
fn cancel_active_chat_run(state: State<'_, DesktopState>) -> AppResult<CancelChatRunResponse> {
    let active = state.active_run.lock().map_err(|_| state_lock_error())?;
    if let Some(run) = active.as_ref() {
        run.cancellation.cancel();
        return Ok(CancelChatRunResponse {
            cancelled: true,
            run_id: Some(run.run_id.clone()),
        });
    }
    Ok(CancelChatRunResponse {
        cancelled: false,
        run_id: None,
    })
}

fn clear_active_run(active_run: &Mutex<Option<ActiveRun>>, run_id: &RunId) {
    if let Ok(mut active) = active_run.lock()
        && active.as_ref().is_some_and(|run| &run.run_id == run_id)
    {
        *active = None;
    }
}

fn state_lock_error() -> ApplicationError {
    ApplicationError::Internal {
        safe_message: "The desktop generation state is unavailable.".to_owned(),
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let store_path = app.path().app_data_dir()?.join(STORE_FILE_NAME);
            let store: Arc<dyn ConversationStore> = Arc::new(
                JsonConversationStore::open(store_path)
                    .map_err(|error| std::io::Error::other(error.to_string()))?,
            );
            let provider: Arc<dyn ModelProvider> = Arc::new(
                OllamaProvider::local()
                    .map_err(|error| std::io::Error::other(error.to_string()))?,
            );
            app.manage(DesktopState::new(AppService::new(store, vec![provider])));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_app,
            create_conversation,
            get_conversation,
            delete_conversation,
            set_conversation_model,
            begin_chat_run,
            cancel_active_chat_run,
        ])
        .run(tauri::generate_context!())
        .expect("ion desktop application failed to run");
}
