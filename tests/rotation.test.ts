import test from "node:test";
import assert from "node:assert/strict";
import { AuthManager, type AuthRecord } from "../src/auth.js";
import { FakeIdentity } from "./identity.js";

function latch() {
  let open!: () => void;
  const wait = new Promise<void>((resolve) => {
    open = resolve;
  });
  return { wait, open };
}
for (const mode of ["lost response", "malformed success"] as const) {
  test("refresh " + mode + " cannot re-enable the previous grant", async () => {
    const id = await FakeIdentity.create();
    id.tokenLifetime = 1;
    const options = id.options();
    options.fetch = async (url, init) => {
      const response = await id.fetch(url, init);
      if (!String(init?.body).includes("grant_type=refresh_token"))
        return response;
      if (mode === "lost response") throw new TypeError("disconnected");
      return new Response("not JSON");
    };
    const manager = new AuthManager(options);
    await manager.signIn();
    await assert.rejects(manager.getAccessToken(), { code: "network" });
    assert.equal(id.record?.refreshToken, undefined);
    for (const client of [manager, new AuthManager(options)]) {
      assert.equal((await client.getSession()).state, "reauth-required");
      await assert.rejects(client.getAccessToken(), {
        code: "reauth_required",
      });
    }
    assert.equal(id.refreshes, 1);
    assert.match(
      (await new AuthManager(options).signOut()).warning!,
      /not confirmed/,
    );
  });
}

async function fixture() {
  const id = await FakeIdentity.create();
  const options = id.options();
  const state = {
    failKeys: false,
    failWrite: "",
    pause: "",
    revoked: "",
    transient: false,
  };
  const paused = latch(),
    resume = latch();
  const delay = async (stage: string) => {
    if (state.pause !== stage) return;
    paused.open();
    await resume.wait;
  };
  options.fetch = async (input, init) => {
    const path = new URL(String(input)).pathname;
    if (path.endsWith("/jwks.json")) {
      await delay("keys");
      if (state.failKeys) return new Response(null, { status: 503 });
    }
    if (path.endsWith("/revoke"))
      state.revoked = new URLSearchParams(String(init?.body)).get("token")!;
    const rotating =
      path.endsWith("/token") &&
      String(init?.body).includes("grant_type=refresh_token");
    if (rotating && state.transient) return new Response(null, { status: 503 });
    const result = await id.fetch(input, init);
    if (rotating) await delay("response");
    return result;
  };
  const save = id.storage.save;
  options.storage = {
    ...id.storage,
    save: async (record: AuthRecord) => {
      const phase = record.pending
        ? "checkpoint"
        : record.accessToken
          ? "promote"
          : record.reauthRequired
            ? "marker"
            : "registration";
      await delay(phase);
      if (phase === state.failWrite) throw Error("synthetic vault unavailable");
      await save(record);
    },
  };
  const auth = new AuthManager(options);
  id.tokenLifetime = 1;
  await auth.signIn();
  id.tokenLifetime = 3600;
  return { auth, id, options, state, paused, resume };
}

test("a JWKS outage leaves only a protected pending grant and restart verifies it without reusing the spent token", async () => {
  const { auth, id, options, state } = await fixture();
  state.failKeys = true;
  await assert.rejects(auth.getAccessToken(), { code: "network" });
  assert.equal(id.record?.accessToken, undefined);
  assert.equal(id.record?.refreshToken, undefined);
  assert.equal(id.record?.pending?.refreshToken, "refresh-1");
  const restarted = new AuthManager(options);
  await assert.rejects(restarted.getAccessToken(), { code: "network" });
  state.failKeys = false;
  assert.equal((await restarted.getSession()).state, "connected");
  assert.equal(await restarted.getAccessToken(), "access-1");
  assert.equal(id.refreshes, 1);
  assert.equal(id.record?.pending, undefined);
  assert.ok(!JSON.stringify(id.record).includes("idToken"));
});

for (const phase of ["checkpoint", "promote"])
  test(
    "a failed " + phase + " write never retries a consumed grant",
    async () => {
      const { auth, id, options, state } = await fixture();
      state.failWrite = phase;
      await assert.rejects(auth.getAccessToken(), { code: "storage" });
      assert.equal(id.record?.accessToken, undefined);
      assert.equal(id.record?.refreshToken, undefined);
      if (phase === "checkpoint") {
        const restarted = new AuthManager(options);
        assert.equal((await restarted.getSession()).state, "reauth-required");
        await assert.rejects(restarted.getAccessToken(), {
          code: "reauth_required",
        });
      }
      state.failWrite = "";
      const recovered = phase === "promote" ? new AuthManager(options) : auth;
      assert.equal(await recovered.getAccessToken(), "access-1");
      assert.equal(id.refreshes, 1);
    },
  );

for (const stage of ["response", "keys", "checkpoint", "promote"])
  test(
    "concurrent logout during " + stage + " revokes the newest token once",
    { timeout: 5000 },
    async () => {
      const { auth, id, options, state, paused, resume } = await fixture();
      state.pause = stage;
      const refresh = auth.getAccessToken();
      await paused.wait;
      const first = auth.signOut(),
        second = auth.signOut();
      resume.open();
      await assert.rejects(refresh, { code: "cancelled" });
      const results = await Promise.all([first, second]);
      for (const result of results) assert.equal(result.state, "signed-out");
      assert.equal(state.revoked, "refresh-1");
      assert.equal(id.revocations, 1);
      assert.equal(id.record?.pending, undefined);
      assert.equal(
        (await new AuthManager(options).getSession()).state,
        "signed-out",
      );
    },
  );

test("refresh cannot switch subject or reuse a rejected replacement", async () => {
  const { auth, id, options } = await fixture();
  id.subject = "unexpected";
  await assert.rejects(auth.getAccessToken(), { code: "invalid_identity" });
  const restarted = new AuthManager(options);
  assert.equal(id.record?.pending, undefined);
  assert.equal((await restarted.getSession()).state, "reauth-required");
  await assert.rejects(restarted.getAccessToken(), { code: "reauth_required" });
  assert.equal(id.refreshes, 1);
});

test("a pending replacement that expires before recovery cannot authorize inference", async () => {
  const { auth, id, options, state } = await fixture();
  state.failKeys = true;
  await assert.rejects(auth.getAccessToken(), { code: "network" });
  id.record!.pending!.expiresAt = Date.now() - 1;
  state.failKeys = false;
  await assert.rejects(new AuthManager(options).getAccessToken(), {
    code: "reauth_required",
  });
  assert.equal(id.record?.pending, undefined);
  assert.equal(id.refreshes, 1);
});

test("a service refusal before rotation preserves the previous session", async () => {
  const { auth, id, options, state } = await fixture();
  state.transient = true;
  await assert.rejects(auth.getAccessToken(), { code: "network", status: 503 });
  assert.equal(id.record?.refreshToken, "refresh-0");
  state.transient = false;
  assert.equal(await new AuthManager(options).getAccessToken(), "access-1");
});

test("unrelated loopback traffic cannot consume the valid attempt or exchange twice", async () => {
  const id = await FakeIdentity.create(),
    options = id.options();
  let exchanges = 0;
  const results: number[] = [];
  options.fetch = async (input, init) => {
    if (String(input).endsWith("/oauth/token")) exchanges++;
    return id.fetch(input, init);
  };
  const done = latch();
  options.openBrowser = async (input) => {
    const params = new URL(input).searchParams;
    const bad = new URL(params.get("redirect_uri")!);
    bad.searchParams.set("state", "wrong");
    results.push((await fetch(bad)).status);
    bad.searchParams.append("state", params.get("state")!);
    results.push((await fetch(bad)).status);
    await id.openBrowser(input);
    await id.openBrowser(input).catch(() => {});
    done.open();
  };
  const manager = new AuthManager(options);
  assert.equal((await manager.signIn()).state, "connected");
  await done.wait;
  assert.deepEqual(results, [400, 400]);
  assert.equal(exchanges, 1);
});
