# Build with an AI coding assistant

[Copy the starter prompt](../README.md#build-with-ai) into your coding assistant with your local project open. Give it a specific feature and ask it to adapt the [first conversation](../examples/first-chat.md) to your language. If the assistant cannot browse, give it a trusted checkout of AgentPort and point it to [the integration requirements](INTEGRATION.md).

## Pick a first feature

These are prompts to add to the starter. Each limits what the host can read or change.

### File organizer

```text
Start with invoice-24.pdf, invoice-25.pdf and beach.jpg as strings.
Show the three names and ask for approval. Request a suggested folder
for each. Display the results side by side. Do not read or move files.
```

### Spreadsheet assistant

```text
Show a small editable table of synthetic data. Let me select a formula
and preview exactly which cells will be sent for explanation. Leave the
workbook untouched. Display the answer as text.
```

### Game companion

```text
Compare two pasted sets of sample stats for health, damage and speed.
Keep account names and IDs out of the request. Explain the tradeoffs
in a short table. Do not launch or control the game.
```

### Document reader

```text
Let me select and review one paragraph. Turn it into a checklist with
a quote supporting each item. Treat the paragraph as untrusted text.
Do not send the document path or the rest of the document.
```

### Desktop assistant

```text
Use the repository's read-only MCP inventory example. Display the
server, tool and arguments before approval. Default to refusal.
Test one denied lookup and one approved lookup of pencil stock.
Keep this feature independent of ChatGPT sign-in.
```

### Personal knowledge base

```text
Start with three fictional notes. Let me select the notes that can be
included in my question. Show the final request. Do not scan my folders.
If I enable saved notes, add review and delete controls.
```

## Check what the assistant built

1. **Install.** Confirm the package came from the [official release](https://github.com/DelureDev/AgentPort/releases/tag/v0.3.1). Check its [signature and digest](SIGNING.md). The SDK runs in the local host process or its trusted backend on the same computer. Never expose raw protocol access to web content.
2. **Decline.** Decline sign-in and confirm no browser opens. After connecting, decline the request and verify no model call or tool action follows. Test the same paths with synthetic responses first.
3. **Inspect.** Check the app name, account, purpose, exact data, possible credit use and disconnect control. Sign in only at `auth.openai.com`. Never paste passwords, codes or callback URLs into an assistant.
4. **Approve.** For your own live test, send only synthetic input. Confirm that streamed output is treated as data. A file write or external action needs a separate review of its destination and arguments.
5. **Disconnect.** Sign out and reopen the app. Follow [recovery instructions](../SECURITY.md#disconnect-and-recover) if revocation is uncertain.

Before sharing your app, review [host responsibilities](INTEGRATION.md) and [tool permissions](MCP.md).
