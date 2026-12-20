import { app, session, safeStorage } from "electron";
import { join } from "node:path";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { once } from "node:events";
import assert from "node:assert/strict";
import { Connector } from "../../src/index.js";
import {
  connectorSession,
  desktopFetch,
  electronOptions,
} from "../../src/electron.js";
import { FakeIdentity } from "../identity.js";
import { completed, delta, message, sse, transport } from "../transport.js";

// Run in the shipped Electron runtime, never the owner's app profile. Substitute
// loopback only at the last hop, after the production destination checks.
async function checkNetwork() {
  const network = connectorSession(session);
  assert.notEqual(network, session.defaultSession);
  assert.notEqual(network, connectorSession(session));
  assert.equal(network.isPersistent(), false);
  const dir = join(app.getPath("userData"), "fixture");
  const opened: string[] = [];
  const options = await electronOptions(
    {
      session,
      safeStorage,
      shell: {
        async openExternal(url) {
          opened.push(url);
        },
      },
    },
    "Fixture",
    dir,
  );
  for (const bad of [
    "file:///test",
    "https://example.invalid/",
    "https://auth.openai.com/api/accounts/authorize?code_verifier=unsafe",
  ])
    await assert.rejects(options.openBrowser(bad));
  assert.equal(opened.length, 0);
  const example =
    "https://auth.openai.com/api/accounts/authorize?state=synthetic";
  await options.openBrowser(example);
  assert.deepEqual(opened, [example]);
  const saved = {
    hostId: "fixture",
    accessToken: "synthetic-access-token",
    refreshToken: "synthetic-refresh-token",
  };
  await options.storage.save(saved);
  const restored = await options.storage.load();
  assert.equal(restored?.hostId, saved.hostId);
  const bytes = await readFile(
    join(dir, options.storage.secure ? "session.bin" : "registration.json"),
  );
  assert.equal(bytes.includes(saved.accessToken), false);
  assert.equal(bytes.includes(saved.refreshToken), false);
  assert.equal(
    restored?.accessToken,
    options.storage.secure ? saved.accessToken : undefined,
  );
  console.log(
    "Electron storage PASS:",
    options.storage.secure ? "OS protected" : "metadata only",
  );
  const id = await FakeIdentity.create();
  const stub = transport(id, () =>
    sse([delta("test 🎯"), completed(message("test 🎯"))]),
  );
  const paths: string[] = [];
  let redirectFollowed = false;
  let markPending!: () => void, markClosed!: () => void;
  const awaitingHeaders = new Promise<void>((resolve) => {
    markPending = resolve;
  });
  const streamingClosed = new Promise<void>((resolve) => {
    markClosed = resolve;
  });
  const server = createServer(async (req, res) => {
    const path = req.url!;
    paths.push(path);
    assert.equal(req.headers.cookie, undefined);
    assert.equal(req.headers.referer, undefined);
    assert.equal(req.headers["proxy-authorization"], undefined);
    res.setHeader("Set-Cookie", "ignore=fixture; Path=/");
    if (path === "/redirect") {
      res.writeHead(307, { Location: "/destination" }).end();
      return;
    }
    if (path === "/destination") {
      redirectFollowed = true;
      res.end();
      return;
    }
    if (path === "/hang") {
      markPending();
      return;
    }
    if (path === "/stream") {
      res.on("close", markClosed);
      res.writeHead(200, { "Content-Type": "text/event-stream" });
      res.write("data: streaming\n\n");
      return;
    }
    const body: Buffer[] = [];
    for await (const chunk of req) body.push(chunk);
    const text = Buffer.concat(body).toString();
    const inference = path.startsWith("/v1/");
    assert.equal(
      req.headers.authorization,
      inference ? "Bearer access-1" : undefined,
    );
    if (path.endsWith("/token") || path.endsWith("/revoke")) {
      assert.match(
        req.headers["content-type"]!,
        /^application\/x-www-form-urlencoded/,
      );
      const form = new URLSearchParams(text);
      assert.equal(form.get("client_id"), "oaiapp_test");
      if (path.endsWith("/revoke"))
        assert.equal(form.get("token"), "refresh-1");
      else if (form.get("grant_type") === "refresh_token")
        assert.equal(form.get("refresh_token"), "refresh-0");
      else assert.equal(form.get("code"), "fake-code");
    }
    if (path === "/v1/responses")
      assert.equal(JSON.parse(text).input[0].content, "hello 🌍");
    if (
      path.endsWith("/token") &&
      id.exchangeError === "unsupported_country_region_territory"
    ) {
      res.writeHead(403, { "Content-Type": "application/json" });
      res.end(
        JSON.stringify({
          error: { code: id.exchangeError, message: "private-fixture" },
        }),
      );
      return;
    }
    const response = await stub(
      (inference ? "https://api.openai.com" : "https://auth.openai.com") + path,
      {
        method: req.method,
        headers: req.headers.authorization
          ? { Authorization: req.headers.authorization }
          : {},
        body: text || undefined,
      },
    );
    res.writeHead(response.status, Object.fromEntries(response.headers));
    res.end(Buffer.from(await response.arrayBuffer()));
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  try {
    const address = server.address();
    assert.ok(address && typeof address !== "string");
    const loopback = "http://127.0.0.1:" + address.port;
    await network.cookies.set({
      url: loopback,
      name: "ambient",
      value: "test",
    });
    let attempts = 0;
    const send = desktopFetch({
      fetch: async (target, init) => {
        attempts++;
        assert.equal(init?.credentials, "omit");
        assert.equal(init?.redirect, "error");
        assert.equal(init?.cache, "no-store");
        assert.equal(init?.bypassCustomProtocolHandlers, true);
        const path = new URL(String(target)).pathname;
        return network.fetch(loopback + path, init);
      },
    });
    const api = "https://api.openai.com";
    for (const url of [
      "https://other.invalid",
      "http://auth.openai.com",
      api + ".invalid",
      api + ":8443",
      "https://x@api.openai.com",
      "file:///fake",
      "blob:https://api.openai.com/xyz",
    ])
      await assert.rejects(send(url));
    for (const key of ["cookie", "proxy-authorization", "referer"])
      await assert.rejects(send(api, { headers: { [key]: "test" } }));
    await assert.rejects(
      send("https://auth.openai.com/", {
        headers: { authorization: "Bearer test" },
      }),
    );
    await assert.rejects(send(api, { signal: AbortSignal.abort() }));
    assert.equal(attempts, 0);
    const client = new Connector({
      ...id.options(),
      fetch: send,
      timeoutMs: 5000,
    });
    id.exchangeError = "unsupported_country_region_territory";
    await assert.rejects(client.signIn(), {
      status: 403,
      serviceCode: "unsupported_country_region_territory",
    });
    assert.equal((await client.getSession()).state, "signed-out");
    assert.equal(paths.length, 1);
    id.exchangeError = undefined;
    id.tokenLifetime = 1;
    assert.equal((await client.signIn()).state, "connected");
    id.tokenLifetime = 3600;
    assert.equal((await client.listModels())[0].slug, "example");
    assert.equal(id.refreshes, 1);
    const chunks: string[] = [];
    await client.chat({
      model: "example",
      text: "hello 🌍",
      onText: (x) => chunks.push(x),
    });
    assert.deepEqual(chunks, ["test 🎯"]);
    assert.equal((await client.signOut()).warning, undefined);
    assert.equal(id.revocations, 1);
    assert.ok(paths.some((x) => x.endsWith("/jwks.json")));
    assert.deepEqual(
      (await network.cookies.get({})).map((x) => x.name),
      ["ambient"],
    );
    await assert.rejects(
      send(api + "/redirect", {
        redirect: "follow",
        credentials: "include",
        headers: { authorization: "Bearer synthetic" },
      }),
    );
    assert.equal(redirectFollowed, false);
    const pending = new AbortController();
    const waiting = send(api + "/hang", { signal: pending.signal });
    await awaitingHeaders;
    pending.abort();
    await assert.rejects(waiting);
    const stop = new AbortController();
    const stream = await send(api + "/stream", { signal: stop.signal });
    const reader = stream.body!.getReader();
    assert.equal((await reader.read()).done, false);
    stop.abort();
    await streamingClosed;
    console.log(
      "Electron transport PASS: isolation, destination checks, OAuth, rejection, refresh, SSE, redirects and cancellation",
    );
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

const profile = process.env.AGENTPORT_TEMP;
if (!profile) throw Error("Missing test profile");
app.setPath("userData", profile);
app.setPath("sessionData", profile);
app
  .whenReady()
  .then(checkNetwork)
  .then(() => app.exit(0))
  .catch((error) => {
    console.error(error);
    app.exit(1);
  });
