# ADR 0003 — Non-invasive shell integration

Status: Accepted

Keep Explorer as the shell, use standard-user permissions and documented APIs by default. Start read-only. Any mutation requires opt-in, ownership tracking, verification and crash-safe rollback; a durable journal is necessary but not sufficient for immediate restoration. Do not patch Windows files, inject into Explorer or install drivers. Unsupported APIs require separate review and fallback. Safety takes precedence over a visual feature.
