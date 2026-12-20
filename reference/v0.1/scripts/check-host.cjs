// Runs only from an isolated installation produced by check-live.mjs.
const { app, dialog, session, safeStorage, shell } = require("electron");
const assert = require("node:assert/strict");
const { join } = require("node:path");
const [stage, mode] = process.argv.slice(2);
const fake = mode === "synthetic";
const title = "AgentPort Release Check";
app.setPath("userData", __dirname);
app.setPath("sessionData", __dirname);
app.setName(title);
let stopped = false;

async function approve(message, detail, action) {
  if (fake) return;
  console.info(
    "Waiting for your approval in the AgentPort Release Check window.",
  );
  const { response } = await dialog.showMessageBox({
    type: "question",
    title,
    message,
    detail,
    buttons: ["Cancel", action],
    cancelId: 0,
    defaultId: 0,
    noLink: true,
  });
  if (response !== 1) {
    stopped = true;
    throw Error("Stopped");
  }
}
async function check() {
  assert.ok(fake || mode === "owner");
  assert.ok(["connect", "exercise", "confirm"].includes(stage));
  const { Connector } = await import("@agentport/connector");
  const { electronOptions } = await import("@agentport/connector/electron");
  const { z } = await import("zod");
  const options = await electronOptions(
    { session, safeStorage, shell },
    title,
    join(__dirname, "profile"),
  );
  assert.ok(options.storage.secure);
  if (fake) Object.assign(options, await require("./fixture.cjs").synthetic());
  let requestCount = 0,
    detail = "",
    model = "",
    revoked = false;
  const send = options.fetch;
  const client = new Connector({
    ...options,
    async fetch(url, init) {
      if (String(url) === "https://api.openai.com/v1/responses") {
        assert.ok(++requestCount <= 7);
        await approve(
          "Send request " + requestCount + " using " + model + "?",
          detail +
            "\n\nThis uses your ChatGPT plan. Extra credits may be charged if enabled. Check chatgpt.com/settings/usage.",
          "Send",
        );
        init.signal.throwIfAborted();
      }
      const reply = await send(url, init);
      if (
        init?.body instanceof URLSearchParams &&
        init.body.get("token_type_hint") === "refresh_token" &&
        reply.status === 200
      )
        revoked = true;
      return reply;
    },
  });
  if (stage === "confirm") {
    assert.equal((await client.getSession()).state, "signed-out");
    await assert.rejects(client.listModels(), { code: "reauth_required" });
    return;
  }
  let keep = false;
  try {
    if (stage === "connect") {
      assert.equal((await client.getSession()).state, "signed-out");
      await approve(
        "Connect a permitted personal account?",
        "This local check opens auth.openai.com in your browser and requests profile, email, offline access and use of your ChatGPT plan. OpenAI receives your sign-in and catalog requests. Credentials are kept in a temporary OS-protected profile for a restart test. After testing, the check requests revocation and removes the profile.\n\nEach model request requires separate approval. Review chatgpt.com/settings/usage first. No project files are sent. Never paste passwords or callback links here.",
        "Continue with ChatGPT",
      );
      if (!fake)
        console.info(
          "Complete sign-in in your browser. Keep this terminal open.",
        );
      assert.equal((await client.signIn()).state, "connected");
      keep = true;
      return;
    }
    assert.equal((await client.getSession()).state, "connected");
    const models = await client.listModels();
    model = models[0].slug;
    assert.match(model, /^[\w.:-]{1,128}$/);
    let stream = "";
    const first = "Remember the number 37 for the next turn. Reply only ready.";
    detail = first;
    await client.chat({
      model,
      text: first,
      onText: (t) => {
        stream += t;
      },
    });
    assert.ok(stream.length);
    const next =
      "Add five to the number from the previous turn. Reply with digits only.";
    detail = next + "\nIncludes the previous prompt and answer.";
    assert.match(await client.chat({ model, text: next }), /\b42\b/);
    client.clear();
    let called = 0;
    client.registerTool(
      "minutes_to_seconds",
      "Convert 12 minutes into seconds.",
      z.strictObject({ minutes: z.number().int().min(12).max(12) }),
      ({ minutes }) => {
        assert.equal(++called, 1);
        detail =
          "Send the conversion tool result (720 seconds) and the conversion turn to OpenAI.";
        return { seconds: minutes * 60 };
      },
    );
    const task =
      "Call minutes_to_seconds once with 12 minutes. Return only the result in seconds.";
    detail = task + "\nIncludes one read-only arithmetic tool definition.";
    assert.match(await client.run({ model, text: task }), /\b720\b/);
    assert.equal(called, 1);
    const stop = new AbortController();
    const last = "Count from one to twenty in words.";
    detail =
      last +
      "\nCancel as soon as the first text arrives. Some usage may still be charged.";
    await assert.rejects(
      client.chat({
        model,
        text: last,
        signal: stop.signal,
        onText: () => stop.abort(),
      }),
      { code: "cancelled" },
    );
    assert.ok(stop.signal.aborted);
    assert.equal(requestCount, 5);
  } finally {
    if (!keep) {
      const signedOut = await client.signOut();
      assert.equal(signedOut.state, "signed-out");
      assert.ok(!signedOut.warning);
      if (stage === "exercise") assert.ok(revoked);
    }
  }
}
app
  .whenReady()
  .then(check)
  .then(() => app.exit(0))
  .catch((error) => {
    const code =
      typeof error?.code === "string" && /^[a-z_]{1,36}$/.test(error.code)
        ? error.code
        : "check_failed";
    console.error(stopped ? "STOPPED" : "FAIL", stage, code);
    app.exit(1);
  });
