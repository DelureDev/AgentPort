# Native MCP transport

`core/src/mcp.rs` provides `ServerConfig::validate`, `Client::connect`,
`Client::list` and `Client::call`. The core owns deadlines, approvals,
schema validation and discovery budgets. Hosts supply configuration on each
new client. See the [usage guide](MCP.md).

Configuration accepts an absolute executable `command` with optional string
`args`, or a `url` with optional `tokenEnv`. Unknown fields are rejected. Stdio
uses no shell, rejects Windows batch scripts, clears inherited environment,
keeps only Windows system-directory variables, creates an isolated temporary
working directory and redirects stderr to null. TEMP/TMP/TMPDIR point to that
directory. Run trusted executables only. There is no process sandbox. Dropping the
transport terminates the direct child. Grandchildren may survive.

HTTP permits HTTPS or literal loopback HTTP. URL credentials/fragments,
redirects and proxies are disabled. The optional bearer source must be a named
`AGENTPORT_MCP_*` variable and requires HTTPS. No browser credential discovery,
OAuth, arbitrary environment configuration or custom headers are supported.
Server text and HTTP bodies never become error messages.

The client initializes protocol version `2025-11-25`, advertises no optional
client capabilities and requires a server tools capability. It then sends the
initialized notification. HTTP supports JSON and SSE POST responses, session
IDs and the protocol version header. Tools pagination rejects repeated cursors
and stops after 128 pages or 10,000 tools. The runtime accepts a maximum of
64 tools across all servers. Frames, HTTP response streams and
aggregate tool descriptions are capped at 8 MiB. Stdio additionally permits at
most 128 notifications before a response. Only known logging/progress/tool-list
notifications are ignored. Server requests (including sampling, elicitation,
roots and unsolicited execution) fail closed. No returned resource links or
embedded URLs are fetched. Calls return the MCP result object, preserving
`content` and `structuredContent`. An `isError` result becomes a safe local error.

An interrupted exchange poisons the client. The runtime must drop and reconnect
after interruption/error. Unsupported protocol versions, lost sessions and
incomplete SSE streams fail rather than retrying or replaying a tool call.
Reconnection starts a fresh initialization. Optional GET listeners, SSE
resumption, legacy HTTP+SSE and server ping replies are unsupported.

On reconfiguration, sign-out or normal pipe closure the runtime sends one
best-effort DELETE per retired healthy HTTP session. It uses the original
endpoint, protocol version, session ID and any configured MCP bearer token.
All requests share a 500 ms cleanup budget, with no redirects or retries.
Cleanup also covers newly discovered sessions when a configuration fails.
A session ID still active on the same origin is protected, and multiple
session headers on a response are rejected. Stateless servers get no DELETE.
A 405, network loss or a crash can leave state on the server until it expires.
An interrupted tool exchange is discarded without further traffic. Closing
a session does not undo a tool action.

After an interrupted exchange, check the service for a receipt before taking
another action. A direct call on a known disconnected transport returns
`mcp_disconnected` before asking for another approval. Resubmit the complete
trusted configuration with `configure`, review the discovered tools and grant
fresh approval for any new action. Reconfiguration clears ordinary chat and
does not reconcile an unknown effect or restore the original grant.

The [portable process test](../core/tests/mcp_stdio.rs) runs a separate Rust
server and checks environment isolation, discovery, approval and execution.
Other tests cover loopback HTTP JSON and SSE, session headers, pagination,
fragmented events, invalid IDs and unsolicited requests. See [verification](VERIFICATION.md).

## Reproduce the interoperability check

After a [local build](LOCAL-BUILD.md) of all SDKs, run
`python sdks/verify_install.py --local --agent --mcp-interop out/local`.
This optional step needs Node 24+ and downloads the [locked QA servers](../scripts/mcp-interop/package.json)
from npm into a fresh temporary directory with package scripts disabled.
Normal verification and the SDKs do not depend on these packages.

The installed Python SDK starts the signed-out Core. It discovers Filesystem
3.0.0 (read-only stdio) and Memory 2.2.5 (stdio and loopback Streamable HTTP).
For each transport it refuses one read, approves one exact read, disconnects,
rediscovers the same catalog and approves a second read. Only a synthetic
text file and empty graphs are used. Memory serves stateless HTTP for this
protocol version. The [stateful process tests](../core/tests/protocol/mcp_http.rs)
cover DELETE, rollback and timeouts separately.

The implementation targets the MCP [transports](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)
and [lifecycle](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle)
specifications dated 2025-11-25.
