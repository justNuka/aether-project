# Contributing

Aether is in its foundation phase. Please discuss large changes in an issue before implementation. License selection is pending; avoid substantial external code contributions until the maintainer clarifies licensing.

## Workflow

1. Create a focused branch from `dev` (`feat/*`, `fix/*`, `docs/*`, `refactor/*`).
2. Make the smallest coherent change, with tests and documentation.
3. Use Conventional Commits (e.g. `feat(windows): enumerate monitors`).
4. Open a pull request targeting `dev`; include rationale, validation and limitations.
5. Maintainer review and squash merge are preferred. Releases move reviewed changes from dev to main with SemVer tags.

Do not include secrets, personal diagnostic data, generated binaries, node_modules or target directories. Do not change dependencies merely to update versions.

## Quality

Use rustfmt and Clippy for Rust, TypeScript strict mode and frontend linting/formatting for web code. Unit tests should cover core logic without requiring Windows where possible. Real Windows integration tests must be explicitly identified. See [development](docs/development.md) and [performance](docs/performance.md).

For changes affecting Windows shell state, include opt-in, rollback, failure behavior and a manual restoration test. Report vulnerabilities privately using [SECURITY.md](SECURITY.md).
