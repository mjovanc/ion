#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod browser {
    use ion_protocol::{
        AppSnapshot, ApplicationError, CURRENT_PROTOCOL_VERSION, CancelChatRunResponse, ChatEvent,
        ChatMessage, Conversation, ConversationId, ConversationRequest, ConversationSummary,
        CreateConversationRequest, LocalRuntimeStatus, MessageId, MessageRole, MessageStatus,
        ModelDescriptor, ModelSelection, SetConversationModelRequest, StartChatRunRequest,
        StartChatRunResponse,
    };
    use js_sys::{Promise, Reflect};
    use leptos::prelude::*;
    use leptos::task::spawn_local;
    use serde::Serialize;
    use wasm_bindgen::{JsCast, closure::Closure, prelude::*};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{KeyboardEvent, PointerEvent};

    const CHAT_EVENT_NAME: &str = "ion://chat-event";
    const DEFAULT_CONVERSATION_PANE_WIDTH: i32 = 240;
    const DEFAULT_USAGE_PANE_WIDTH: i32 = 216;
    const CONVERSATION_PANE_MIN_WIDTH: i32 = 180;
    const USAGE_PANE_MIN_WIDTH: i32 = 180;
    const CENTER_PANE_MIN_WIDTH: i32 = 300;
    const PANE_DIVIDER_WIDTH: i32 = 6;
    const KEYBOARD_RESIZE_STEP: i32 = 16;

    #[derive(Serialize)]
    struct CommandArgs<T> {
        input: T,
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
        let conversations = RwSignal::new(Vec::<ConversationSummary>::new());
        let active_conversation = RwSignal::new(None::<Conversation>);
        let models = RwSignal::new(Vec::<ModelDescriptor>::new());
        let runtime_status = RwSignal::new(LocalRuntimeStatus::Unavailable {
            safe_message: "Checking the local model runtime…".to_owned(),
        });
        let prompt = RwSignal::new(String::new());
        let generating = RwSignal::new(false);
        let pending_delete = RwSignal::new(None::<ConversationId>);
        let status = RwSignal::new("Loading local conversations…".to_owned());
        let ui_error = RwSignal::new(None::<String>);
        let conversation_pane_width = RwSignal::new(DEFAULT_CONVERSATION_PANE_WIDTH);
        let usage_pane_width = RwSignal::new(DEFAULT_USAGE_PANE_WIDTH);
        let conversation_resizing = RwSignal::new(false);
        let usage_resizing = RwSignal::new(false);

        subscribe_to_chat_events(
            conversations,
            active_conversation,
            generating,
            status,
            ui_error,
        );
        refresh_app(
            conversations,
            active_conversation,
            models,
            runtime_status,
            status,
            ui_error,
        );

        let new_conversation = move |_| {
            pending_delete.set(None);
            create_new_conversation(conversations, active_conversation, models, status, ui_error);
        };

        let refresh_models = move |_| {
            refresh_app(
                conversations,
                active_conversation,
                models,
                runtime_status,
                status,
                ui_error,
            );
        };

        let change_model = move |event| {
            let selected_key = event_target_value(&event);
            let selected_model = models
                .get_untracked()
                .into_iter()
                .find(|model| model_key(&model.selection) == selected_key)
                .map(|model| model.selection);
            let conversation_id = active_conversation
                .get_untracked()
                .map(|conversation| conversation.summary.conversation_id);
            let (Some(selected_model), Some(conversation_id)) = (selected_model, conversation_id)
            else {
                return;
            };
            ui_error.set(None);
            status.set("Changing local model…".to_owned());
            spawn_local(async move {
                let request = SetConversationModelRequest {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    conversation_id,
                    selected_model,
                };
                match invoke_input::<_, ConversationSummary>("set_conversation_model", request)
                    .await
                {
                    Ok(summary) => {
                        upsert_conversation(conversations, summary.clone());
                        active_conversation.update(|current| {
                            if let Some(conversation) = current {
                                conversation.summary = summary;
                            }
                        });
                        status.set("Model selected.".to_owned());
                    }
                    Err(error) => {
                        ui_error.set(Some(error_message(&error)));
                        status.set("Could not change model.".to_owned());
                    }
                }
            });
        };

        let send_message = move |_| {
            let prompt_value = prompt.get_untracked();
            if prompt_value.trim().is_empty() {
                ui_error.set(Some("Enter a message before sending.".to_owned()));
                return;
            }
            let Some(conversation_id) = active_conversation
                .get_untracked()
                .map(|conversation| conversation.summary.conversation_id)
            else {
                ui_error.set(Some(
                    "Create a conversation before sending a message.".to_owned(),
                ));
                return;
            };
            generating.set(true);
            ui_error.set(None);
            status.set("Starting local generation…".to_owned());
            spawn_local(async move {
                let request = StartChatRunRequest {
                    protocol_version: CURRENT_PROTOCOL_VERSION,
                    conversation_id,
                    prompt: prompt_value,
                };
                match invoke_input::<_, StartChatRunResponse>("begin_chat_run", request).await {
                    Ok(_) => prompt.set(String::new()),
                    Err(error) => {
                        generating.set(false);
                        ui_error.set(Some(error_message(&error)));
                        status.set("Could not start generation.".to_owned());
                    }
                }
            });
        };

        let cancel_generation = move |_| {
            status.set("Cancelling response…".to_owned());
            ui_error.set(None);
            spawn_local(async move {
                match invoke_command::<_, CancelChatRunResponse>("cancel_active_chat_run", &())
                    .await
                {
                    Ok(response) if response.cancelled => {}
                    Ok(_) => {
                        generating.set(false);
                        status.set("No generation was active.".to_owned());
                    }
                    Err(error) => ui_error.set(Some(error_message(&error))),
                }
            });
        };

        let begin_conversation_resize = move |event: PointerEvent| {
            if event.button() != 0 {
                return;
            }
            event.prevent_default();
            capture_pointer(&event);
            usage_resizing.set(false);
            conversation_resizing.set(true);
        };

        let begin_usage_resize = move |event: PointerEvent| {
            if event.button() != 0 {
                return;
            }
            event.prevent_default();
            capture_pointer(&event);
            conversation_resizing.set(false);
            usage_resizing.set(true);
        };

        let resize_panes = move |event: PointerEvent| {
            if conversation_resizing.get() {
                conversation_pane_width.set(constrain_conversation_pane_width(
                    event.client_x(),
                    usage_pane_width.get_untracked(),
                ));
            }

            if usage_resizing.get() {
                usage_pane_width.set(constrain_usage_pane_width(
                    viewport_width() - event.client_x(),
                    conversation_pane_width.get_untracked(),
                ));
            }
        };

        let resize_conversation_with_keyboard = move |event: KeyboardEvent| {
            let current_width = conversation_pane_width.get_untracked();
            let next_width = match event.key().as_str() {
                "ArrowLeft" => current_width - KEYBOARD_RESIZE_STEP,
                "ArrowRight" => current_width + KEYBOARD_RESIZE_STEP,
                "Home" => CONVERSATION_PANE_MIN_WIDTH,
                "End" => maximum_conversation_pane_width(usage_pane_width.get_untracked()),
                _ => return,
            };
            event.prevent_default();
            conversation_pane_width.set(constrain_conversation_pane_width(
                next_width,
                usage_pane_width.get_untracked(),
            ));
        };

        let resize_usage_with_keyboard = move |event: KeyboardEvent| {
            let current_width = usage_pane_width.get_untracked();
            let next_width = match event.key().as_str() {
                "ArrowLeft" => current_width + KEYBOARD_RESIZE_STEP,
                "ArrowRight" => current_width - KEYBOARD_RESIZE_STEP,
                "Home" => USAGE_PANE_MIN_WIDTH,
                "End" => maximum_usage_pane_width(conversation_pane_width.get_untracked()),
                _ => return,
            };
            event.prevent_default();
            usage_pane_width.set(constrain_usage_pane_width(
                next_width,
                conversation_pane_width.get_untracked(),
            ));
        };

        view! {
            <main class="app-shell">
                <header class="titlebar">
                    <div class="brand">
                        <span class="brand-mark" aria-hidden="true">"◆"</span>
                        <h1>"ion"</h1>
                        <span>"local AI chat"</span>
                    </div>
                    <div class="titlebar-status" aria-live="polite">
                        <span class=move || if generating.get() { "status-dot is-active" } else { "status-dot" } aria-hidden="true"></span>
                        {move || status.get()}
                    </div>
                </header>

                <div
                    class=move || {
                        if conversation_resizing.get() || usage_resizing.get() {
                            "chat-layout is-resizing"
                        } else {
                            "chat-layout"
                        }
                    }
                    style=move || format!(
                        "--conversation-pane-width: {}px; --usage-pane-width: {}px;",
                        conversation_pane_width.get(),
                        usage_pane_width.get(),
                    )
                    on:pointermove=resize_panes
                    on:pointerup=move |_event: PointerEvent| {
                        conversation_resizing.set(false);
                        usage_resizing.set(false);
                    }
                    on:pointercancel=move |_event: PointerEvent| {
                        conversation_resizing.set(false);
                        usage_resizing.set(false);
                    }
                >
                    <aside class="conversation-pane" aria-label="Conversations">
                        <header class="pane-header">
                            <h2>"Conversations"</h2>
                            <button type="button" class="icon-button" title="New conversation" aria-label="New conversation" on:click=new_conversation>"+"</button>
                        </header>
                        <nav class="conversation-list" aria-label="Saved conversations">
                            <For
                                each=move || conversation_ids(conversations)
                                key=|conversation_id| conversation_id.clone()
                                children=move |conversation_id| {
                                    let select_id = conversation_id.clone();
                                    let delete_id = conversation_id.clone();
                                    let row_id = conversation_id.clone();
                                    let title_id = conversation_id.clone();
                                    let model_id = conversation_id.clone();
                                    view! {
                                        <div class=move || {
                                            let selected = active_conversation
                                                .get()
                                                .is_some_and(|conversation| conversation.summary.conversation_id == row_id);
                                            let confirming = pending_delete
                                                .get()
                                                .as_ref()
                                                .is_some_and(|conversation_id| conversation_id == &row_id);
                                            match (selected, confirming) {
                                                (true, true) => "conversation-row is-selected is-delete-pending",
                                                (true, false) => "conversation-row is-selected",
                                                (false, true) => "conversation-row is-delete-pending",
                                                (false, false) => "conversation-row",
                                            }
                                        }>
                                            <button
                                                type="button"
                                                class="conversation-select"
                                                on:click=move |_| {
                                                    pending_delete.set(None);
                                                    load_one_conversation(select_id.clone(), active_conversation, status, ui_error);
                                                }
                                            >
                                                <span class="conversation-title">{move || conversation_title(conversations, &title_id)}</span>
                                                <span class="conversation-model">{move || conversation_model(conversations, &model_id)}</span>
                                            </button>
                                            <button
                                                type="button"
                                                class="conversation-delete"
                                                title="Delete conversation"
                                                aria-label="Delete conversation"
                                                disabled=move || generating.get()
                                                on:click=move |_| {
                                                    let confirmed = pending_delete
                                                        .get_untracked()
                                                        .as_ref()
                                                        .is_some_and(|conversation_id| conversation_id == &delete_id);
                                                    if confirmed {
                                                        pending_delete.set(None);
                                                        delete_one_conversation(
                                                            delete_id.clone(),
                                                            conversations,
                                                            active_conversation,
                                                            status,
                                                            ui_error,
                                                        );
                                                    } else {
                                                        pending_delete.set(Some(delete_id.clone()));
                                                        ui_error.set(None);
                                                        status.set("Press Delete to confirm removal.".to_owned());
                                                    }
                                                }
                                            >"×"</button>
                                        </div>
                                    }
                                }
                            />
                        </nav>
                    </aside>

                    <div
                        class=move || if conversation_resizing.get() { "pane-divider is-active" } else { "pane-divider" }
                        role="separator"
                        tabindex="0"
                        aria-orientation="vertical"
                        aria-label="Resize conversations sidebar"
                        aria-valuemin=CONVERSATION_PANE_MIN_WIDTH.to_string()
                        aria-valuemax=move || maximum_conversation_pane_width(usage_pane_width.get()).to_string()
                        aria-valuenow=move || conversation_pane_width.get().to_string()
                        on:pointerdown=begin_conversation_resize
                        on:keydown=resize_conversation_with_keyboard
                    ></div>

                    <section class="chat-pane" aria-labelledby="active-conversation-title">
                        <header class="chat-header">
                            <div class="chat-tab">
                                <span class="chat-tab-mark" aria-hidden="true">"◇"</span>
                                <h2 id="active-conversation-title">{move || active_title(active_conversation)}</h2>
                            </div>
                        </header>

                        <div class="message-scroll" aria-live="polite">
                            <div class=move || if message_ids(active_conversation).is_empty() { "empty-chat" } else { "empty-chat is-hidden" }>
                                <span class="empty-mark" aria-hidden="true">"◆"</span>
                                <h3>"Start a local conversation"</h3>
                                <p>"Choose an installed model, then send a message below."</p>
                            </div>
                            <div class="message-list">
                                <For
                                    each=move || message_ids(active_conversation)
                                    key=|message_id| message_id.clone()
                                    children=move |message_id| {
                                        let class_id = message_id.clone();
                                        let label_id = message_id.clone();
                                        let status_id = message_id.clone();
                                        view! {
                                            <article class=move || message_class(active_conversation, &class_id)>
                                                <header>
                                                    <strong>{move || message_label(active_conversation, &label_id)}</strong>
                                                    <span>{move || message_status(active_conversation, &status_id)}</span>
                                                </header>
                                                <p>{move || message_content(active_conversation, &message_id)}</p>
                                            </article>
                                        }
                                    }
                                />
                            </div>
                        </div>

                        <form class="composer" on:submit=move |event| {
                            event.prevent_default();
                            send_message(event);
                        }>
                            <label class="visually-hidden" for="prompt">"Message"</label>
                            <textarea
                                id="prompt"
                                rows="3"
                                placeholder="Ask the local model…"
                                disabled=move || generating.get() || active_conversation.get().is_none()
                                prop:value=move || prompt.get()
                                on:input=move |event| prompt.set(event_target_value(&event))
                            ></textarea>
                            <div class="composer-footer">
                                <div class="composer-meta">
                                    <div class="model-controls">
                                        <label class="visually-hidden" for="model-select">"Model"</label>
                                        <select
                                            id="model-select"
                                            title="Model used for this conversation"
                                            disabled=move || generating.get() || models.get().is_empty()
                                            prop:value=move || active_model_key(active_conversation)
                                            on:change=change_model
                                        >
                                            <option value="" disabled=true selected=move || active_model_key(active_conversation).is_empty()>"Select a local model"</option>
                                            <For
                                                each=move || models.get()
                                                key=|model| model_key(&model.selection)
                                                children=move |model| {
                                                    let value = model_key(&model.selection);
                                                    view! { <option value=value>{model.display_name}</option> }
                                                }
                                            />
                                        </select>
                                        <button
                                            type="button"
                                            class="icon-button refresh-button"
                                            title="Refresh local models"
                                            aria-label="Refresh local models"
                                            on:click=refresh_models
                                            disabled=move || generating.get()
                                        >"↻"</button>
                                    </div>
                                    <p class="error-message" role="alert">{move || ui_error.get().unwrap_or_default()}</p>
                                </div>
                                <div class="composer-actions">
                                    <button type="button" class="quiet-button" on:click=cancel_generation disabled=move || !generating.get()>"Cancel"</button>
                                    <button type="submit" class="send-button" disabled=move || generating.get() || active_conversation.get().is_none()>"Send"</button>
                                </div>
                            </div>
                        </form>
                    </section>

                    <div
                        class=move || if usage_resizing.get() { "pane-divider is-active" } else { "pane-divider" }
                        role="separator"
                        tabindex="0"
                        aria-orientation="vertical"
                        aria-label="Resize token usage sidebar"
                        aria-valuemin=USAGE_PANE_MIN_WIDTH.to_string()
                        aria-valuemax=move || maximum_usage_pane_width(conversation_pane_width.get()).to_string()
                        aria-valuenow=move || usage_pane_width.get().to_string()
                        on:pointerdown=begin_usage_resize
                        on:keydown=resize_usage_with_keyboard
                    ></div>

                    <aside class="usage-pane" aria-label="Conversation token usage">
                        <header class="pane-header">
                            <h2>"Tokens"</h2>
                            <span>"current chat"</span>
                        </header>
                        <section class="usage-section">
                            <h3>"Usage"</h3>
                            <dl class="inspector-list">
                                <div><dt>"Total"</dt><dd>{move || total_tokens(active_conversation).to_string()}</dd></div>
                                <div><dt>"Input"</dt><dd>{move || input_tokens(active_conversation).to_string()}</dd></div>
                                <div><dt>"Output"</dt><dd>{move || output_tokens(active_conversation).to_string()}</dd></div>
                            </dl>
                            <p class="usage-note">"Counts are reported by the model runtime after each completed response."</p>
                        </section>
                        <section class="usage-section">
                            <h3>"Local model"</h3>
                            <dl class="inspector-list">
                                <div><dt>"Runtime"</dt><dd>{move || runtime_label(runtime_status)}</dd></div>
                                <div><dt>"Model"</dt><dd class="selected-model-name">{move || active_model_name(active_conversation)}</dd></div>
                            </dl>
                            <p class="usage-note">{move || runtime_detail(runtime_status)}</p>
                        </section>
                    </aside>
                </div>

                <footer class="statusbar">
                    <span>"Device only"</span>
                    <div>
                        <span>{move || runtime_label(runtime_status)}</span>
                        <span>{move || active_model_name(active_conversation)}</span>
                        <span>{move || format!("{} tokens", total_tokens(active_conversation))}</span>
                    </div>
                </footer>
            </main>
        }
    }

    fn capture_pointer(event: &PointerEvent) {
        if let Some(target) = event.current_target()
            && let Ok(element) = target.dyn_into::<web_sys::Element>()
        {
            let _ = element.set_pointer_capture(event.pointer_id());
        }
    }

    fn viewport_width() -> i32 {
        web_sys::window()
            .and_then(|window| window.inner_width().ok())
            .and_then(|width| width.as_f64())
            .map(|width| width.round() as i32)
            .unwrap_or(1080)
    }

    fn maximum_conversation_pane_width(usage_width: i32) -> i32 {
        (viewport_width() - usage_width - CENTER_PANE_MIN_WIDTH - PANE_DIVIDER_WIDTH * 2)
            .max(CONVERSATION_PANE_MIN_WIDTH)
    }

    fn maximum_usage_pane_width(conversation_width: i32) -> i32 {
        (viewport_width() - conversation_width - CENTER_PANE_MIN_WIDTH - PANE_DIVIDER_WIDTH * 2)
            .max(USAGE_PANE_MIN_WIDTH)
    }

    fn constrain_conversation_pane_width(candidate: i32, usage_width: i32) -> i32 {
        candidate.clamp(
            CONVERSATION_PANE_MIN_WIDTH,
            maximum_conversation_pane_width(usage_width),
        )
    }

    fn constrain_usage_pane_width(candidate: i32, conversation_width: i32) -> i32 {
        candidate.clamp(
            USAGE_PANE_MIN_WIDTH,
            maximum_usage_pane_width(conversation_width),
        )
    }

    fn refresh_app(
        conversations: RwSignal<Vec<ConversationSummary>>,
        active_conversation: RwSignal<Option<Conversation>>,
        models: RwSignal<Vec<ModelDescriptor>>,
        runtime_status: RwSignal<LocalRuntimeStatus>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        status.set("Loading local conversations…".to_owned());
        ui_error.set(None);
        spawn_local(async move {
            match invoke_command::<_, AppSnapshot>("load_app", &()).await {
                Ok(snapshot) => {
                    conversations.set(snapshot.conversations);
                    active_conversation.set(snapshot.active_conversation);
                    models.set(snapshot.models);
                    runtime_status.set(snapshot.runtime_status);
                    status.set("Ready.".to_owned());
                }
                Err(error) => {
                    status.set("Could not load ion.".to_owned());
                    ui_error.set(Some(error_message(&error)));
                }
            }
        });
    }

    fn create_new_conversation(
        conversations: RwSignal<Vec<ConversationSummary>>,
        active_conversation: RwSignal<Option<Conversation>>,
        models: RwSignal<Vec<ModelDescriptor>>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        let selected_model = models
            .get_untracked()
            .first()
            .map(|model| model.selection.clone());
        status.set("Creating conversation…".to_owned());
        ui_error.set(None);
        spawn_local(async move {
            let request = CreateConversationRequest {
                protocol_version: CURRENT_PROTOCOL_VERSION,
                selected_model,
            };
            match invoke_input::<_, Conversation>("create_conversation", request).await {
                Ok(conversation) => {
                    upsert_conversation(conversations, conversation.summary.clone());
                    active_conversation.set(Some(conversation));
                    status.set("New conversation ready.".to_owned());
                }
                Err(error) => {
                    status.set("Could not create conversation.".to_owned());
                    ui_error.set(Some(error_message(&error)));
                }
            }
        });
    }

    fn load_one_conversation(
        conversation_id: ConversationId,
        active_conversation: RwSignal<Option<Conversation>>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        status.set("Loading conversation…".to_owned());
        ui_error.set(None);
        spawn_local(async move {
            let request = ConversationRequest {
                protocol_version: CURRENT_PROTOCOL_VERSION,
                conversation_id,
            };
            match invoke_input::<_, Conversation>("get_conversation", request).await {
                Ok(conversation) => {
                    active_conversation.set(Some(conversation));
                    status.set("Ready.".to_owned());
                }
                Err(error) => {
                    status.set("Could not load conversation.".to_owned());
                    ui_error.set(Some(error_message(&error)));
                }
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn delete_one_conversation(
        conversation_id: ConversationId,
        conversations: RwSignal<Vec<ConversationSummary>>,
        active_conversation: RwSignal<Option<Conversation>>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        status.set("Deleting conversation…".to_owned());
        ui_error.set(None);
        spawn_local(async move {
            let request = ConversationRequest {
                protocol_version: CURRENT_PROTOCOL_VERSION,
                conversation_id: conversation_id.clone(),
            };
            match invoke_input::<_, bool>("delete_conversation", request).await {
                Ok(true) => {
                    conversations.update(|items| {
                        items.retain(|item| item.conversation_id != conversation_id)
                    });
                    let removed_active =
                        active_conversation
                            .get_untracked()
                            .is_some_and(|conversation| {
                                conversation.summary.conversation_id == conversation_id
                            });
                    if removed_active {
                        if let Some(next) = conversations
                            .get_untracked()
                            .first()
                            .map(|item| item.conversation_id.clone())
                        {
                            load_one_conversation(next, active_conversation, status, ui_error);
                        } else {
                            active_conversation.set(None);
                        }
                    }
                    status.set("Conversation deleted.".to_owned());
                }
                Ok(false) => status.set("Conversation was already deleted.".to_owned()),
                Err(error) => {
                    status.set("Could not delete conversation.".to_owned());
                    ui_error.set(Some(error_message(&error)));
                }
            }
        });
    }

    fn subscribe_to_chat_events(
        conversations: RwSignal<Vec<ConversationSummary>>,
        active_conversation: RwSignal<Option<Conversation>>,
        generating: RwSignal<bool>,
        status: RwSignal<String>,
        ui_error: RwSignal<Option<String>>,
    ) {
        let handler = Closure::wrap(Box::new(move |raw_event: JsValue| {
            let event = Reflect::get(&raw_event, &JsValue::from_str("payload"))
                .ok()
                .and_then(|payload| serde_wasm_bindgen::from_value::<ChatEvent>(payload).ok());
            let Some(event) = event else {
                ui_error.set(Some(
                    "The desktop shell sent an invalid chat event.".to_owned(),
                ));
                generating.set(false);
                return;
            };

            match event {
                ChatEvent::GenerationStarted {
                    conversation,
                    user_message,
                    assistant_message,
                    ..
                } => {
                    generating.set(true);
                    status.set("Generating locally…".to_owned());
                    upsert_conversation(conversations, conversation.clone());
                    let conversation_id = conversation.conversation_id.clone();
                    update_open_conversation(active_conversation, &conversation_id, |open| {
                        open.summary = conversation;
                        open.messages.push(user_message);
                        open.messages.push(assistant_message);
                    });
                }
                ChatEvent::GenerationDelta {
                    conversation_id,
                    message_id,
                    delta,
                    ..
                } => update_open_conversation(active_conversation, &conversation_id, |open| {
                    if let Some(message) = open
                        .messages
                        .iter_mut()
                        .find(|message| message.message_id == message_id)
                    {
                        message.content.push_str(&delta);
                    }
                }),
                ChatEvent::GenerationCompleted {
                    conversation,
                    message,
                    ..
                } => {
                    generating.set(false);
                    status.set("Response complete.".to_owned());
                    upsert_conversation(conversations, conversation.clone());
                    replace_open_message(active_conversation, conversation, message);
                }
                ChatEvent::GenerationCancelled {
                    conversation,
                    message,
                    ..
                } => {
                    generating.set(false);
                    status.set("Response cancelled.".to_owned());
                    upsert_conversation(conversations, conversation.clone());
                    replace_open_message(active_conversation, conversation, message);
                }
                ChatEvent::GenerationFailed {
                    conversation_id,
                    message,
                    error,
                    ..
                } => {
                    generating.set(false);
                    status.set("Generation failed.".to_owned());
                    ui_error.set(Some(error_message(&error)));
                    if let Some(message) = message {
                        update_open_conversation(active_conversation, &conversation_id, |open| {
                            replace_message(open, message)
                        });
                    }
                }
            }
        }) as Box<dyn FnMut(JsValue)>);

        match tauri_listen(CHAT_EVENT_NAME, &handler) {
            Ok(promise) => spawn_local(async move {
                if JsFuture::from(promise).await.is_err() {
                    ui_error.set(Some(
                        "The desktop shell could not subscribe to chat events.".to_owned(),
                    ));
                }
            }),
            Err(_) => ui_error.set(Some(
                "The desktop shell does not expose the chat event channel.".to_owned(),
            )),
        }
        handler.forget();
    }

    fn update_open_conversation<F>(
        active_conversation: RwSignal<Option<Conversation>>,
        conversation_id: &ConversationId,
        update: F,
    ) where
        F: FnOnce(&mut Conversation),
    {
        active_conversation.update(|current| {
            if let Some(conversation) = current
                && &conversation.summary.conversation_id == conversation_id
            {
                update(conversation);
            }
        });
    }

    fn replace_open_message(
        active_conversation: RwSignal<Option<Conversation>>,
        summary: ConversationSummary,
        message: ChatMessage,
    ) {
        let conversation_id = summary.conversation_id.clone();
        update_open_conversation(active_conversation, &conversation_id, |open| {
            open.summary = summary;
            replace_message(open, message);
        });
    }

    fn replace_message(conversation: &mut Conversation, replacement: ChatMessage) {
        if let Some(message) = conversation
            .messages
            .iter_mut()
            .find(|message| message.message_id == replacement.message_id)
        {
            *message = replacement;
        }
    }

    fn upsert_conversation(
        conversations: RwSignal<Vec<ConversationSummary>>,
        summary: ConversationSummary,
    ) {
        conversations.update(|items| {
            if let Some(existing) = items
                .iter_mut()
                .find(|item| item.conversation_id == summary.conversation_id)
            {
                *existing = summary;
            } else {
                items.push(summary);
            }
            items.sort_by_key(|item| std::cmp::Reverse(item.updated_at_ms));
        });
    }

    async fn invoke_input<T, R>(command: &str, input: T) -> Result<R, ApplicationError>
    where
        T: Serialize,
        R: serde::de::DeserializeOwned,
    {
        invoke_command(command, &CommandArgs { input }).await
    }

    async fn invoke_command<T, R>(command: &str, args: &T) -> Result<R, ApplicationError>
    where
        T: Serialize,
        R: serde::de::DeserializeOwned,
    {
        let args = serde_wasm_bindgen::to_value(args).map_err(|_| internal_ipc_error())?;
        let promise = tauri_invoke(command, args).map_err(|_| internal_ipc_error())?;
        let value = JsFuture::from(promise)
            .await
            .map_err(decode_application_error)?;
        serde_wasm_bindgen::from_value(value).map_err(|_| internal_ipc_error())
    }

    fn decode_application_error(value: JsValue) -> ApplicationError {
        serde_wasm_bindgen::from_value(value).unwrap_or_else(|_| internal_ipc_error())
    }

    fn internal_ipc_error() -> ApplicationError {
        ApplicationError::Internal {
            safe_message: "The desktop interface returned an invalid response.".to_owned(),
        }
    }

    fn conversation_title(
        conversations: RwSignal<Vec<ConversationSummary>>,
        conversation_id: &ConversationId,
    ) -> String {
        conversations
            .get()
            .into_iter()
            .find(|item| &item.conversation_id == conversation_id)
            .map(|item| item.title)
            .unwrap_or_else(|| "Conversation".to_owned())
    }

    fn conversation_ids(conversations: RwSignal<Vec<ConversationSummary>>) -> Vec<ConversationId> {
        conversations
            .get()
            .into_iter()
            .map(|item| item.conversation_id)
            .collect()
    }

    fn conversation_model(
        conversations: RwSignal<Vec<ConversationSummary>>,
        conversation_id: &ConversationId,
    ) -> String {
        conversations
            .get()
            .into_iter()
            .find(|item| &item.conversation_id == conversation_id)
            .and_then(|item| item.selected_model)
            .map(|model| model.model_id)
            .unwrap_or_else(|| "no model".to_owned())
    }

    fn active_title(active: RwSignal<Option<Conversation>>) -> String {
        active
            .get()
            .map(|conversation| conversation.summary.title)
            .unwrap_or_else(|| "No conversation".to_owned())
    }

    fn active_model_key(active: RwSignal<Option<Conversation>>) -> String {
        active
            .get()
            .and_then(|conversation| conversation.summary.selected_model)
            .map(|selection| model_key(&selection))
            .unwrap_or_default()
    }

    fn active_model_name(active: RwSignal<Option<Conversation>>) -> String {
        active
            .get()
            .and_then(|conversation| conversation.summary.selected_model)
            .map(|selection| selection.model_id)
            .unwrap_or_else(|| "Not selected".to_owned())
    }

    fn model_key(selection: &ModelSelection) -> String {
        format!("{}\n{}", selection.provider_id, selection.model_id)
    }

    fn message_ids(active: RwSignal<Option<Conversation>>) -> Vec<MessageId> {
        active
            .get()
            .map(|conversation| {
                conversation
                    .messages
                    .into_iter()
                    .map(|message| message.message_id)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn find_message(
        active: RwSignal<Option<Conversation>>,
        message_id: &MessageId,
    ) -> Option<ChatMessage> {
        active.get().and_then(|conversation| {
            conversation
                .messages
                .into_iter()
                .find(|message| &message.message_id == message_id)
        })
    }

    fn message_class(active: RwSignal<Option<Conversation>>, message_id: &MessageId) -> String {
        match find_message(active, message_id).map(|message| message.role) {
            Some(MessageRole::User) => "message message-user".to_owned(),
            _ => "message message-assistant".to_owned(),
        }
    }

    fn message_label(
        active: RwSignal<Option<Conversation>>,
        message_id: &MessageId,
    ) -> &'static str {
        match find_message(active, message_id).map(|message| message.role) {
            Some(MessageRole::User) => "You",
            _ => "Assistant",
        }
    }

    fn message_status(
        active: RwSignal<Option<Conversation>>,
        message_id: &MessageId,
    ) -> &'static str {
        match find_message(active, message_id).map(|message| message.status) {
            Some(MessageStatus::Streaming) => "generating",
            Some(MessageStatus::Cancelled) => "cancelled",
            Some(MessageStatus::Failed) => "failed",
            _ => "",
        }
    }

    fn message_content(active: RwSignal<Option<Conversation>>, message_id: &MessageId) -> String {
        find_message(active, message_id)
            .map(|message| message.content)
            .unwrap_or_default()
    }

    fn input_tokens(active: RwSignal<Option<Conversation>>) -> u64 {
        active
            .get()
            .map(|conversation| conversation.summary.token_usage.input_tokens)
            .unwrap_or(0)
    }

    fn output_tokens(active: RwSignal<Option<Conversation>>) -> u64 {
        active
            .get()
            .map(|conversation| conversation.summary.token_usage.output_tokens)
            .unwrap_or(0)
    }

    fn total_tokens(active: RwSignal<Option<Conversation>>) -> u64 {
        active
            .get()
            .map(|conversation| conversation.summary.token_usage.total_tokens())
            .unwrap_or(0)
    }

    fn runtime_label(status: RwSignal<LocalRuntimeStatus>) -> &'static str {
        match status.get() {
            LocalRuntimeStatus::Ready => "Ollama connected",
            LocalRuntimeStatus::Unavailable { .. } => "Ollama unavailable",
        }
    }

    fn runtime_detail(status: RwSignal<LocalRuntimeStatus>) -> String {
        match status.get() {
            LocalRuntimeStatus::Ready => {
                "Only the loopback connection on this device is allowed.".to_owned()
            }
            LocalRuntimeStatus::Unavailable { safe_message } => safe_message,
        }
    }

    fn error_message(error: &ApplicationError) -> String {
        match error {
            ApplicationError::InvalidRequest { message } => message.clone(),
            ApplicationError::UnsupportedProtocol { .. } => {
                "The desktop and UI protocol versions do not match.".to_owned()
            }
            ApplicationError::ConversationNotFound => {
                "The conversation could not be found.".to_owned()
            }
            ApplicationError::ModelNotSelected => {
                "Select a local model before sending a message.".to_owned()
            }
            ApplicationError::ModelUnavailable { safe_message }
            | ApplicationError::StoreUnavailable { safe_message }
            | ApplicationError::Internal { safe_message } => safe_message.clone(),
            ApplicationError::ModelConnectionDenied => {
                "The selected model connection is not permitted.".to_owned()
            }
            ApplicationError::RunAlreadyActive => {
                "Cancel the active response before starting another.".to_owned()
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {
    leptos::mount::mount_to_body(browser::App);
}
