# Security and privacy design

## Threat model

Untrusted theme/widget files, malicious paths and URLs, malformed IPC requests, local data disclosure, compromised dependencies and update channels, and unintended persistent shell changes are primary concerns. Aether runs as a standard user by default. It is not a security sandbox for arbitrary native plugins.

## Controls

- Scope Tauri capabilities by window. Deny unused APIs; validate all command arguments and enforce authorization in Rust, not just in UI.
- Use a restrictive content security policy; no arbitrary remote JavaScript in privileged windows. Open external URLs using a validated scheme and explicit user interaction.
- Treat imported files as data. Validate schema, sizes and paths; reject traversal and executable payloads. Avoid remote widget content in privileged WebViews.
- No arbitrary shell command execution or generic file APIs exposed through IPC.
- Core functionality is offline. Network integrations must be opt-in or clearly disclosed, time-bounded and independently disableable. No telemetry by default.
- Clipboard, notifications and media metadata may expose sensitive content. Enable only by user choice, minimize retention, offer deletion, avoid logging contents. Do not collect secrets.
- Store secrets, if ever required, using OS-backed protection appropriate to the threat model. DPAPI does not protect against all software running as the same user.
- Keep config and recovery data per-user. Use atomic writes and schema validation; never overwrite user files as part of startup.
- Review dependencies and lockfiles; validate artifact integrity and design a signed update process before distributing automatic updates.
- Follow [Windows recovery rules](windows-integration.md) before changing shell state.

## Extensions

Begin with declarative local themes and widgets with a limited schema. Third-party executable code, remote scripts, broad native plugin access and marketplace distribution are out of scope until a reviewed permissions, isolation, provenance and revocation design exists.

## Logging

Local structured diagnostics, bounded retention and redaction. No clipboard contents, tokens, credentials, raw personal notification text or sensitive environment dumps. Diagnostic export must be user initiated and reviewable.

## Media widgets

Adding/enabling a media widget opts in to local GSMTC metadata and artwork reads. Interactive controls require a separate setting. Only selected sessions are sampled, and metadata/artwork are transient in memory, never logged, exported in benchmarks, or sent to external services. An explicitly selected source application ID may be stored in the local layout. The separate interactive surface has a narrowly scoped command, checks caller ownership, revision and capabilities, and cannot specify an arbitrary target. Artwork is limited to bounded PNG/JPEG byte streams and rendered as data, not remote URLs or HTML. See ADR 0017.
