use cog_core::{AppService, CancellationToken};
use cog_protocol::{
    AppResult, ApplicationError, CURRENT_PROTOCOL_VERSION, CancelScaffoldRunResponse, RunEvent,
    StartScaffoldRunRequest, StartScaffoldRunResponse,
};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

const RUN_EVENT_NAME: &str = "cog://run-event";

#[derive(Clone)]
struct DesktopState {
    service: AppService,
    active_run: Arc<Mutex<Option<ActiveRun>>>,
}

#[derive(Clone)]
struct ActiveRun {
    run_id: cog_protocol::RunId,
    cancellation: CancellationToken,
}

impl DesktopState {
    fn new() -> Self {
        Self {
            service: AppService::default(),
            active_run: Arc::new(Mutex::new(None)),
        }
    }
}

#[tauri::command]
async fn begin_scaffold_run(
    state: State<'_, DesktopState>,
    app: AppHandle,
    input: StartScaffoldRunRequest,
) -> AppResult<StartScaffoldRunResponse> {
    let prepared = state
        .service
        .prepare_scaffold_run(input.request, input.policy)?;
    let run_id = prepared.run_id().clone();
    let cancellation = CancellationToken::new();

    {
        let mut active_run = state.active_run.lock().map_err(|_| state_lock_error())?;
        if active_run.is_some() {
            return Err(ApplicationError::RunAlreadyActive);
        }
        *active_run = Some(ActiveRun {
            run_id: run_id.clone(),
            cancellation: cancellation.clone(),
        });
    }

    let service = state.service.clone();
    let active_run = Arc::clone(&state.active_run);
    let app_for_run = app.clone();
    let run_id_for_task = run_id.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = service
            .execute_scaffold(&prepared, cancellation, |event| {
                app_for_run
                    .emit(RUN_EVENT_NAME, event)
                    .map_err(|_| ApplicationError::Internal {
                        safe_message: "The desktop interface could not receive a run event."
                            .to_owned(),
                    })
            })
            .await;

        if let Err(error) = outcome {
            let _ = app.emit(
                RUN_EVENT_NAME,
                RunEvent::RunFailed {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    run_id: run_id_for_task.clone(),
                    error,
                },
            );
        }

        if let Ok(mut active) = active_run.lock() {
            if active
                .as_ref()
                .is_some_and(|running| running.run_id == run_id_for_task)
            {
                *active = None;
            }
        }
    });

    Ok(StartScaffoldRunResponse { run_id })
}

#[tauri::command]
fn cancel_active_scaffold_run(
    state: State<'_, DesktopState>,
) -> AppResult<CancelScaffoldRunResponse> {
    let active_run = state.active_run.lock().map_err(|_| state_lock_error())?;
    if let Some(active) = active_run.as_ref() {
        active.cancellation.cancel();
        return Ok(CancelScaffoldRunResponse {
            cancelled: true,
            run_id: Some(active.run_id.clone()),
        });
    }

    Ok(CancelScaffoldRunResponse {
        cancelled: false,
        run_id: None,
    })
}

fn state_lock_error() -> ApplicationError {
    ApplicationError::Internal {
        safe_message: "The desktop run state is unavailable.".to_owned(),
    }
}

fn main() {
    tauri::Builder::default()
        .manage(DesktopState::new())
        .invoke_handler(tauri::generate_handler![
            begin_scaffold_run,
            cancel_active_scaffold_run
        ])
        .run(tauri::generate_context!())
        .expect("cog desktop application failed to run");
}
