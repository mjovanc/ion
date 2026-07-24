#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod browser {
    use cog_protocol::{
        ApplicationError, CancelScaffoldRunResponse, PrivacyBoundary, QualityEffort, QualityPolicy,
        RunEvent, StartScaffoldRunRequest, StartScaffoldRunResponse, UserRequest,
    };
    use js_sys::{Promise, Reflect};
    use leptos::prelude::*;
    use leptos::task::spawn_local;
    use serde::Serialize;
    use wasm_bindgen::{JsCast, closure::Closure, prelude::*};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{KeyboardEvent, PointerEvent};

    const RUN_EVENT_NAME: &str = "cog://run-event";
    const DEFAULT_SIDEBAR_WIDTH: i32 = 280;
    const WORKSPACE_PANE_MIN_WIDTH: i32 = 180;
    const INSPECTOR_PANE_MIN_WIDTH: i32 = 240;
    const CENTER_PANE_MIN_WIDTH: i32 = 360;
    const COMPACT_CENTER_PANE_MIN_WIDTH: i32 = 280;
    const PANE_DIVIDER_WIDTH: i32 = 6;
    const INSPECTOR_BELOW_WIDTH: i32 = 980;
    const KEYBOARD_RESIZE_STEP: i32 = 16;

    #[derive(Serialize)]
    struct BeginScaffoldRunArgs {
        input: StartScaffoldRunRequest,
    }

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"], js_name = invoke)]
        fn tauri_invoke(command: &str, args: JsValue) -> Result<Promise, JsValue>;

        #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "event"], js_name = listen)]
        fn tauri_listen(
            event: &str,
            handler: &Closure<dyn FnMut(JsValue)>,
        ) -> Result<Promise, JsValue>;
    }

    #[component]
    pub fn App() -> impl IntoView {
        let prompt = RwSignal::new(String::new());
        let privacy_boundary = RwSignal::new(PrivacyBoundary::DeviceOnly);
        let quality_effort = RwSignal::new(QualityEffort::Balanced);
        let active = RwSignal::new(false);
        let events = RwSignal::new(Vec::<RunEvent>::new());
        let response = RwSignal::new(None::<cog_protocol::ScaffoldResponse>);
        let status = RwSignal::new("Ready for a deterministic scaffold run.".to_owned());
        let ui_error = RwSignal::new(None::<String>);
        let workspace_pane_width = RwSignal::new(DEFAULT_SIDEBAR_WIDTH);
        let inspector_pane_width = RwSignal::new(DEFAULT_SIDEBAR_WIDTH);
        let workspace_visible = RwSignal::new(true);
        let inspector_visible = RwSignal::new(true);
        let workspace_resizing = RwSignal::new(false);
        let inspector_resizing = RwSignal::new(false);

        subscribe_to_run_events(events, response, active, status, ui_error);

        let begin_run = move |_| {
            let prompt_value = prompt.get_untracked();
            if prompt_value.trim().is_empty() {
                ui_error.set(Some(
                    "Enter a request before starting a scaffold run.".to_owned(),
                ));
                return;
            }

            let request = StartScaffoldRunRequest {
                request: UserRequest::new(prompt_value),
                policy: QualityPolicy::for_effort(
                    privacy_boundary.get_untracked(),
                    quality_effort.get_untracked(),
                ),
            };
            events.set(Vec::new());
            response.set(None);
            ui_error.set(None);
            active.set(true);
            status.set("Starting deterministic scaffold run.".to_owned());

            spawn_local(async move {
                let result = invoke_tauri(
                    "begin_scaffold_run",
                    &BeginScaffoldRunArgs { input: request },
                )
                .await
                .and_then(decode_start_response);

                if result.is_err() {
                    active.set(false);
                    status.set("Unable to start scaffold run.".to_owned());
                    ui_error.set(Some(
                        "The desktop shell could not start the scaffold run.".to_owned(),
                    ));
                }
            });
        };

        let cancel_run = move |_| {
            status.set("Cancellation requested.".to_owned());
            ui_error.set(None);
            spawn_local(async move {
                let result = invoke_tauri("cancel_active_scaffold_run", &()).await;
                if let Ok(value) = result {
                    let _ = serde_wasm_bindgen::from_value::<CancelScaffoldRunResponse>(value);
                } else {
                    ui_error.set(Some(
                        "The desktop shell could not request cancellation.".to_owned(),
                    ));
                }
            });
        };

        let toggle_inspector = move |_| {
            let next_visibility = !inspector_visible.get_untracked();
            inspector_visible.set(next_visibility);
            if !next_visibility {
                inspector_resizing.set(false);
            }
        };

        let toggle_workspace = move |_| {
            let next_visibility = !workspace_visible.get_untracked();
            workspace_visible.set(next_visibility);
            if !next_visibility {
                workspace_resizing.set(false);
            }
        };

        let begin_workspace_resize = move |event: PointerEvent| {
            if event.button() != 0 {
                return;
            }
            event.prevent_default();
            capture_pointer(&event);
            workspace_resizing.set(true);
        };

        let begin_inspector_resize = move |event: PointerEvent| {
            if event.button() != 0 {
                return;
            }
            event.prevent_default();
            capture_pointer(&event);
            inspector_resizing.set(true);
        };

        let resize_panes = move |event: PointerEvent| {
            if workspace_resizing.get() {
                workspace_pane_width.set(constrain_workspace_width(
                    event.client_x(),
                    inspector_pane_width.get_untracked(),
                ));
            }

            if inspector_resizing.get() {
                inspector_pane_width.set(constrain_inspector_width(
                    viewport_width() - event.client_x(),
                    workspace_pane_width.get_untracked(),
                ));
            }
        };

        let resize_workspace_with_keyboard = move |event: KeyboardEvent| {
            let current_width = workspace_pane_width.get_untracked();
            let next_width = match event.key().as_str() {
                "ArrowLeft" => current_width - KEYBOARD_RESIZE_STEP,
                "ArrowRight" => current_width + KEYBOARD_RESIZE_STEP,
                "Home" => WORKSPACE_PANE_MIN_WIDTH,
                "End" => maximum_workspace_width(inspector_pane_width.get_untracked()),
                _ => return,
            };
            event.prevent_default();
            workspace_pane_width.set(constrain_workspace_width(
                next_width,
                inspector_pane_width.get_untracked(),
            ));
        };

        let resize_inspector_with_keyboard = move |event: KeyboardEvent| {
            let current_width = inspector_pane_width.get_untracked();
            let next_width = match event.key().as_str() {
                "ArrowLeft" => current_width + KEYBOARD_RESIZE_STEP,
                "ArrowRight" => current_width - KEYBOARD_RESIZE_STEP,
                "Home" => INSPECTOR_PANE_MIN_WIDTH,
                "End" => maximum_inspector_width(workspace_pane_width.get_untracked()),
                _ => return,
            };
            event.prevent_default();
            inspector_pane_width.set(constrain_inspector_width(
                next_width,
                workspace_pane_width.get_untracked(),
            ));
        };

        view! {
            <main
                class=move || {
                    let mut classes = String::from("workbench");
                    if workspace_resizing.get() || inspector_resizing.get() {
                        classes.push_str(" is-resizing");
                    }
                    if !workspace_visible.get() {
                        classes.push_str(" workspace-hidden");
                    }
                    if !inspector_visible.get() {
                        classes.push_str(" inspector-hidden");
                    }
                    classes
                }
                style=move || format!(
                    "--workspace-pane-width: {}px; --inspector-pane-width: {}px;",
                    workspace_pane_width.get(),
                    inspector_pane_width.get(),
                )
                on:pointermove=resize_panes
                on:pointerup=move |_event: PointerEvent| {
                    workspace_resizing.set(false);
                    inspector_resizing.set(false);
                }
                on:pointercancel=move |_event: PointerEvent| {
                    workspace_resizing.set(false);
                    inspector_resizing.set(false);
                }
            >
                <header class="workbench-titlebar">
                    <div class="titlebar-brand">
                        <span class="brand-mark" aria-hidden="true">"◆"</span>
                        <h1>"cog"</h1>
                        <span class="titlebar-context">"private AI workbench"</span>
                    </div>
                    <div class="titlebar-status" aria-live="polite">
                        <span>{move || format!("boundary: {}", privacy_boundary.get().label())}</span>
                        <span>{move || format!("effort: {}", quality_effort.get().label())}</span>
                        <span>"model: unconfigured"</span>
                        <span>{move || if active.get() { "run: active" } else { "run: idle" }}</span>
                    </div>
                </header>

                <div class="workbench-layout">
                    <aside id="workspace-navigation" class="sidebar-pane workbench-pane" tabindex="0" aria-label="Workspace navigation">
                        <div class="pane-toolbar">
                            <span class="pane-toolbar-title">"Workspace"</span>
                            <span class="pane-toolbar-meta">"local"</span>
                        </div>

                        <nav class="workspace-nav" aria-label="Workbench sections">
                            <section class="sidebar-section">
                                <h2>"Conversations"</h2>
                                <a class="tree-row is-current" href="#conversation" aria-current="page">
                                    <span class="tree-primary">
                                        <span class="tree-marker" aria-hidden="true">"▸"</span>
                                        "Untitled run"
                                    </span>
                                    <span class="tree-meta">{move || if active.get() { "running" } else { "ready" }}</span>
                                </a>
                            </section>

                            <section class="sidebar-section">
                                <h2>"Profiles"</h2>
                                <a class="tree-row" href="#policy">
                                    <span class="tree-primary">
                                        <span class="tree-marker" aria-hidden="true">"◇"</span>
                                        "Current policy"
                                    </span>
                                    <span class="tree-meta">{move || quality_effort.get().label()}</span>
                                </a>
                            </section>

                            <section class="sidebar-section">
                                <h2>"Providers"</h2>
                                <p class="empty-row">"No providers configured"</p>
                                <p class="sidebar-note">"This scaffold does not inspect or call local runtimes."</p>
                            </section>
                        </nav>
                    </aside>

                    <div
                        class="pane-divider pane-divider-left"
                        role="separator"
                        aria-orientation="vertical"
                        aria-label="Resize workspace sidebar"
                        aria-valuemin=WORKSPACE_PANE_MIN_WIDTH.to_string()
                        aria-valuemax=move || maximum_workspace_width(inspector_pane_width.get()).to_string()
                        aria-valuenow=move || workspace_pane_width.get().to_string()
                        aria-valuetext=move || format!("{} pixels", workspace_pane_width.get())
                        tabindex="0"
                        on:pointerdown=begin_workspace_resize
                        on:keydown=resize_workspace_with_keyboard
                    ></div>

                    <section class="center-pane workbench-pane" id="conversation" tabindex="0" aria-labelledby="conversation-heading">
                        <header class="content-toolbar">
                            <div class="content-identification">
                                <span class="content-kind">"conversation"</span>
                                <span class="content-separator" aria-hidden="true">"/"</span>
                                <span>"untitled"</span>
                            </div>
                        </header>

                        <article class="conversation-document">
                            <header class="document-header">
                                <p class="document-kicker">"Milestone 0"</p>
                                <h2 id="conversation-heading">"Scaffold run"</h2>
                                <p class="document-subtitle">
                                    "A typed, deterministic run path for validating the desktop shell and core boundary."
                                </p>
                            </header>

                            <section class="response-document" aria-labelledby="response-heading">
                                <div class="response-document-header">
                                    <h3 id="response-heading">"Output"</h3>
                                    <span class="response-kind">
                                        {move || {
                                            response
                                                .get()
                                                .map(|value| value.kind.label().to_owned())
                                                .unwrap_or_else(|| "awaiting scaffold run".to_owned())
                                        }}
                                    </span>
                                </div>
                                <p class="response-copy">
                                    {move || {
                                        response
                                            .get()
                                            .map(|value| value.content)
                                            .unwrap_or_else(|| "Enter a request in the composer below to exercise the typed command and event flow. No model is configured or invoked in this milestone.".to_owned())
                                    }}
                                </p>
                            </section>
                        </article>

                        <form class="composer" on:submit=move |event| {
                            event.prevent_default();
                            begin_run(event);
                        }>
                            <div class="composer-toolbar">
                                <label class="composer-label" for="prompt">"Request"</label>
                                <span class="composer-mode">"deterministic scaffold"</span>
                            </div>
                            <textarea
                                id="prompt"
                                rows="5"
                                placeholder="Describe a task for the Milestone 0 scaffold…"
                                on:input=move |event| prompt.set(event_target_value(&event))
                            ></textarea>
                            <div class="composer-footer">
                                <p class="composer-note">
                                    "No provider, search, storage, filesystem, shell, browser, telemetry, or network operation will run."
                                </p>
                                <div class="composer-actions">
                                    <div class="composer-policy-controls">
                                        <label class="policy-field" for="privacy-boundary">
                                            <span>"Boundary"</span>
                                            <select
                                                id="privacy-boundary"
                                                on:change=move |event| privacy_boundary.set(parse_privacy_boundary(&event_target_value(&event)))
                                            >
                                                <option value="device_only" selected=true>"Device only"</option>
                                                <option value="web_allowed">"Web allowed"</option>
                                                <option value="hybrid_models">"Hybrid models"</option>
                                                <option value="remote_preferred">"Remote preferred"</option>
                                            </select>
                                        </label>
                                        <label class="policy-field" for="quality-effort">
                                            <span>"Effort"</span>
                                            <select
                                                id="quality-effort"
                                                on:change=move |event| quality_effort.set(parse_quality_effort(&event_target_value(&event)))
                                            >
                                                <option value="fast">"Fast"</option>
                                                <option value="balanced" selected=true>"Balanced"</option>
                                                <option value="thorough">"Thorough"</option>
                                                <option value="custom">"Custom"</option>
                                            </select>
                                        </label>
                                    </div>
                                    <button type="button" class="quiet-button" on:click=cancel_run disabled=move || !active.get()>"Cancel"</button>
                                    <button type="submit" class="run-button" disabled=move || active.get()>"Run scaffold"</button>
                                </div>
                            </div>
                            <p class="error-message" role="alert">{move || ui_error.get().unwrap_or_default()}</p>
                        </form>
                    </section>

                    <div
                        class="pane-divider pane-divider-right"
                        role="separator"
                        aria-orientation="vertical"
                        aria-label="Resize run inspector"
                        aria-valuemin=INSPECTOR_PANE_MIN_WIDTH.to_string()
                        aria-valuemax=move || maximum_inspector_width(workspace_pane_width.get()).to_string()
                        aria-valuenow=move || inspector_pane_width.get().to_string()
                        aria-valuetext=move || format!("{} pixels", inspector_pane_width.get())
                        tabindex="0"
                        on:pointerdown=begin_inspector_resize
                        on:keydown=resize_inspector_with_keyboard
                    ></div>

                    <aside id="run-inspector" class="inspector-pane workbench-pane" tabindex="0" aria-label="Run inspector">
                        <header class="pane-toolbar inspector-toolbar">
                            <span class="pane-toolbar-title">"Inspector"</span>
                            <span class="pane-toolbar-meta">"live"</span>
                        </header>

                        <section class="inspector-section" aria-labelledby="run-heading">
                            <h2 id="run-heading">"Run"</h2>
                            <dl class="metadata-list">
                                <div>
                                    <dt>"status"</dt>
                                    <dd>{move || if active.get() { "active" } else { "idle" }}</dd>
                                </div>
                                <div>
                                    <dt>"boundary"</dt>
                                    <dd>{move || privacy_boundary.get().label()}</dd>
                                </div>
                                <div>
                                    <dt>"effort"</dt>
                                    <dd>{move || quality_effort.get().label()}</dd>
                                </div>
                                <div>
                                    <dt>"model"</dt>
                                    <dd>"unconfigured"</dd>
                                </div>
                            </dl>
                        </section>

                        <section class="inspector-section" aria-labelledby="execution-heading">
                            <div class="inspector-heading-row">
                                <h2 id="execution-heading">"Execution"</h2>
                                <span class="status-line" role="status" aria-live="polite">{move || status.get()}</span>
                            </div>
                            <p class="event-empty">{move || if events.get().is_empty() { "No execution events yet." } else { "" }}</p>
                            <ol class="event-list">
                                {move || events.get().into_iter().map(render_event).collect_view()}
                            </ol>
                        </section>

                        <section class="inspector-section" aria-labelledby="sources-heading">
                            <h2 id="sources-heading">"Sources"</h2>
                            <p class="inspector-empty">"No sources were retrieved. Research is deferred from this scaffold."</p>
                        </section>

                        <section class="inspector-section" id="policy" aria-labelledby="policy-heading">
                            <h2 id="policy-heading">"Policy"</h2>
                            <dl class="metadata-list">
                                <div>
                                    <dt>"outbound"</dt>
                                    <dd class="verified-state">"blocked"</dd>
                                </div>
                                <div>
                                    <dt>"telemetry"</dt>
                                    <dd>"disabled"</dd>
                                </div>
                                <div>
                                    <dt>"providers"</dt>
                                    <dd>"not implemented"</dd>
                                </div>
                            </dl>
                        </section>
                    </aside>
                </div>

                <nav class="bottom-nav" aria-label="Pane shortcuts">
                    <button
                        type="button"
                        class=move || if workspace_visible.get() { "bottom-nav-button is-current" } else { "bottom-nav-button" }
                        aria-controls="workspace-navigation"
                        aria-expanded=move || workspace_visible.get()
                        aria-label=move || if workspace_visible.get() { "Hide workspace and conversations" } else { "Show workspace and conversations" }
                        title="Toggle workspace and conversations"
                        on:click=toggle_workspace
                    >
                        <svg viewBox="0 0 16 16" aria-hidden="true">
                            <path d="M2.5 3.5h11v7h-6l-3 2v-2h-2z" fill="none" stroke="currentColor" stroke-width="1.25"></path>
                            <path d="M5 6h6M5 8h4" fill="none" stroke="currentColor" stroke-width="1.25"></path>
                        </svg>
                    </button>
                    <span class="bottom-nav-spacer" aria-hidden="true"></span>
                    <button
                        type="button"
                        class=move || if inspector_visible.get() { "bottom-nav-button is-current" } else { "bottom-nav-button" }
                        aria-controls="run-inspector"
                        aria-expanded=move || inspector_visible.get()
                        aria-label=move || if inspector_visible.get() { "Hide run inspector" } else { "Show run inspector" }
                        title="Toggle run inspector"
                        on:click=toggle_inspector
                    >
                        <svg viewBox="0 0 16 16" aria-hidden="true">
                            <rect x="2.5" y="3" width="11" height="10" fill="none" stroke="currentColor" stroke-width="1.25"></rect>
                            <path d="M9.5 3v10M11 6h1M11 8h1M11 10h1" fill="none" stroke="currentColor" stroke-width="1.25"></path>
                        </svg>
                    </button>
                </nav>
            </main>
        }
    }

    fn capture_pointer(event: &PointerEvent) {
        if let Some(target) = event.current_target() {
            if let Ok(element) = target.dyn_into::<web_sys::Element>() {
                let _ = element.set_pointer_capture(event.pointer_id());
            }
        }
    }

    fn viewport_width() -> i32 {
        web_sys::window()
            .and_then(|window| window.inner_width().ok())
            .and_then(|width| width.as_f64())
            .map(|width| width.round() as i32)
            .unwrap_or(1080)
    }

    fn maximum_workspace_width(inspector_width: i32) -> i32 {
        let viewport = viewport_width();
        let maximum = if viewport <= INSPECTOR_BELOW_WIDTH {
            viewport - COMPACT_CENTER_PANE_MIN_WIDTH - PANE_DIVIDER_WIDTH
        } else {
            viewport - inspector_width - CENTER_PANE_MIN_WIDTH - PANE_DIVIDER_WIDTH * 2
        };
        maximum.max(WORKSPACE_PANE_MIN_WIDTH)
    }

    fn maximum_inspector_width(workspace_width: i32) -> i32 {
        (viewport_width() - workspace_width - CENTER_PANE_MIN_WIDTH - PANE_DIVIDER_WIDTH * 2)
            .max(INSPECTOR_PANE_MIN_WIDTH)
    }

    fn constrain_workspace_width(candidate: i32, inspector_width: i32) -> i32 {
        candidate.clamp(
            WORKSPACE_PANE_MIN_WIDTH,
            maximum_workspace_width(inspector_width),
        )
    }

    fn constrain_inspector_width(candidate: i32, workspace_width: i32) -> i32 {
        candidate.clamp(
            INSPECTOR_PANE_MIN_WIDTH,
            maximum_inspector_width(workspace_width),
        )
    }

    fn subscribe_to_run_events(
        events: RwSignal<Vec<RunEvent>>,
        response: RwSignal<Option<cog_protocol::ScaffoldResponse>>,
        active: RwSignal<bool>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        let handler = Closure::wrap(Box::new(move |raw_event: JsValue| {
            let payload = Reflect::get(&raw_event, &JsValue::from_str("payload"));
            let event = payload
                .ok()
                .and_then(|value| serde_wasm_bindgen::from_value::<RunEvent>(value).ok());

            if let Some(event) = event {
                match &event {
                    RunEvent::RunStarted { .. } => {
                        active.set(true);
                        status.set("Scaffold run started.".to_owned());
                    }
                    RunEvent::PlanCreated { .. } => {
                        status.set("Immutable run plan created.".to_owned());
                    }
                    RunEvent::PolicyChecked { .. } => {
                        status.set("Outbound policy checked.".to_owned());
                    }
                    RunEvent::ScaffoldResponseProduced {
                        response: value, ..
                    } => {
                        response.set(Some(value.clone()));
                        status.set("Deterministic scaffold response produced.".to_owned());
                    }
                    RunEvent::RunCompleted { .. } => {
                        active.set(false);
                        status.set("Scaffold run completed.".to_owned());
                    }
                    RunEvent::RunCancelled { .. } => {
                        active.set(false);
                        status.set("Scaffold run cancelled.".to_owned());
                    }
                    RunEvent::RunFailed { error, .. } => {
                        active.set(false);
                        status.set("Scaffold run failed.".to_owned());
                        ui_error.set(Some(error_message(error)));
                    }
                }
                events.update(|items| items.push(event));
            } else {
                ui_error.set(Some(
                    "The desktop shell sent an invalid run event.".to_owned(),
                ));
            }
        }) as Box<dyn FnMut(JsValue)>);

        match tauri_listen(RUN_EVENT_NAME, &handler) {
            Ok(promise) => {
                spawn_local(async move {
                    if JsFuture::from(promise).await.is_err() {
                        ui_error.set(Some(
                            "The desktop shell could not subscribe to run events.".to_owned(),
                        ));
                    }
                });
            }
            Err(_) => {
                ui_error.set(Some(
                    "The desktop shell does not expose the run event channel.".to_owned(),
                ));
            }
        }

        handler.forget();
    }

    async fn invoke_tauri<T>(command: &str, args: &T) -> Result<JsValue, ()>
    where
        T: Serialize,
    {
        let args = serde_wasm_bindgen::to_value(args).map_err(|_| ())?;
        let promise = tauri_invoke(command, args).map_err(|_| ())?;
        JsFuture::from(promise).await.map_err(|_| ())
    }

    fn decode_start_response(value: JsValue) -> Result<StartScaffoldRunResponse, ()> {
        serde_wasm_bindgen::from_value(value).map_err(|_| ())
    }

    fn parse_privacy_boundary(value: &str) -> PrivacyBoundary {
        match value {
            "web_allowed" => PrivacyBoundary::WebAllowed,
            "hybrid_models" => PrivacyBoundary::HybridModels,
            "remote_preferred" => PrivacyBoundary::RemotePreferred,
            _ => PrivacyBoundary::DeviceOnly,
        }
    }

    fn parse_quality_effort(value: &str) -> QualityEffort {
        match value {
            "fast" => QualityEffort::Fast,
            "thorough" => QualityEffort::Thorough,
            "custom" => QualityEffort::Custom,
            _ => QualityEffort::Balanced,
        }
    }

    fn render_event(event: RunEvent) -> impl IntoView {
        let (title, detail) = event_content(&event);
        view! {
            <li class="event-item">
                <span class="event-glyph" aria-hidden="true">"›"</span>
                <div>
                    <strong>{title}</strong>
                    <span>{detail}</span>
                </div>
            </li>
        }
    }

    fn event_content(event: &RunEvent) -> (&'static str, String) {
        match event {
            RunEvent::RunStarted {
                privacy_boundary,
                quality_effort,
                ..
            } => (
                "run.started",
                format!(
                    "boundary={} effort={}",
                    privacy_boundary.label(),
                    quality_effort.label()
                ),
            ),
            RunEvent::PlanCreated { plan, .. } => (
                "plan.created",
                format!("steps={} immutable=true", plan.steps().len()),
            ),
            RunEvent::PolicyChecked { summary, .. } => (
                "policy.checked",
                format!("outbound_allowed={}", summary.outbound_operations_allowed),
            ),
            RunEvent::ScaffoldResponseProduced { .. } => (
                "response.produced",
                "kind=deterministic_scaffold".to_owned(),
            ),
            RunEvent::RunCompleted { summary, .. } => (
                "run.completed",
                format!("completed_steps={}", summary.completed_steps),
            ),
            RunEvent::RunCancelled { summary, .. } => (
                "run.cancelled",
                format!("completed_steps={}", summary.completed_steps),
            ),
            RunEvent::RunFailed { error, .. } => ("run.failed", error_message(error)),
        }
    }

    fn error_message(error: &ApplicationError) -> String {
        match error {
            ApplicationError::InvalidRequest { message } => message.clone(),
            ApplicationError::UnsupportedProtocol { .. } => {
                "The desktop and core protocol versions do not match.".to_owned()
            }
            ApplicationError::OutboundDenied { .. } => {
                "The requested outbound operation is blocked by the scaffold policy.".to_owned()
            }
            ApplicationError::RunAlreadyActive => "A scaffold run is already active.".to_owned(),
            ApplicationError::Cancelled { .. } => "The scaffold run was cancelled.".to_owned(),
            ApplicationError::Unavailable { component } => format!("{component} is unavailable."),
            ApplicationError::Internal { safe_message } => safe_message.clone(),
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(browser::App);
}
