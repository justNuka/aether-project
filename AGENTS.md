# Instructions for contributors and coding agents

Read docs/vision.md, docs/architecture.md, docs/windows-integration.md and docs/security-privacy.md before changing system integration. Read the applicable ADRs in docs/adr/.

## Scope and workflow

- Use English for code, comments, technical documentation, commits and PRs. User-facing strings must be localizable; English and French are the initial target locales.
- Work on a focused branch from dev; never push directly to main except explicit maintainer-authorized bootstrap or release operations.
- Use Conventional Commits and small, reviewable PRs. Do not merge without maintainer approval.
- Prefer existing conventions and stable, supported dependencies. Pin resolved dependency versions in tracked lockfiles once workspaces exist. Avoid dependency upgrades unrelated to the task.
- Add only modules that have a current responsibility. Do not create speculative services, crates, abstractions or empty implementations.
- Do not invent test results. Record commands run, failures, platform limitations and manual tests still needed.

## Technical rules

- Rust owns OS integration, application state that must survive UI shutdown, and privileged operations. React owns presentation and interaction.
- Keep Win32/COM/WinRT code behind a narrow platform boundary. Document unsafe invariants, resource ownership, thread affinity and fallbacks. Use RAII and typed errors.
- Prefer events, bounded queues and cancellable tasks; no permanent high-frequency polling or unbounded caches.
- Do not block the UI thread or hold locks across asynchronous operations unnecessarily.
- Use Tauri capabilities scoped to each window. Validate every IPC input; never expose generic shell execution, arbitrary file access or arbitrary native API invocation to frontend content.
- Do not patch Windows files, inject code into Explorer, elevate by default, or kill/restart Explorer as a normal operation.
- Any shell mutation requires explicit user consent, durable recovery metadata, idempotent restoration and a crash-recovery test plan.
- Do not collect clipboard, notifications, credentials or other sensitive data without explicit opt-in; never log their contents.
- No remote scripts or executable community extensions until an explicit security architecture has been reviewed.
- Prefer native rendering only when benchmark evidence justifies its complexity.

## Validation

Once the relevant workspace exists, run formatting, linting, type checks, unit tests and applicable builds before opening a PR. Windows behavior requires real Windows testing; compilation on another OS is not sufficient. For shell features, verify restart, crash, sleep, Explorer restart, DPI, multiple monitors, fullscreen, and disable/uninstall restoration as applicable.

Update documentation and ADRs when public contracts or architecture change.
