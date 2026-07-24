# Codex operating rules

- Read `AGENTS.md` before changing the project and follow its verification requirements.
- Keep each change focused. Do not reformat, delete, or rewrite unrelated files.
- Preserve the root `src/main.rs`, all README files, and the current no-CLI, no-test-suite scope.
- Protect the architecture: protocol types are shared, `cog-core` is framework-independent, and the desktop shell stays thin.
- Treat every WebView input, IPC command, permission, capability, CSP source, plugin, and event payload as security-sensitive.
- Preserve device-only by default. Do not add outbound behavior or claim unimplemented capability.
- Keep all data paths bounded and cancellable. Avoid polling, background loops, unbounded collections, and high-rate Tauri events.
- Prefer fine-grained Leptos reactivity, stable keyed lists, local state, and no-animation-by-default workbench UI.
- Use the pinned toolchain and exact workspace dependencies. Review feature and duplicate dependency impact before adding crates.
- Resolve security advisories with compatible updates before considering a narrowly documented exception.
- Use full-SHA GitHub Actions with least privilege. Do not introduce mutable third-party action tags or CI caches without an explicit review.
- Keep this file short. Add a rule only after a repeated decision or demonstrated defect.
