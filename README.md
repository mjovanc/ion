# ion

A fast, privacy-respecting coding assistant to run AI models on your machine.

## MVP

The first MVP focuses on only three product features:

- Multiple saved conversations.
- A common interface for chatting with different local models through Ollama.
- Token usage for the current conversation in the right sidebar.

ion discovers models from Ollama at `127.0.0.1:11434`, streams local responses, supports cancellation, and saves conversations on the device. Start Ollama and install at least one model before opening ion. Arbitrary local-network and internet model endpoints are not allowed.

## Project layout

### Apps

- `ion-desktop` is the small Tauri desktop shell. It starts the app and connects the UI to the core.
- `ion-ui` is the Leptos user interface shown in the desktop window.

### Crates

- `ion-core` runs the application logic. It coordinates conversations, models, storage, and cancellation without depending on Tauri or the UI.
- `ion-models` defines the common model interface. Local model integrations will live behind this boundary so the rest of ion does not depend on a specific runtime.
- `ion-protocol` contains the shared data sent between the UI, desktop shell, and core.
- `ion-security` decides whether an operation is allowed. The default boundary is device-only.
- `ion-store` saves bounded conversations, messages, model selections, and token usage in one local JSON file.

## Future

These are intentionally not part of the MVP. They can be added as separate crates when the basic chat experience needs them:

- `ion-tools` will let models use explicitly permitted tools.
- `ion-research` will handle search, fetched sources, and evidence.
- `ion-quality` will review answers and verify claims against evidence.

Other features such as cloud providers, file access, code execution, agents, extensions, and telemetry are also out of scope for the MVP.

## Principles

- Local and device-only by default.
- Keep the desktop shell thin and the core independent of UI frameworks.
- Use small typed boundaries between features.
- Keep user input, model output, queues, and event history bounded and cancellable.
- Do not expose secrets, raw provider payloads, or private operational data.
