# ADR 0001 — Monorepo

Status: Accepted

Aether Desktop is the first product of Aether Project. Keep apps, shared Rust crates, web packages and documentation in one repository so changes can evolve atomically. Use Cargo and pnpm workspaces when executable code is scaffolded. Do not create future app folders or packages without a consumer. Extract repositories only when ownership, release cadence or dependency boundaries justify the overhead. Independent product releases remain possible.
