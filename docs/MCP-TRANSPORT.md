# Native MCP transport

`core/src/mcp.rs` provides `ServerConfig::validate`, `Client::connect`,
`Client::list` and `Client::call`. Runtime integration owns deadlines, approvals,
configuration persistence, schema validation and discovery budgets. No SDK or
external package was added.

Configuration accepts an absolute executable `command` with optional string
`args`, or a `url` with optional `tokenEnv`. Unknown fields are rejected. Stdio
uses no shell, rejects Windows batch scripts, clears inherited environment,
keeps only Windows system-directory variables, creates an isolated temporary
working directory and redirects stderr to null. TEMP/TMP/TMPDIR point to that
directory. Executables are owner-trusted code, not sandboxed programs. Drop kills
the direct child; this does not promise termination of grandchildren.

HTTP permits HTTPS or literal loopback HTTP. URL credentials/fragments,
redirects and proxies are disabled. The optional bearer source must be a named
`AGENTPORT_MCP_*` variable and requires HTTPS. No browser credential discovery,
OAuth, arbitrary environment configuration or custom headers are supported.
Server text and HTTP bodies never become error messages.

The client initializes protocol version `2025-11-25`, advertises no optional
client capabilities and requires a server tools capability. It then sends the
initialized notification. HTTP supports JSON and SSE POST responses, session
IDs and the protocol version header. Tools pagination rejects repeated cursors
and stops after 128 pages or 10,000 tools. Frames, HTTP response streams and
aggregate tool descriptions are capped at 8 MiB. Stdio additionally permits at
most 128 notifications before a response. Only known logging/progress/tool-list
notifications are ignored. Server requests (including sampling, elicitation,
roots and unsolicited execution) fail closed. No returned resource links or
embedded URLs are fetched. Calls return the MCP result object, preserving
`content` and `structuredContent`; `isError` becomes a safe local error.

An interrupted exchange poisons the client. The runtime must drop and reconnect
after interruption/error. Unsupported protocol versions, lost sessions and
incomplete SSE streams fail rather than retrying or replaying a tool call.
Optional GET listeners, SSE resumption, legacy HTTP+SSE, server ping replies and
explicit HTTP DELETE session cleanup are not implemented. Reconnection is a
fresh initialization, never an automatic tool-call retry.

Verification: Windows `cargo check` passed and `cargo test ... mcp::tests --
--test-threads=1` passed six synthetic tests covering config policy, invalid
JSON-RPC IDs/envelopes/unsolicited requests, multiline CRLF SSE, mock HTTP JSON
and SSE initialization/session headers/pagination/calls, and a real isolated
PowerShell stdio fixture. Tests use synthetic data and no login. The temporary
`mod mcp;` integration in main.rs is deliberately excluded from this commit.

Protocol references reviewed:
- https://modelcontextprotocol.io/specification/2025-11-25/basic/transports
- https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle
