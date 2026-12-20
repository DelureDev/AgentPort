import test from "node:test";
import assert from "node:assert/strict";
import { z } from "zod";
import { Connector } from "../src/index.js";
import { FakeIdentity } from "./identity.js";
import {
  transport,
  call,
  completed,
  delta,
  message,
  sse,
  type Body,
} from "./transport.js";

const request = { model: "example", text: "Hello" };
async function provider(factory: (n: number, body: Body) => Response) {
  const id = await FakeIdentity.create();
  const bodies: Body[] = [];
  const client = new Connector({
    ...id.options(),
    fetch: transport(id, (body) => {
      bodies.push(body);
      return factory(bodies.length, body);
    }),
  });
  await client.signIn();
  return { client, bodies, id };
}
test("account catalog order, stateless HTTP, completed turns only, context reset", async () => {
  const { client, bodies } = await provider((n) =>
    sse([delta("Hi "), delta("🌍"), completed(message("Hi 🌍"))]),
  );
  assert.deepEqual(
    (await client.listModels()).map((m) => m.slug),
    ["example", "second"],
  );
  const pieces: string[] = [];
  assert.equal(
    await client.chat({ ...request, onText: (p) => pieces.push(p) }),
    "Hi 🌍",
  );
  assert.deepEqual(pieces, ["Hi ", "🌍"]);
  await client.chat(request);
  assert.deepEqual(
    bodies[1].input.map((i) => i.role),
    ["user", "assistant", "user"],
  );
  client.clear();
  await client.chat(request);
  assert.equal(bodies[2].input.length, 1);
  for (const b of bodies) {
    assert.deepEqual(Object.keys(b).sort(), [
      "include",
      "input",
      "instructions",
      "model",
      "store",
      "stream",
    ]);
    assert.equal(b.store, false);
    assert.equal(b.stream, true);
  }
});
test("abort stream; no duplicate, failed or cancelled turns in context; timeout", async () => {
  const { client, bodies } = await provider((n) =>
    n < 3
      ? sse([delta("start"), completed()], 120)
      : sse([completed(message("Done"))]),
  );
  const stop = new AbortController();
  const pending = client.chat({
    ...request,
    signal: stop.signal,
    onText: () => stop.abort(),
  });
  await assert.rejects(client.chat(request), { code: "busy" });
  await assert.rejects(pending, { code: "cancelled" });
  await assert.rejects(client.chat({ ...request, timeoutMs: 30 }), {
    code: "timeout",
  });
  await client.chat(request);
  assert.equal(bodies[2].input.length, 1);
});
for (const [status, code] of [
  [401, "unauthorized"],
  [403, "forbidden"],
  [429, "limit"],
  [503, "temporary"],
  [400, "unsupported"],
] as const) {
  test("HTTP " + status + " no fallback/retry", async () => {
    const { client, bodies } = await provider(() =>
      Response.json(
        status === 400
          ? {
              error: {
                code: "subscription_sharing_unsupported_capability",
                param: "tools",
              },
            }
          : { detail: "untrusted" },
        { status },
      ),
    );
    await assert.rejects(client.chat(request), { code });
    assert.equal(
      (await client.getSession()).state,
      status === 401 ? "reauth-required" : "connected",
    );
    if (code === "limit")
      await assert.rejects(client.chat(request), { code: "limit" });
    assert.equal(bodies.length, 1);
  });
}
for (const [code, event] of [
  ["interrupted", null],
  [
    "incomplete",
    { type: "response.incomplete", response: { status: "incomplete" } },
  ],
  [
    "limit",
    {
      type: "response.failed",
      response: {
        error: { code: "subscription_sharing_usage_limit_exceeded" },
      },
    },
  ],
  [
    "temporary",
    { type: "error", code: "subscription_sharing_usage_unavailable" },
  ],
  [
    "forbidden",
    {
      type: "response.failed",
      response: { error: { code: "subscription_sharing_user_not_eligible" } },
    },
  ],
  [
    "unsupported",
    {
      type: "response.failed",
      response: {
        error: {
          code: "subscription_sharing_unsupported_capability",
          param: "tools",
        },
      },
    },
  ],
] as const) {
  test("midstream failure: " + code, async () => {
    const { client, bodies } = await provider(() =>
      sse([delta("part"), ...(event ? [event] : [])]),
    );
    let text = "";
    await assert.rejects(
      client.chat({ ...request, onText: (d) => (text += d) }),
      { code },
    );
    assert.equal(text, "part");
    assert.equal(bodies.length, 1);
  });
}
test("namespace and encrypted reasoning replay; both original call IDs and outputs are preserved", async () => {
  const reasoning = {
    type: "reasoning",
    encrypted_content: "opaque",
    summary: [],
  };
  const { client, bodies } = await provider((n) =>
    sse([
      n === 1
        ? completed(reasoning, call("list_items", {}, "call_1"))
        : n === 2
          ? completed(call("count_items", { items: ["a"] }, "call_2"))
          : completed(message("OK")),
    ]),
  );
  const events: string[] = [];
  client.registerTool("list_items", "list", z.strictObject({}), () => ["a"]);
  client.registerTool(
    "count_items",
    "plan",
    z.strictObject({ items: z.array(z.string()) }),
    (args) => args.items.length,
  );
  assert.equal(
    await client.run({
      ...request,
      onTool: (e) => events.push(e.name + e.phase),
    }),
    "OK",
  );
  assert.deepEqual(events, [
    "list_itemsstart",
    "list_itemsend",
    "count_itemsstart",
    "count_itemsend",
  ]);
  assert.equal(bodies[0].tools![0].type, "namespace");
  assert.equal(
    bodies[0].tools![0].tools[0].parameters.additionalProperties,
    false,
  );
  assert.deepEqual(bodies[1].input[1], reasoning);
  assert.deepEqual(
    bodies[2].input.filter((i) => i.type === "function_call_output"),
    [
      { type: "function_call_output", call_id: "call_1", output: '["a"]' },
      { type: "function_call_output", call_id: "call_2", output: "1" },
    ],
  );
});
for (const [expected, fn, count] of [
  ["arguments", () => call("echo", { extra: true }), 0],
  ["arguments", () => ({ ...call("echo", {}), arguments: "{" }), 0],
  ["unknown_tool", () => call("shell", {}), 0],
  ["unknown_tool", () => ({ ...call("echo", {}), namespace: "other" }), 0],
  ["duplicate", () => call("echo", {}), 1],
  ["budget", (n: number) => call("echo", {}, String(n)), 3],
] as const) {
  test(
    "safe function rejection " + expected + " expected calls " + count,
    async () => {
      const { client, bodies } = await provider((n) => sse([completed(fn(n))]));
      let calls = 0;
      client.registerTool("echo", "echo", z.strictObject({}), () => ++calls);
      await assert.rejects(client.run(request), { code: expected });
      assert.equal(calls, count);
      assert.ok(bodies.length <= 4);
    },
  );
}
test("unfinished arguments or a JSON text message cannot execute a function", async () => {
  const item = call("echo", {});
  const { client } = await provider((n) =>
    n === 1
      ? sse([{ type: "response.output_item.done", item }])
      : sse([completed(message(JSON.stringify(item)))]),
  );
  let executed = false;
  client.registerTool(
    "echo",
    "echo",
    z.strictObject({}),
    () => (executed = true),
  );
  await assert.rejects(client.run(request), { code: "interrupted" });
  await client.run(request);
  assert.equal(executed, false);
});
test("deadline bounds a stalled asynchronous handler and stops further requests", async () => {
  const { client, bodies } = await provider(() =>
    sse([completed(call("hold", {}))]),
  );
  client.registerTool(
    "hold",
    "hold",
    z.strictObject({}),
    () => new Promise((resolve) => setTimeout(resolve, 300)),
  );
  await assert.rejects(client.run({ ...request, timeoutMs: 100 }), {
    code: "timeout",
  });
  assert.equal(bodies.length, 1);
});

for (const mode of ["abort", "signOut"] as const) {
  test("a tool cannot start after " + mode + " in onTool", async () => {
    const { client, bodies } = await provider(() =>
      sse([completed(call("echo", {}))]),
    );
    let invocations = 0;
    let logout: ReturnType<Connector["signOut"]> | undefined;
    const controller = new AbortController();
    client.registerTool(
      "echo",
      "echo",
      z.strictObject({}),
      () => ++invocations,
    );
    await assert.rejects(
      client.run({
        ...request,
        signal: controller.signal,
        onTool: ({ phase }) => {
          if (phase !== "start") return;
          if (mode === "abort") controller.abort();
          else logout = client.signOut();
        },
      }),
      { code: "cancelled" },
    );
    if (logout) await logout;
    assert.equal(invocations, 0);
    assert.equal(bodies.length, 1);
  });
}

test("the call budget applies to a whole batch before invocation", async () => {
  const { client } = await provider(() =>
    sse([
      completed(
        ...Array.from({ length: 17 }, (_, i) => call("echo", {}, String(i))),
      ),
    ]),
  );
  let invoked = 0;
  client.registerTool("echo", "echo", z.strictObject({}), () => ++invoked);
  await assert.rejects(client.run(request), { code: "budget" });
  assert.equal(invoked, 0);
});

for (const [result, code] of [
  [undefined, "tool_output"],
  [1n, "tool_output"],
  ["x".repeat(1024 * 1024), "budget"],
  [{ refresh_token: "fixture" }, "sensitive_input"],
] as const) {
  test("unsafe tool output is withheld: " + code, async () => {
    const { client, bodies } = await provider(() =>
      sse([completed(call("echo", {}))]),
    );
    client.registerTool("echo", "echo", z.strictObject({}), () => result);
    await assert.rejects(client.run(request), { code });
    assert.equal(bodies.length, 1);
  });
}

test("response byte limit covers multiple streamed events", async () => {
  const frame = new TextEncoder().encode(
    "data: " + JSON.stringify(delta("a".repeat(1024 * 1024))) + "\n\n",
  );
  const { client } = await provider(
    () =>
      new Response(
        new ReadableStream({
          start(controller) {
            for (let i = 0; i < 8; i++) controller.enqueue(frame);
            controller.close();
          },
        }),
      ),
  );
  await assert.rejects(client.chat(request), { code: "budget" });
});
