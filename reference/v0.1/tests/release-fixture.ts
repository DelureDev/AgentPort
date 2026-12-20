import assert from "node:assert/strict";
import { FakeIdentity } from "./identity.js";
import {
  call,
  completed,
  delta,
  message,
  sse,
  transport,
} from "./transport.js";

export async function synthetic() {
  const id = await FakeIdentity.create();
  let round = 0;
  const reply = (text: string) => sse([delta(text), completed(message(text))]);
  return {
    openBrowser: id.openBrowser,
    fetch: transport(id, (body) => {
      assert.equal(body.store, false);
      assert.equal(body.model, "example");
      switch (++round) {
        case 1:
          return reply("ready");
        case 2:
          assert.equal(body.input.length, 3);
          assert.match(JSON.stringify(body.input[0]), /37/);
          return reply("42");
        case 3:
          assert.ok(body.tools?.length);
          return sse([completed(call("minutes_to_seconds", { minutes: 12 }))]);
        case 4:
          assert.equal(
            body.input.at(-1)?.output,
            JSON.stringify({ seconds: 720 }),
          );
          return reply("720");
        case 5:
          return reply("begin");
        default:
          throw Error("Unexpected request");
      }
    }),
  };
}
