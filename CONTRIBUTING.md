# Contributing to AgentPort

Start with the [local build](docs/LOCAL-BUILD.md). Report bugs with synthetic inputs. For a suspected vulnerability, follow the [private reporting instructions](SECURITY.md#report-a-security-issue).

Use a pull request against `main`. Check the SDK and reference jobs, plus `native-check`. The native workflow runs the four-platform matrix for changes to Core, SDKs, packaging and verification scripts, examples or native build inputs. Pull requests also build and install temporary packages, compare against signed 0.8.1 fixtures and exercise storage upgrades. Only an authorized Release dispatch can upload binaries. A maintainer may need to approve CI for an external contribution. No contribution requires access to a ChatGPT account or signing key.

Contributions use the [MIT license](LICENSE). Keep the core independent of any desktop framework. Add regression tests for observable changes and run the [verification commands](docs/VERIFICATION.md). Describe the result and list any checks you could not run.

- Change the Rust implementation and [protocol](docs/PROTOCOL.md) together. Preserve protocol 1 compatibility or negotiate a new version. Exercise each client through the corresponding SDK tests.
- Treat MCP configuration as executable code. Add synthetic allow, deny and cancellation checks for changes to tools. Test feature-gated code in both default and base builds. Report binary size changes alongside functional results.
- Keep request data local to the intended user and app. Never add credential export methods, public listeners, developer-operated relays or implicit paid requests.
- Use synthetic account data, temporary profiles and local fixtures for automated tests. Only the owner runs the [optional account check](docs/LIVE-CHECKS.md). Never post unredacted logs or login screenshots. Follow the [security policy](SECURITY.md).
- Update the user guide when changing permissions, tools, storage, supported platforms or installation. Review the dependency lockfile, security advisories and [third-party notices](docs/THIRD_PARTY_NOTICES.md).
- Keep SDKs free of runtime package dependencies and download hooks. Submit release changes with installed-package tests on all four targets. The [historical regression fixture](reference/) is isolated from release code.
