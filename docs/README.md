# AgentPort documentation

[Project overview](../README.md) · [FAQ and troubleshooting](FAQ.md) · [Report a security issue](../SECURITY.md#report-a-security-issue)

## Start here

| I want to… | Read |
| --- | --- |
| Turn an idea into an app | [Open an empty folder and copy a prompt](BUILD-WITH-AI.md#start-with-an-empty-folder) |
| Try an example for the first time | [Guided setup for Windows, macOS and Linux](QUICKSTART.md) · [Watch the recording](../examples/README.md#recording-transcript) |
| See a folder organizer in action | [Watch the illustrated demo](../README.md#see-it-in-action) |
| Write my first integration | [Python](../examples/first-chat.md#python), [JavaScript](../examples/first-chat.md#javascript), [TypeScript](../examples/first-chat.md#typescript), [C#](../examples/first-chat.md#c) |
| Improve my own app with AI | [Copy a prompt for an existing app](BUILD-WITH-AI.md#add-a-feature-to-an-existing-app) · [Choose a feature](BUILD-WITH-AI.md#pick-a-first-feature) |
| Test a real tool without a ChatGPT account | [Use the interactive example](QUICKSTART.md#install-and-run-offline) · [Run the automated check](../examples/README.md#automated-check) |
| Install an SDK | [Verify the release](SIGNING.md) and [install for my platform](GUIDE.md#install-the-sdk), or [build locally](LOCAL-BUILD.md) |
| Remove the example | [Disconnect and clean up](QUICKSTART.md#remove-the-example) |
| Review account access | [What leaves the computer](FAQ.md#what-leaves-my-computer), [security model](../SECURITY.md), [desktop data flows](AgentPort-threat-model.md) and [host responsibilities](INTEGRATION.md) |
| Connect an MCP server or keep private notes | [Tool permissions, configuration and memory](MCP.md) |

## Testing AgentPort 1.0

[Verify the 1.0.0-rc.1 packages](RC-TESTING.md#verify-the-published-candidate) or [build locally](LOCAL-BUILD.md). Check [compatibility with 0.8.1](COMPATIBILITY.md) and [what passed on the four platforms](VERIFICATION.md#published-release-candidate) before trying the [catalog examples](../examples/agent-sessions/README.md).

[Application test plan](RC-TESTING.md) · [Руководство на русском](GUIDE.ru.md) · [Capabilities and compatibility](CAPABILITIES.md) · [One-shot Vision](VISION.md) · [Search and citations](WEB-SEARCH.md) · [Agent Sessions](AGENT-SESSIONS.md) · [Requirements in Russian](AGENTPORT-1.0-SPEC.ru.md)

## Usage and conversations

[Read token counts, limit consumption, compact context and reopen an encrypted chat](USAGE.md)

## Custom agent teams

[Compare independent proposals and review them in stages](TEAMS.md) · [Roadmap to 1.0](../ROADMAP.md)

## Long-running tasks

[Agent runs and recovery](AGENT-RUNS.md) · [Protocol extension](PROTOCOL.md#agent-runs) · [Migration](GUIDE.md#upgrade-from-031)

## Internals and maintenance

- [Protocol and SDK map](PROTOCOL.md) · [Authentication and storage](AUTH.md) · [MCP transport support](MCP-TRANSPORT.md)
- [Checks and platform coverage](VERIFICATION.md) · [Release procedure](RELEASE.md) · [Optional account tests](LIVE-CHECKS.md) · [Package managers](PACKAGING.md)
- [Contributing](../CONTRIBUTING.md) · [Changelog](../CHANGELOG.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Brand assets](BRAND.md)

The [0.1 reference](../reference/README.md) is a frozen TypeScript regression fixture. Only the Rust core and current SDKs are packaged.
