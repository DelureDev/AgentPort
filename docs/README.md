# AgentPort documentation

[Project overview](../README.md) · [FAQ and troubleshooting](FAQ.md) · [Report a security issue](../SECURITY.md#report-a-security-issue)

## Start here

| I want to… | Read |
| --- | --- |
| Test a real tool without a ChatGPT account | [Build for this computer](LOCAL-BUILD.md) and [run the inventory examples](../examples/README.md) |
| Install an SDK | [Build a platform package](LOCAL-BUILD.md) and [install it](GUIDE.md#install-the-sdk). [Verify prebuilt files](SIGNING.md) when available. |
| Write my first integration | [Python](../sdks/python/README.md), [JavaScript or TypeScript](../sdks/typescript/README.md), [C#](../sdks/dotnet/README.md) |
| Review account access | [What leaves the computer](FAQ.md#what-leaves-my-computer), [security model](../SECURITY.md) and [host responsibilities](INTEGRATION.md) |
| Connect an MCP server or keep private notes | [Tool permissions, configuration and memory](MCP.md) |

## Internals and maintenance

- [Protocol and SDK map](PROTOCOL.md) · [Authentication and storage](AUTH.md) · [MCP transport support](MCP-TRANSPORT.md)
- [Checks and platform coverage](VERIFICATION.md) · [Release procedure](RELEASE.md) · [Package managers](PACKAGING.md)
- [Contributing](../CONTRIBUTING.md) · [Changelog](../CHANGELOG.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Brand assets](BRAND.md)

The [0.1 reference](../reference/README.md) is a frozen TypeScript regression fixture. Only the Rust core and current SDKs are packaged.
