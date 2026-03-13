# typedler-native

`typedler-native` is the platform-resolving native bridge package used by
`typedler`.

Most users should install `typedler` and let it pull this package plus the
matching `typedler-native-<platform>` optional dependency automatically.

## What it does

- resolves the current `os` / `cpu` / Linux `libc` target
- loads the matching `typedler-native-<platform>` package when installed from
  npm
- falls back to a local `.node` file during in-repo development

## Requirements

- Node.js `^20.19.0 || >=22.12.0`

## When to install directly

Install this package directly only if you are debugging native packaging or the
N-API bridge. Normal `oxlint` usage should depend on `typedler` instead.

## Docs

- Packaging and install flow:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/npm-install.md`
- Build and publish verification:
  `https://github.com/calloc134/safeql-oxlint-idea/blob/main/docs/build-and-verify.md`
