# Changelog

## 0.2.0

AgentPort now ships a local Rust runtime with SDKs for Python, JavaScript/TypeScript and C#.

- Added native packages for Windows x64, macOS ARM64 and glibc Linux x64/ARM64. Installation needs no separate runtime download.
- Moved browser OAuth, identity verification, token rotation, session storage and model requests into a child process. Added a versioned [JSON-RPC protocol](docs/PROTOCOL.md).
- Added per-profile locking, encrypted local sessions with OS-protected keys and explicit warnings for memory-only use and uncertain revocation.
- Added ordered streaming, cancellation, model discovery, in-memory chat, separate tool runs, strict JSON Schema checks and limits on calls and output.
- Added native vault tests, isolated package installation checks, platform and binary verification, and dependency notices covering all four targets.

**Migration is required.** The 0.1 TypeScript API, Electron adapter and saved sessions are not interchangeable with 0.2. Use a fresh registration. See the [upgrade guide](GUIDE.md#upgrade-from-01).

## 0.1.0

The first [TypeScript-only release](https://github.com/DelureDev/AgentPort/tree/v0.1.0) provided browser sign-in, model discovery, streaming chat and typed tools for local Node applications. Its original implementation is retained in the [regression fixture](reference/).
