# Security policy

Aether is pre-alpha; no versions are currently supported.

Please report suspected vulnerabilities privately via GitHub's private vulnerability reporting feature if enabled for this repository. If it is unavailable, ask the maintainer for a private reporting channel without disclosing exploit details in a public issue.

Include the affected version or commit, Windows version, reproduction steps, impact and any suggested mitigation. Redact tokens, clipboard content and personal information. Do not test against other users or publish exploit details before coordination.

Security-sensitive surfaces include Tauri IPC, local configuration, community content, file and URI launchers, update mechanisms, clipboard/notification integrations, and shell restoration.

See [security and privacy design](docs/security-privacy.md).
