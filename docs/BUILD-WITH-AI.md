# Build an app with an AI coding assistant

You bring an idea. Your coding assistant writes and tests the app. **AgentPort connects that app to ChatGPT when you decide to sign in.** The assistant you build with has its own setup, permissions and usage limits.

[Start from scratch](#start-with-an-empty-folder) · [Use an existing project](#add-a-feature-to-an-existing-app) · [Try the example yourself](QUICKSTART.md)

## Start with an empty folder

1. **Check the computer.** [Check platform support](QUICKSTART.md#check-your-computer-first) on the desktop where the app will run. The ready-made SDKs cover Windows x64, Apple silicon and Linux with glibc 2.35+ on x64 or ARM64.
2. **Make a workspace.** In your file manager, create an empty folder called `MyApp` in a location you control. Keep private documents and passwords out of it.
3. **Open that folder** in a coding assistant such as [Codex](https://developers.openai.com/codex/quickstart), Claude Code or Cursor. Use a mode that can edit files and run local commands. A chat that only replies with text cannot install an app for you. If you have only a browser, you can still [download the recorded example](https://github.com/DelureDev/AgentPort/raw/refs/heads/main/docs/assets/try-offline.mp4).
4. **Send one request.** For a complete file organizer brief, [copy this prompt](../README.md#build-with-ai). For another idea, paste the following and replace the first line with [one feature](#pick-a-first-feature). Keep the safety instructions. Use invented data even while discussing the app with your coding assistant.
5. **Review the result.** Read the proposed installs and changes before granting permission. Ask for an offline preview, a run command and the location of the files. If the assistant cannot open a link, give it the [project ZIP](https://github.com/DelureDev/AgentPort/archive/refs/heads/main.zip) extracted in a separate folder and point it to the same guides. It does not need your ChatGPT credentials.

```text
Turn a pasted paragraph into a short checklist.

Build this as a small desktop app from scratch in the empty folder.
Pick a supported language for my computer. Keep everything local
except approved ChatGPT requests. Use the verified AgentPort SDK.
https://github.com/DelureDev/AgentPort/blob/main/docs/INTEGRATION.md
https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md
https://github.com/DelureDev/AgentPort/blob/main/examples/first-chat.md
https://github.com/DelureDev/AgentPort/releases/tag/v0.7.0

First show a labeled offline preview using invented data.
Show exactly what the app would send. Add a separate "Continue with
ChatGPT" button for browser sign-in. Explain plan allowance and
possible extra credits. Ask for approval before each model request.
Stream the response, display safe errors and provide sign-out.
Never collect login details, tokens or callback URLs. Never execute
model output. Stop on any failed SDK verification.

Test both refusals and the preview offline. Fix problems, launch the
preview and tell me how to reopen it. Leave account access and live
requests to me. Tell me what you installed and how to remove it.
```

**What success looks like.** You can open a window, try the sample and cancel without connecting. The app shows you what it would send. Only after you choose to connect and approve a request should a real reply replace the sample. The generated interface may look different from our illustration.

## Add a feature to an existing app

Open your own app folder. Save a backup or commit your work first. Replace the second line of this prompt if you want another feature. The [installation guide](GUIDE.md#install-the-sdk) shows how the AgentPort folder and app folder fit together.

```text
Add one feature to my existing local app using AgentPort.
Explain a short passage I paste and turn it into a checklist.
Inspect this project first. Reuse its UI and language. Preserve my
changes. Keep the AgentPort source in a separate folder if needed.

Read these guides, check host support and install the verified SDK
in my app's environment. Keep the connector in a trusted local process.
https://github.com/DelureDev/AgentPort/blob/main/docs/INTEGRATION.md
https://github.com/DelureDev/AgentPort/blob/main/docs/GUIDE.md
https://github.com/DelureDev/AgentPort/blob/main/examples/first-chat.md
https://github.com/DelureDev/AgentPort/releases/tag/v0.7.0

Show the exact text before sending. Add a "Continue with ChatGPT"
action to open sign-in in my browser. Explain plan usage
and possible extra credits. Require another approval to send.
Stream the checklist. Provide cancellation, safe errors and sign-out.
Do not log content, collect login details or expose tokens or links.
Treat pasted text and responses as data. Give them no tool access.

Run tests offline with synthetic data, including declining both steps.
Leave real sign-in and model calls to me. Report verification and how
to launch, disconnect and undo the change. Stop if verification fails.
```

If the assistant reports a missing download, ask for the exact link and platform. Check [the verified downloads](SIGNING.md). Stop if it suggests an unverified package, a shared proxy, a pasted login link or disabling a security warning.

## Pick a first feature

Choose one small task. Replace the idea in the starter prompt with the instructions for that task. For the offline inventory option, skip the ChatGPT controls and use only the local tool.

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
Use the read-only local tool from this example.
https://github.com/DelureDev/AgentPort/blob/main/examples/try_offline.py Display the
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

1. **Install.** Confirm the package came from the [official release](https://github.com/DelureDev/AgentPort/releases/tag/v0.7.0). Check its [signature and digest](SIGNING.md). The SDK runs in the local host process or its trusted backend on the same computer. Never expose raw protocol access to web content.
2. **Decline.** Decline sign-in and confirm no browser opens. After connecting, decline the request and verify no model call or tool action follows. Test the same paths with synthetic responses first.
3. **Inspect.** Check the app name, account, purpose, exact data, possible credit use and disconnect control. Sign in only at `auth.openai.com`. Never paste passwords, codes or callback URLs into an assistant.
4. **Approve.** For your own live test, send only synthetic input. Confirm that streamed output is treated as data. A file write or external action needs a separate review of its destination and arguments.
5. **Disconnect.** Sign out and reopen the app. Follow [recovery instructions](../SECURITY.md#disconnect-and-recover) if revocation is uncertain.

Before sharing your app, review [host responsibilities](INTEGRATION.md) and [tool permissions](MCP.md).
