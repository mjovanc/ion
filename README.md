# ion

[![build](https://img.shields.io/github/actions/workflow/status/mjovanc/ion/ci.yml?branch=main)](https://github.com/mjovanc/ion/actions/workflows/ci.yml)

A fast, privacy-respecting coding assistant to run AI models on your machine.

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
