import { FakeIdentity } from "./identity.js";

export const catalog = {
  models: [
    { slug: "hidden", display_name: "Hidden", visibility: "hide" },
    { slug: "example", display_name: "Test model", visibility: "list" },
    { slug: "second", display_name: "Other model", visibility: "list" },
  ],
};
export function completed(...output: unknown[]) {
  return {
    type: "response.completed",
    response: { status: "completed", output },
  };
}
export const delta = (delta: string) => ({
  type: "response.output_text.delta",
  delta,
});
export function call(name: string, args: unknown, call_id = name + "_id") {
  return {
    type: "function_call",
    namespace: "local",
    name,
    arguments: JSON.stringify(args),
    call_id,
    status: "completed",
  };
}
export function message(text: string) {
  return {
    type: "message",
    role: "assistant",
    status: "completed",
    content: [{ type: "output_text", text, annotations: [] }],
  };
}
export function sse(events: unknown[], delay = 0) {
  const encoder = new TextEncoder();
  let i = 0,
    stopped = false;
  return new Response(
    new ReadableStream({
      async pull(controller) {
        if (delay && i > 0) await new Promise((r) => setTimeout(r, delay));
        if (stopped) return;
        if (i >= events.length) {
          controller.close();
          return;
        }
        const frame = encoder.encode(
          "data: " + JSON.stringify(events[i++]) + "\r\n\r\n",
        );
        // Fragment frames including UTF-8 code points and CR/LF boundaries.
        for (let j = 0; j < frame.length; j += 17)
          controller.enqueue(frame.slice(j, j + 17));
      },
      cancel() {
        stopped = true;
      },
    }),
    { headers: { "Content-Type": "text/event-stream" } },
  );
}
export type Body = {
  input: Record<string, any>[];
  model: string;
  tools?: any[];
  [key: string]: any;
};
export function transport(
  id: FakeIdentity,
  respond: (body: Body, init: RequestInit) => Response,
): typeof fetch {
  return async (input, init) => {
    const url = String(input);
    if (url.startsWith("https://auth.openai.com/"))
      return id.fetch(input, init);
    if (
      !new Headers(init?.headers)
        .get("authorization")
        ?.startsWith("Bearer access-")
    )
      throw Error("Missing test authorization");
    if (url === "https://api.openai.com/v1/models" && init?.method === "GET")
      return Response.json(catalog);
    if (
      url === "https://api.openai.com/v1/responses" &&
      init?.method === "POST"
    )
      return respond(JSON.parse(String(init.body)), init);
    throw Error("Unexpected request");
  };
}
