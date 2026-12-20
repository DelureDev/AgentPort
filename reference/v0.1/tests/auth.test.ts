import test from "node:test";
import assert from "node:assert/strict";
import { AuthError, AuthManager } from "../src/auth.js";
import { FakeIdentity } from "./identity.js";

test("token rejection reports only the HTTP status and allowlisted codes", async () => {
  const identity = await FakeIdentity.create();
  for (const [status, payload, expected] of [
    [
      400,
      { error: "invalid_grant", error_description: "private-fixture" },
      "invalid_grant",
    ],
    [
      403,
      {
        error: {
          code: "3p_delegated_access_policy_denied",
          message: "private-fixture",
        },
      },
      "3p_delegated_access_policy_denied",
    ],
    [
      403,
      { detail: { code: "unsupported_country_region_territory" } },
      "unsupported_country_region_territory",
    ],
    [
      403,
      { error_code: "subscription_sharing_user_not_eligible" },
      "subscription_sharing_user_not_eligible",
    ],
    [
      429,
      {
        error: "private-fixture",
        code: "private-fixture",
        request_id: "private-fixture",
      },
      undefined,
    ],
    [503, "<html>private-fixture</html>", undefined],
    [407, "<html>private-fixture</html>", undefined],
  ] as const) {
    const options = identity.options();
    let request: RequestInit | undefined;
    options.fetch = async (_, init) => {
      request = init;
      return typeof payload === "string"
        ? new Response(payload, { status })
        : Response.json(payload, { status });
    };
    const auth = new AuthManager(options);
    await assert.rejects(auth.signIn(), (e: unknown) => {
      assert.ok(e instanceof AuthError);
      assert.equal(e.status, status);
      assert.equal(e.serviceCode, expected);
      assert.ok(
        e.message.includes("Authorization code exchange · HTTP " + status),
      );
      if (expected) assert.ok(e.message.includes(expected));
      if (status === 407) assert.match(e.message, /proxy/);
      if (expected === "unsupported_country_region_territory")
        assert.match(e.message, /connection region/);
      assert.doesNotMatch(
        e.message + JSON.stringify(e),
        /private-fixture|fake-code|oaiapp_test|127\.0\.0\.1/,
      );
      return true;
    });
    const headers = new Headers(request?.headers);
    assert.equal(
      headers.get("content-type"),
      "application/x-www-form-urlencoded",
    );
    assert.equal(headers.get("accept"), "application/json");
    assert.ok(request?.body instanceof URLSearchParams);
    assert.equal(request.body.get("client_id"), "oaiapp_test");
    assert.equal(request.body.get("resource"), "https://api.openai.com/v1");
    assert.equal((await auth.getSession()).state, "signed-out");
    assert.equal(identity.record?.accessToken, undefined);
  }
});

test("loopback response removes the query locally and does not echo the callback", async () => {
  const identity = await FakeIdentity.create();
  const options = identity.options();
  let page!: Promise<Response>;
  let state!: string;
  options.openBrowser = async (value) => {
    const params = new URL(value).searchParams;
    state = params.get("state")!;
    const url = new URL(params.get("redirect_uri")!);
    url.search = new URLSearchParams({
      state,
      code: "private-fixture",
      client_id: "oaiapp_example",
    }).toString();
    page = globalThis.fetch(url);
    await page;
  };
  options.fetch = async () =>
    Response.json({ error: "invalid_grant" }, { status: 400 });
  await assert.rejects(new AuthManager(options).signIn(), {
    code: "reauth_required",
  });
  const response = await page;
  const html = await response.text();
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.equal(response.headers.get("referrer-policy"), "no-referrer");
  const nonce = html.match(/<script nonce="([^"]+)">/)?.[1];
  assert.ok(nonce);
  const policy = response.headers.get("content-security-policy")!;
  assert.ok(policy.includes("script-src 'nonce-" + nonce + "'"));
  assert.ok(policy.includes("default-src 'none'"));
  assert.ok(html.includes('history.replaceState(null,"","/auth/received")'));
  assert.doesNotMatch(html, /private-fixture|oaiapp_example/);
  assert.ok(!html.includes(state));
});

test("expired first code retains the issued registration without signing in", async () => {
  const identity = await FakeIdentity.create();
  const options = identity.options();
  options.fetch = async (input, init) =>
    String(input).endsWith("/oauth/token")
      ? Response.json({ error: "invalid_grant" }, { status: 400 })
      : identity.fetch(input, init);
  const first = new AuthManager(options);
  await assert.rejects(first.signIn(), { code: "reauth_required" });
  assert.equal((await first.getSession()).state, "signed-out");
  assert.equal(identity.record?.accessToken, undefined);
  assert.equal(
    (await new AuthManager(identity.options()).signIn()).state,
    "connected",
  );
  const [a, b] = identity.browserURLs.map((u) => u.searchParams);
  assert.equal(b.get("client_id"), "oaiapp_test");
  assert.equal(b.get("ext_agent_host_id"), a.get("ext_agent_host_id"));
  assert.ok(!b.has("agent_name_hint") && !b.has("prompt"));
  for (const key of ["state", "nonce", "code_challenge"])
    assert.notEqual(a.get(key), b.get(key));
});

test("real loopback PKCE login, restore, registration reuse and isolated logout", async () => {
  const identity = await FakeIdentity.create(),
    other = await FakeIdentity.create();
  const auth = new AuthManager(identity.options()),
    second = new AuthManager(other.options("Other app"));
  assert.equal((await auth.signIn()).state, "connected");
  await second.signIn();
  assert.equal(
    (await new AuthManager(identity.options()).getSession()).state,
    "connected",
  );
  const host = identity.record!.hostId;
  await auth.signOut();
  assert.equal(identity.revocations, 1);
  assert.equal(identity.record!.accessToken, undefined);
  assert.equal((await second.getSession()).state, "connected");
  await auth.signIn();
  assert.equal(
    identity.browserURLs[1]!.searchParams.get("client_id"),
    "oaiapp_test",
  );
  assert.equal(
    identity.browserURLs[1]!.searchParams.has("agent_name_hint"),
    false,
  );
  assert.equal(identity.record!.hostId, host);
});
for (const [field, code] of [
  ["wrongState", "state_mismatch"],
  ["wrongNonce", "invalid_identity"],
  ["wrongAudience", "invalid_identity"],
  ["expiredToken", "invalid_identity"],
] as const)
  test(`reject ${field}`, async () => {
    const identity = await FakeIdentity.create();
    identity[field] = true;
    await assert.rejects(new AuthManager(identity.options()).signIn(), {
      code,
    });
    assert.equal(identity.record?.accessToken, undefined);
  });
test("denial and granted scope control access independently of login", async () => {
  const identity = await FakeIdentity.create();
  identity.callbackError = "access_denied";
  const auth = new AuthManager(identity.options());
  await assert.rejects(auth.signIn(), { code: "access_denied" });
  identity.callbackError = undefined;
  identity.scope = "openid";
  assert.equal((await auth.signIn()).state, "signed-in-no-plan");
  await assert.rejects(auth.getAccessToken(), { code: "plan_required" });
  await auth.signIn();
  assert.equal(
    identity.browserURLs.at(-1)!.searchParams.get("prompt"),
    "consent",
  );
});
test("single refresh, rotated credentials, revoked refresh requires login", async () => {
  const identity = await FakeIdentity.create();
  identity.tokenLifetime = 1;
  const auth = new AuthManager(identity.options());
  await auth.signIn();
  assert.deepEqual(
    await Promise.all([auth.getAccessToken(), auth.getAccessToken()]),
    ["access-1", "access-1"],
  );
  assert.equal(identity.refreshes, 1);
  assert.equal(identity.record!.refreshToken, "refresh-1");
  identity.refreshRevoked = true;
  await assert.rejects(auth.getAccessToken(), { code: "reauth_required" });
  assert.equal((await auth.getSession()).state, "reauth-required");
});
test("insecure storage retains metadata only; logout warns when revocation fails", async () => {
  const identity = await FakeIdentity.create();
  const options = identity.options();
  options.storage = { ...identity.storage, secure: false };
  const auth = new AuthManager(options);
  assert.ok((await auth.signIn()).warning);
  assert.equal(identity.record!.accessToken, undefined);
  identity.revocationFails = true;
  assert.match((await auth.signOut()).warning!, /not confirmed/);
});
test("cancel and timeout close listener without retaining credentials", async () => {
  const identity = await FakeIdentity.create();
  const options = identity.options();
  options.openBrowser = async () => {};
  options.timeoutMs = 20;
  await assert.rejects(new AuthManager(options).signIn(), { code: "timeout" });
  const controller = new AbortController();
  options.timeoutMs = 1000;
  options.openBrowser = async () => {
    controller.abort();
  };
  await assert.rejects(new AuthManager(options).signIn(controller.signal), {
    code: "cancelled",
  });
});
test("returning authorization rejects substituted registration and account", async () => {
  const identity = await FakeIdentity.create(),
    auth = new AuthManager(identity.options());
  await auth.signIn();
  identity.callbackClientId = "oaiapp_other";
  await assert.rejects(auth.signIn(), { code: "invalid_registration" });
  identity.callbackClientId = undefined;
  identity.subject = "other-user";
  await assert.rejects(auth.signIn(), { code: "invalid_identity" });
  assert.equal(identity.record!.subject, "test-user");
});
test("hung browser is bounded and listener is closed after timeout", async () => {
  const identity = await FakeIdentity.create(),
    options = identity.options();
  let callback = "";
  options.timeoutMs = 20;
  options.openBrowser = async (value) => {
    callback = new URL(value).searchParams.get("redirect_uri")!;
    await new Promise(() => {});
  };
  await assert.rejects(new AuthManager(options).signIn(), { code: "timeout" });
  await assert.rejects(globalThis.fetch(callback));
});
for (const code of [
  "invalid_refresh_token",
  "token_expired",
  "refresh_token_expired",
  "refresh_token_invalidated",
  "refresh_token_reused",
])
  test(`terminal refresh ${code}`, async () => {
    const identity = await FakeIdentity.create();
    identity.tokenLifetime = 1;
    const auth = new AuthManager(identity.options());
    await auth.signIn();
    identity.refreshError = code;
    await assert.rejects(auth.getAccessToken(), { code: "reauth_required" });
    assert.equal(identity.record!.refreshToken, undefined);
    assert.equal(identity.record!.clientId, "oaiapp_test");
  });
test("cancellation while secure storage writes restores previous credentials", async () => {
  const identity = await FakeIdentity.create(),
    options = identity.options(),
    controller = new AbortController();
  const save = options.storage.save;
  options.storage = {
    ...options.storage,
    save: async (record) => {
      if (record.accessToken) controller.abort();
      await save(record);
    },
  };
  await assert.rejects(new AuthManager(options).signIn(controller.signal), {
    code: "cancelled",
  });
  assert.equal(identity.record!.accessToken, undefined);
});
