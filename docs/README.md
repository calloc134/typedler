# Documentation

> Japanese version: [README.ja.md](./README.ja.md)

This directory contains end-user documentation for typedler.

## Start Here

| Document | Contents |
|---|---|
| [npm-install.md](./npm-install.md) | Intended npm install flow. `typedler` is not published yet. |
| [getting-started.md](./getting-started.md) | Setup and first end-to-end check |
| [oxlint-configuration.md](./oxlint-configuration.md) | How to wire typedler into oxlint and what every option means |

## If You Need More Detail

| Document | Contents |
|---|---|
| [supported-scope.md](./supported-scope.md) | Supported SQL, helper, and degradation paths |
| [supported-sql-and-samples.md](./supported-sql-and-samples.md) | SQL covered by the sample and source references |
| [architecture.md](./architecture.md) | Responsibility split across the frontend, native loader, and Rust core |

## For Repo Contributors

| Document | Contents |
|---|---|
| [build-and-verify.md](./build-and-verify.md) | Build steps, npm publish preparation, and verification commands |

## Notes

- `typedler` is not published to the public npm registry yet. If you want to try it now, start with `examples/oxlint-waddler-sample/`.
- `examples/oxlint-waddler-sample/` is the smallest working example in this repository.
- typedler now auto-loads the nearest `.env`. Use `.env.example` in the repo root as the local starting point.
- Existing process environment variables still win, so CI or one-off overrides do not need rule-config changes.
- See `report/` for deeper notes on the internal architecture and implementation status.
