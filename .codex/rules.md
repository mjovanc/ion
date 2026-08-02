# Codex operating rules

- Read `AGENTS.md` before changing the project and apply its verification requirements to the changed scope.
- Keep each change focused. Do not reformat, delete, or rewrite unrelated files; preserve executable entry points, README files, and the no-CLI product scope.
- Organize Rust by cohesive domain or feature. Start flat when concepts are peers; promote a growing domain to `domain.rs` plus `domain/*.rs`. Do not add `mod.rs`, force one-file-per-type fragmentation, or split solely at a line count.
- Keep `lib.rs` and `main.rs` as thin API/composition roots. Create crates only for real dependency, target, reuse/versioning, or security boundaries.
- Protect the inward architecture: protocol values are untrusted wire DTOs that require validation, `ion-core` owns workflows and lifecycle state, adapters implement typed ports, and the Tauri shell only translates IPC and composes services.
- Give every lifecycle, task, listener, signal handle, and cancellation token one owner. Keep all inputs, aggregates, contexts, queues, streams, retained state, and rendered histories bounded and cancellable.
- Treat every WebView input, command, permission, capability, CSP source, plugin, provider, repository, and persisted value as security-sensitive. Preserve device-only and least privilege by default.
- Use Tauri Channels for ordered per-request streams and events only for bounded low-rate broadcasts. Keep command, AppManifest, handler, permission, capability, and frontend invoke allowlists explicit and synchronized.
- Use fine-grained Leptos state with explicit tracked dependencies. Preserve backing signal identity for stable keyed rows, avoid cloning large signal values, and keep hot stream work proportional to each delta.
- Preserve accessible semantics, keyboard/focus behavior, WCAG AA contrast and target sizes, zoom/reflow, reduced motion, and concise live announcements.
- Add focused deterministic tests for changed behavior and regression coverage for bug fixes. Unit tests live beside their module; integration tests exercise public or process boundaries.
- Use the pinned toolchain, committed lockfile, narrow per-crate features, and caret requirements for stable dependencies. Exact, prerelease, or git dependencies require a documented compatibility need and exit plan.
- Resolve security advisories and future-incompatibility warnings, verify dependency licenses, and use full-SHA GitHub Actions with least privilege.
- Never claim an integrated release or distributable bundle from a direct Cargo build; verify locked frontend assets through a clean Tauri build and platform packaging separately.
- Keep this file short. Add a rule only after a repeated decision or demonstrated defect; put detailed guidance in `AGENTS.md`.
