# cog contributor guide

## Non-negotiables

- Keep changes within the requested milestone and preserve unrelated work.
- Do not add a CLI, a `tests/` directory, or test suites until the project explicitly asks for them.
- Do not add code comments unless explicitly requested.
- Never claim a provider, model, search, security control, or storage capability works unless it is implemented and verified.

## Architecture and data boundaries

- Keep public cross-layer types in `cog-protocol` and version their changes deliberately.
- Keep orchestration in `cog-core`; it must remain independent of Tauri, Leptos, DOM, and WebView APIs.
- Keep model, research, tool, storage, quality, and security crates behind small typed trait boundaries.
- Prefer explicit errors, immutable value types, and small modules over framework-specific abstractions.
- Never expose chain-of-thought, secret values, raw provider payloads, or unredacted operational data through protocol types, events, logs, or errors.
- Make every queue, event history, cache, input, output, and streamed payload bounded before it can grow with user or provider input.

## Privacy and security

- `DeviceOnly` is the default privacy boundary. Every future outbound action must pass through `cog-security` before it can use a network-capable implementation.
- Do not add networking, telemetry, analytics, filesystem, shell, browser automation, model inference, or provider behavior without explicit product scope, typed policy support, and a least-privilege design.
- Treat the WebView as untrusted. Validate every IPC input at the command boundary and enforce length, count, format, and cancellation limits in the core.
- Keep Tauri commands thin and typed. Commands translate IPC only; policy, validation, and orchestration belong in `cog-core`.
- Declare every app command as a named permission and grant it only to the intended window. Grant individual event permissions instead of default permission bundles.
- Do not add a Tauri plugin, remote capability, new window, or permission bundle without documenting its required capability and threat boundary in the same change.
- `withGlobalTauri` remains enabled only because the Trunk and wasm-bindgen integration needs it. Do not load remote, third-party, or user-controlled scripts, HTML, or frames into the WebView.
- Keep the production CSP local-only and as restrictive as the WASM frontend permits. Do not add remote origins, `unsafe-inline`, shell, filesystem, HTTP, updater, or plugin permissions without an approved feature.
- Secrets belong behind the store and security boundaries. Never serialize secret values or include them in diagnostics.

## Performance and resource discipline

- Treat idle CPU, resident memory, input latency, launch time, and binary size as product requirements. Measure a release build on target hardware before claiming a performance improvement.
- Avoid polling, busy loops, background retries, unbounded channels, event floods, and continuous animation. Use event-driven state and stop work when a run, component, or window is no longer active.
- Coalesce high-frequency run progress before crossing the Tauri event boundary. Keep the UI event history bounded and use virtualization or progressive disclosure for large histories.
- Keep CPU-heavy work off the Tauri event loop. Use bounded, cancellable worker work and return control to the runtime promptly.
- Prefer one main WebView. Do not add hidden, background, or auxiliary WebViews to solve ordinary layout or state problems.
- Keep dependencies and enabled features minimal. Audit duplicate crates and feature activation before adding a dependency; avoid git dependencies unless explicitly approved.
- The release profile is intentional: performance-focused optimization, ThinLTO, one codegen unit, stripped symbols, and abort-on-panic. Change it only with a measured reason.

## Tauri implementation

- Keep capabilities in dedicated files and target them to named windows. Do not use wildcard windows, remote URLs, or `core:default`.
- Use named app permissions for every invoke command and enable `removeUnusedCommands` for production builds.
- Emit typed, sanitized events at a bounded rate. Do not use events as a high-volume transport or ask the UI to parse log strings.
- Keep the native shell small. Prefer core services over Tauri state that grows without a lifetime or ownership rule.
- Keep development on `trunk serve` and production on a locked release Trunk build; never package a hot-reload development asset set.
- Keep Trunk pinned in `apps/cog-ui/Trunk.toml`; do not add Trunk proxies or arbitrary hooks.
- Keep generated `target/` and frontend `dist/` output out of Tauri's native watcher; frontend hot reload owns frontend rebuilds.
- Review CSP, capabilities, permissions, commands, plugins, window creation, and build configuration together whenever one changes.

## Leptos and workbench UI

- Keep the frontend CSR-only and built with Trunk; do not introduce a JavaScript framework.
- Use typed protocol data and fine-grained Leptos signals. Prefer derived signals or `Memo` for derived state; use effects only to synchronize with non-reactive APIs.
- Use `<For/>` with stable keys for dynamic lists. Do not rebuild or clone large list state on a small update.
- Keep expensive DOM work out of input handlers. Break up work that risks blocking the WebView main thread and render only visible or necessary data.
- Prefer CSS state changes over JavaScript animation. Respect reduced motion, avoid timers for visual effects, and use `requestAnimationFrame` only for a visible, cancellable frame loop.
- Keep controls semantic, keyboard-accessible, responsive, and compatible with reduced motion.
- Preserve the local Darkmatter tokens, 4px spacing rhythm, low-contrast 1px separators, quiet neutral palette, and workbench information hierarchy.

## Rust quality and supply chain

- Use the pinned Rust toolchain in `rust-toolchain.toml`. The workspace MSRV is declared in the root manifest and must match the resolved dependency graph.
- Pin shared dependencies exactly in the root manifest and keep `Cargo.lock` in sync. Add the narrowest feature set that meets the requirement.
- Use safe Rust by default. Any `unsafe` code requires an explicit, scoped safety rationale and security review before it is added.
- Use `thiserror` for typed errors. Avoid `unwrap` or `expect` in runtime paths unless an invariant is genuinely unreachable.
- Do not block async runtimes with CPU or blocking I/O. Make cancellation cooperative and ensure handles, listeners, and tasks have an owner and shutdown path.
- Review dependency changes with `cargo tree -d` and `cargo tree -e features`. Resolve known vulnerability advisories rather than adding broad ignores.
- CI actions must use verified, full-length commit SHAs and minimal `GITHUB_TOKEN` permissions. Do not use `pull_request_target` for untrusted pull-request code.

## Verification

- Run `cargo fmt --all -- --check`.
- Run `cargo clippy --locked --workspace --all-targets -- -D warnings`.
- Run `cargo test --locked --workspace` when the affected packages support it.
- Run `cargo deny check advisories bans sources`.
- Run `cargo check --locked -p cog-ui --target wasm32-unknown-unknown`.
- Run `trunk build --release --locked` from `apps/cog-ui` when frontend build settings or WebAssembly dependencies change.
- Run `cargo build --locked --workspace` and `cargo build --locked --release --workspace` for Rust changes that can affect the desktop artifact.
- Run `cargo tauri dev` from the repository root when the Tauri CLI and Trunk are installed. Verify platform packaging separately before claiming a distributable bundle works.
