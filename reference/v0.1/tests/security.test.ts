import test from "node:test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import {
  mkdtempSync,
  writeFileSync,
  readFileSync,
  rmSync,
  existsSync,
} from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { profileStorage } from "../src/storage.js";
import { Connector } from "../src/index.js";
import { FakeIdentity } from "./identity.js";
import { transport, sse, completed } from "./transport.js";

// An in-memory test vault for storage transitions. No real credentials.
function syntheticVault() {
  const records = new Map<string, string>();
  return {
    async encryptStringAsync(s: string) {
      const k = randomUUID();
      records.set(k, s);
      return Buffer.from(k);
    },
    async decryptStringAsync(data: Buffer) {
      return { result: records.get(data.toString())! };
    },
  };
}
function temporary(t: { after(cb: () => void): void }) {
  const dir = mkdtempSync(join(tmpdir(), "agentport-safety-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return dir;
}
test("pending grants survive only in the protected store", async (t) => {
  const dir = temporary(t);
  const pending = {
    accessToken: "fixture-pending-access",
    refreshToken: "fixture-pending-refresh",
    idToken: "fixture-pending-id",
    expiresAt: Date.now() + 60000,
    scopes: ["openid"],
  };
  const record = {
    hostId: "host",
    clientId: "client",
    subject: "user",
    pending,
  };
  const vault = syntheticVault();
  await profileStorage(dir, vault).save(record);
  assert.deepEqual((await profileStorage(dir, vault).load())?.pending, pending);
  assert.doesNotMatch(
    readFileSync(join(dir, "session.bin"), "utf8"),
    /fixture-pending/,
  );
  await profileStorage(dir).save(record);
  assert.equal((await profileStorage(dir, vault).load())?.pending, undefined);
  assert.doesNotMatch(
    readFileSync(join(dir, "registration.json"), "utf8"),
    /pending/i,
  );
});
test("a memory-only login and logout cannot resurrect older encrypted credentials", async (t) => {
  const profile = temporary(t);
  const vault = syntheticVault();
  const id = await FakeIdentity.create();
  const session = (secure: boolean) =>
    new Connector({
      ...id.options(),
      storage: profileStorage(profile, secure ? vault : undefined),
    });
  await session(true).signIn();
  const fallback = session(false);
  assert.equal((await fallback.getSession()).state, "signed-out");
  // Merely opening during an outage cannot destroy the previous login.
  assert.equal((await session(true).getSession()).state, "connected");
  assert.equal((await fallback.signIn()).state, "connected");
  assert.ok(!existsSync(join(profile, "session.bin")));
  await fallback.signOut();
  const data = JSON.parse(
    readFileSync(join(profile, "registration.json"), "utf8"),
  );
  assert.deepEqual(Object.keys(data).sort(), ["clientId", "hostId", "subject"]);
  assert.equal((await session(true).getSession()).state, "signed-out");
});
test("logout alone during a storage outage invalidates the dormant file", async (t) => {
  const dir = temporary(t);
  const id = await FakeIdentity.create();
  const secure = profileStorage(dir, syntheticVault());
  await new Connector({ ...id.options(), storage: secure }).signIn();
  await new Connector({
    ...id.options(),
    storage: profileStorage(dir),
  }).signOut();
  assert.equal(
    (await new Connector({ ...id.options(), storage: secure }).getSession())
      .state,
    "signed-out",
  );
});
test("a plaintext registration cannot inject tokens when OS encryption returns", async (t) => {
  const dir = temporary(t);
  writeFileSync(
    join(dir, "registration.json"),
    JSON.stringify({
      hostId: "fixture",
      accessToken: "fixture",
      refreshToken: "fixture",
      scopes: ["chatgpt.tokens.use.direct"],
    }),
  );
  const store = profileStorage(dir, syntheticVault());
  assert.deepEqual(await store.load(), { hostId: "fixture" });
});
test("authorization URL and public session contain no token material, including on re-consent", async () => {
  const id = await FakeIdentity.create();
  id.scope = "openid profile email";
  const client = new Connector(id.options());
  await client.signIn();
  await client.signIn();
  for (const u of id.browserURLs) {
    assert.equal(u.origin, "https://auth.openai.com");
    assert.equal(u.pathname, "/api/accounts/authorize");
    assert.equal(u.searchParams.get("code_challenge_method"), "S256");
    assert.equal(
      new URL(u.searchParams.get("redirect_uri")!).hostname,
      "127.0.0.1",
    );
    for (const key of [
      "code_verifier",
      "id_token_hint",
      "login_hint",
      "access_token",
      "refresh_token",
      "client_secret",
    ])
      assert.ok(!u.searchParams.has(key));
  }
  assert.ok(!("idToken" in id.record!));
  assert.deepEqual(Object.keys(await client.getSession()).sort(), [
    "email",
    "state",
    "warning",
  ]);
  assert.equal((await client.signOut()).email, undefined);
});
test("off-origin revocation endpoints are refused and authenticated HTTP requests forbid redirects", async () => {
  const id = await FakeIdentity.create();
  const visited: string[] = [];
  const client = new Connector({
    ...id.options(),
    fetch: async (url, init) => {
      const u = new URL(String(url));
      visited.push(u.origin);
      assert.equal(init?.redirect, "error");
      if (u.pathname.endsWith("/openid-configuration"))
        return Response.json({
          revocation_endpoint: "https://untrusted.invalid/revoke",
        });
      if (u.pathname === "/v1/models")
        return Response.json({
          models: [{ slug: "test", display_name: "Test", visibility: "list" }],
        });
      if (u.pathname === "/v1/responses") return sse([completed()]);
      return id.fetch(url, init);
    },
  });
  await client.signIn();
  await client.listModels();
  await client.run({ model: "test", text: "test" });
  assert.ok((await client.signOut()).warning);
  assert.deepEqual(
    [...new Set(visited)],
    ["https://auth.openai.com", "https://api.openai.com"],
  );
});
test("recognizable credentials and callback links do not reach inference in chat or tool runs", async () => {
  const id = await FakeIdentity.create();
  let sent = 0;
  const client = new Connector({
    ...id.options(),
    fetch: transport(id, () => {
      sent++;
      return sse([completed()]);
    }),
  });
  await client.signIn();
  const samples = [
    "http://127.0.0.1:1234/auth/callback?code=example",
    "https://auth.openai.com/api/accounts/authorize?state=example",
    "Bearer " + "x".repeat(30),
    "refresh_token=example",
    "sk-" + "a".repeat(30),
  ];
  for (const text of samples) {
    await assert.rejects(client.chat({ text, model: "test" }), {
      code: "sensitive_input",
    });
    await assert.rejects(client.run({ text, model: "test" }), {
      code: "sensitive_input",
    });
  }
  assert.equal(sent, 0);
});

for (const mode of ["401", "refresh"] as const) {
  test(
    "a failed invalidation write never restores a rejected session: " + mode,
    async () => {
      const id = await FakeIdentity.create();
      let requests = 0;
      if (mode === "refresh") {
        id.tokenLifetime = 1;
        id.refreshRevoked = true;
      }
      const client = new Connector({
        ...id.options(),
        fetch: async (url, init) => {
          requests++;
          if (String(url).endsWith("/models"))
            return Response.json(
              { error: { code: "invalid_token" } },
              { status: 401 },
            );
          return id.fetch(url, init);
        },
      });
      await client.signIn();
      id.storage.save = async () => {
        throw new Error("storage fixture");
      };
      await assert.rejects(client.listModels(), { code: "storage" });
      assert.equal((await client.getSession()).state, "reauth-required");
      const before = requests;
      await assert.rejects(client.listModels(), { code: "reauth_required" });
      assert.equal(requests, before);
    },
  );
}

test("serialized connectors omit credentials and reject secrets in request metadata", async () => {
  const id = await FakeIdentity.create();
  const client = new Connector(id.options());
  await client.signIn();
  assert.equal(JSON.stringify(client), "{}");
  assert.equal((client as unknown as Record<string, unknown>).auth, undefined);
  await assert.rejects(
    client.chat({
      text: "test",
      model: "example",
      instructions: "access_token=fixture",
    }),
    { code: "sensitive_input" },
  );
});
