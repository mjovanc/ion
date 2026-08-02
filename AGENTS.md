# ion contributor guide

## Non-negotiables

- Preserve the inward dependency direction: `ion-protocol` contains shared wire types, `ion-core` owns framework-independent application behavior and ports, adapters implement those ports, and the desktop package composes them.
- Organize Rust source by cohesive domain or feature. Flat modules are not a goal; use a shallow hierarchy when it makes ownership and navigation clearer.
- Keep crate roots thin. `lib.rs` and executable `main.rs` files may contain crate documentation, module declarations, deliberate re-exports, and startup composition only.
- Treat the WebView, providers, repositories, persisted data, and every IPC payload as untrusted. Validate at each trust boundary and keep every externally influenced resource bounded.

## Rust modules and crate boundaries

- Start with sibling files while a crate has only a few peer concepts. When one concept owns several implementation parts, make it a parent module using the modern `domain.rs` plus `domain/child.rs` layout. Do not add `mod.rs` files.
- Do not create a directory for one trivial leaf, one file per type/function/command, or prefixed sibling files solely to preserve a flat `src/`. Split or combine files according to cohesion, ownership, dependencies, and independent reasons to change—not an arbitrary line count.
- Prefer domain names over generic technical buckets. Do not add catch-all modules such as `utils`, `common`, or `helpers`; name the capability or place it with its owner.
- Sibling modules at one level must represent peer concepts. Keep feature state, transitions, controllers, views, and external integration in the feature or layer that owns them.
- Keep implementation modules private by default. Expose a narrow, documented public API through deliberate `pub use` declarations; use `pub(crate)` for internal collaboration.
- Create a new crate only for a real dependency, build-target, reuse/versioning, or security boundary. Use modules, not crates, merely to improve navigation.
- Keep unit tests beside the module they exercise. Use `tests/` only for behavior through a crate's public API or genuine cross-component integration; do not create a catch-all `tests.rs` module.

## Architecture and data boundaries

- Keep cross-process and intentionally shared DTOs in `ion-protocol`; version serialized changes deliberately. Do not move UI-only state or provider-specific wire payloads into the protocol crate.
- Treat protocol values as transport data, not automatically valid domain state. Validate and convert at ingress into project-owned invariant-bearing values, and revalidate repository/provider output at the core boundary.
- Centralize constructors and validation for identifiers, bounded text, revisions, selections, and aggregates. Enforce total byte, character, item, and model-context limits in addition to per-item limits.
- Give each workflow, lifecycle state machine, task, listener, and cancellation token one authoritative owner. Run reservation, execution, cancellation, persistence, and recovery orchestration belong in `ion-core`; framework adapters must not mirror core business state.
- Keep model, policy, research, tool, storage, quality, and security integrations behind small typed ports. Document public port contracts, including bounds, atomicity, ordering, cancellation, deadlines, callbacks, and error semantics.
- Avoid holding coordination locks across provider, network, or filesystem awaits. When serialization is required for correctness, document the invariant, lock order, and latency bound; prefer explicit state transitions or a bounded resource-owning worker.
- Preserve rich typed error sources internally. Convert them to typed, sanitized protocol errors only at an external boundary.
- Never expose chain-of-thought, secret values, raw provider payloads, or unredacted operational data through protocol types, IPC, events, channels, logs, or errors.

## Tests and behavioral evidence

- Add focused tests for changed behavior involving validation, protocol serialization/versioning, persistence and migration, policy, reducers, concurrency, cancellation, recovery, and security boundaries.
- A bug fix must include a regression test when the behavior can be exercised deterministically. If a test is genuinely impractical, document why and describe the manual evidence in the same change.
- Prefer small deterministic unit tests for pure state transitions and boundary validation. Add integration tests only where crossing a public or process boundary is the behavior under test.
- Tests must have fixed resource and time bounds. Do not use live providers, ambient user state, timing sleeps, or the network in the default workspace test suite.

## Privacy and security

- `DeviceOnly` is the default privacy boundary. Every outbound action must pass through `ion-security` before using a network-capable implementation.
- Do not add networking, telemetry, analytics, filesystem, shell, browser automation, model inference, or provider behavior without explicit product scope, typed policy support, and a least-privilege design.
- Validate protocol version, raw byte size where practical, character/count limits, identifiers, formats, revisions, and cancellation state at the IPC boundary before I/O or mutation; repeat domain invariants in `ion-core`.
- For free-form or potentially large IPC bodies, reject by byte length before JSON/string allocation where practical. Never rely solely on post-deserialization core validation for resource protection.
- Secrets belong behind the store and security boundaries. Never serialize secret values or include them in diagnostics.

## Performance and resource discipline

- Treat idle CPU, resident memory, input latency, launch time, stream latency, and binary size as product requirements. Measure a release build on target hardware before claiming an improvement.
- Make every queue, channel, event history, cache, provider list, input, output, model context, persisted aggregate, and streamed payload bounded before it can grow with user or provider input.
- Keep streaming paths incremental: work per delta must be proportional to that delta. Do not repeatedly scan, clone, serialize, or render the full accumulated response.
- Bound both retained state and rendered DOM. Use a visible window, virtualization, or progressive disclosure for long conversations and histories.
- Avoid polling, busy loops, background retries, event floods, and continuous animation. Stop work when its run, component, window, or application owner is no longer active.
- Keep blocking I/O and externally sized CPU work off async executors and the Tauri main thread. Use bounded `spawn_blocking` work or a dedicated resource-owning worker with a shutdown path.
- Prefer one main WebView. Do not add hidden, background, or auxiliary WebViews to solve ordinary layout or state problems.
- Keep dependencies and enabled features minimal. Audit duplicate crates and feature activation before adding a dependency; avoid git dependencies unless explicitly approved.
- The release profile is intentional: performance-focused optimization, ThinLTO, one codegen unit, stripped symbols, and abort-on-panic. Change it only with a measured reason.

## Tauri IPC, lifecycle, and security

- Keep Tauri commands thin and typed: validate/translate IPC, delegate to core, and translate the result. Commands must not implement policy, persistence, or an application state machine.
- Prefer `tauri::ipc::Channel<T>` for ordered per-request streaming. Use events only for bounded, low-rate broadcasts; every stream needs a typed payload, maximum rate/size, owner, cleanup path, overflow policy, and authoritative resynchronization path.
- Declare every custom command in `tauri_build::AppManifest::commands`, register it in the single `generate_handler!`, grant a named permission, add it to an explicitly selected capability, and expose it through the typed UI client in the same change. Missing entries must fail closed.
- Explicitly list enabled capability identifiers under `app.security.capabilities`. Target exact window/WebView labels and platforms; never use wildcard windows, remote URLs, `core:default`, or broad plugin defaults.
- Keep capability schemas and generated ACL files in sync with the pinned Tauri CLI. Review AppManifest commands, handlers, permissions, capabilities, frontend invoke names, and `removeUnusedCommands` together.
- Native work may outlive a suspended or reloaded WebView. Reconcile authoritative state on load, visibility, focus, and resume; never assume every frontend event was observed.
- Every spawned task, join handle, listener, channel, and cancellation token must have one owner, guaranteed cleanup on success/error/panic, and a bounded shutdown policy.
- Keep the production CSP local-only and minimal. Preserve `wasm-unsafe-eval` only while WASM requires it, allow only required local IPC/asset sources, and remove unused source allowances.
- `withGlobalTauri` remains enabled only for the Trunk and wasm-bindgen integration. Never load remote, third-party, or user-controlled scripts, HTML, or frames into that WebView.
- Do not add a Tauri plugin, remote capability, new window, navigation target, permission bundle, or protocol without documenting its capability and threat boundary in the same change.
- Disable browser autofill for privacy-sensitive windows and fields where supported.

## Tauri and Trunk builds

- Pin compatible Tauri runtime, `tauri-build`, Tauri CLI, and Trunk versions. Run `cargo tauri info` after Tauri version or configuration changes.
- A desktop integration or release build must use the Tauri CLI, or build locked Trunk assets in the same clean job before Cargo. Never rely on ignored or stale `dist/` output, and do not assume direct `cargo build` runs Tauri build hooks.
- Use `--locked` for Trunk development and release commands. Keep the Trunk bind address, Tauri `devUrl`, and development CSP on the same explicit loopback host.
- Keep generated `target/` and frontend `dist/` output out of Tauri's native watcher; frontend hot reload owns frontend rebuilds.
- Do not claim packaging from a binary-only build. Distributable artifacts require enabled bundling plus platform-specific bundle, signing, and notarization verification where applicable.
- Review CSP, commands, capabilities, permissions, plugins, windows, build hooks, asset output, and clean-CI behavior together whenever one changes.

## Leptos desktop UI

- Keep the frontend CSR-only and built with Trunk; do not introduce a JavaScript framework.
- Model independently changing state with narrow signals or reactive store fields. Do not hide the application behind an opaque mutex plus one global revision signal that invalidates every consumer.
- Every closure rendered into a view is dynamically reactive. Ensure each branch reads the tracked signal that must wake it; provide explicitly named untracked accessors only for event-handler or imperative reads.
- Preserve signal identity behind stable `<For/>` keys. Updating an existing key must update or reuse its row signals; never replace a handle while expecting a retained keyed child to rerender.
- Keep immutable row data plain and isolate hot fields into narrow signals. Avoid `.get()` on large cloneable values; prefer `.read()`, `.with()`, mapped fields, or smaller signals.
- Prefer derived closures or `Memo` for derived state. Use effects only to synchronize reactive state with browser, DOM, IPC, or another non-reactive API.
- Prefer owner-scoped Leptos state and storage over `Arc<Mutex<_>>` for browser-only ownership. Every listener, subscription, task, timer, and frame callback needs cleanup or cancellation tied to its owner.
- Pass views read-only state plus intent callbacks where practical. Use context for genuinely app-wide services, not to obscure feature ownership.
- Use `<For/>` with stable, unique domain keys for dynamic lists. Do not use an index as a key, replace a same-key backing signal, or clone/rebuild a large list for a small update.
- Bound user drafts in the UI while retaining authoritative IPC/core validation. Keep expensive DOM and state work out of input handlers.
- Use concise, atomic status regions for lifecycle announcements; do not make a rapidly mutating transcript or token stream a broad live region.
- Meet WCAG 2.2 AA for readable and interactive contrast, keyboard operation, focus, target size, semantic selected/current state, live-region behavior, zoom, reflow, and reduced motion. Quiet passive separators may remain low contrast; interactive boundaries may not.
- Preserve the Darkmatter tokens, 4px spacing rhythm, quiet neutral palette, and editor-like hierarchy while meeting those accessibility requirements. Prefer CSS state changes over JavaScript animation.

## Rust quality and supply chain

- Use the pinned Rust toolchain in `rust-toolchain.toml`. The workspace MSRV is declared in the root manifest and must match the resolved native and WASM dependency graph.
- Use ordinary three-component caret requirements for stable third-party dependencies and rely on committed `Cargo.lock` plus `--locked` for reproducible application builds. Use exact requirements only for pre-releases, tightly coupled packages, or a documented compatibility constraint.
- Declare shared dependency versions centrally, but enable optional features only in member crates that use them. Review `cargo tree -d` and `cargo tree -e features` after dependency changes.
- Avoid pre-release and git dependencies in production. An exception requires a documented need, risk owner, release validation, and upgrade/exit plan.
- Use safe Rust by default. Any `unsafe` code requires an explicit, scoped safety rationale and security review before it is added.
- Use `thiserror` for typed internal errors. Avoid `unwrap` or `expect` in runtime paths unless an invariant is genuinely unreachable and documented.
- Do not block async runtimes with CPU or blocking I/O. Make cancellation cooperative and ensure handles, listeners, and tasks have an owner and shutdown path.
- Resolve future-incompatibility warnings and known security advisories; do not hide them behind broad ignores. Verify dependency license compatibility and maintain a reviewed SPDX license policy before adding crates.
- Declare each package's license and publishing intent. CI actions must use verified, full-length commit SHAs and minimal `GITHUB_TOKEN` permissions; never use `pull_request_target` for untrusted pull-request code.

## Verification

- Run checks relevant to the changed scope and report every skipped check or pre-existing failure.
- Run `cargo fmt --all -- --check`.
- Run `cargo clippy --locked --workspace --all-targets -- -D warnings`.
- Run `cargo test --locked --workspace`.
- Run `cargo deny check advisories bans sources`; for dependency changes, also verify licenses against the reviewed project policy.
- Run `cargo check --locked -p ion-ui --target wasm32-unknown-unknown` and `cargo clippy --locked -p ion-ui --target wasm32-unknown-unknown -- -D warnings` for frontend Rust changes.
- Run `trunk build --release --locked` from `apps/ion-ui` when frontend code, build settings, or WebAssembly dependencies change.
- Run `cargo build --locked --workspace` for Rust changes, and `cargo build --locked --release --workspace` when they can affect release behavior. Prepare frontend assets first when the desktop package is included.
- Run a clean `cargo tauri build --no-bundle` when Tauri integration, configuration, permissions, capabilities, or release assembly changes. Enable and verify bundling separately before claiming a distributable artifact.
- Verify the declared MSRV on native and WASM targets after dependency or MSRV changes. Run `cargo report future-incompatibilities` whenever Cargo reports such warnings.
- For frontend behavior changes, verify keyboard-only operation, 200–400% zoom/reflow, reduced motion, live announcements, focus after destructive/navigation actions, and responsiveness with maximum bounded history and stream sizes.
- Run `cargo tauri dev` from the repository root when the Tauri CLI and Trunk are installed for relevant desktop behavior changes.
