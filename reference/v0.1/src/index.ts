import { z } from "zod";
import { AuthManager, AuthError, type AuthOptions } from "./auth.js";
import {
  receive,
  serviceError,
  ConnectorError,
  type Item,
} from "./responses.js";
export { AuthError };
export { profileStorage, type Encryption } from "./storage.js";
export type { AuthOptions, AuthRecord, AuthStorage, Session } from "./auth.js";
export { ConnectorError };

export type Model = { slug: string; display_name: string };
// Best-effort prevention of accidental sharing. Never treat this as a secret
// scanner or as a substitute for keeping sensitive files out of the selection.
export function looksLikeCredential(value: string) {
  return /(?:https?:\/\/(?:auth\.openai\.com\/[^\s?]*authorize|(?:127\.0\.0\.1|localhost)(?::\d+)?\/auth\/callback)\?|\b(?:access_token|refresh_token|id_token(?:_hint)?|code_verifier)["']?\s*[:=]\s*["']?[^\s"']+|\bBearer\s+[A-Za-z0-9._~+\/-]{16,}|\bsk-[A-Za-z0-9_-]{24,}|-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----|\beyJ[\w-]{12,}\.eyJ[\w-]{12,}\.[\w-]{12,})/i.test(
    value,
  );
}
export type ToolEvent = {
  name: string;
  callId: string;
  round: number;
  phase: "start" | "end";
};
export interface RequestOptions {
  model: string;
  text: string;
  instructions?: string;
  signal?: AbortSignal;
  timeoutMs?: number;
  onText?: (fragment: string) => void;
  onTool?: (event: ToolEvent) => void;
}
type Tool = {
  schema: z.ZodObject;
  description: string;
  handle: (
    args: unknown,
    context: { round: number; signal: AbortSignal },
  ) => unknown;
};
const callSchema = z.object({
  name: z.string(),
  namespace: z.literal("local").optional(),
  arguments: z.string().max(512000),
  call_id: z.string().min(1),
  status: z.literal("completed").optional(),
});
const modelSchema = z.object({
  slug: z.string().min(1),
  display_name: z.string().min(1),
  visibility: z.literal("list"),
});

function textOf(items: Item[]) {
  return items
    .filter((i) => i.type === "message")
    .flatMap((i) => (Array.isArray(i.content) ? i.content : []))
    .map((c) =>
      c?.type === "output_text" && typeof c.text === "string"
        ? c.text
        : c?.type === "refusal" && typeof c.refusal === "string"
          ? c.refusal
          : "",
    )
    .join("");
}
function replayable(item: Item) {
  return (
    item.type === "function_call" ||
    item.type === "message" ||
    (item.type === "reasoning" && typeof item.encrypted_content === "string")
  );
}

export class Connector {
  readonly #auth: AuthManager;
  readonly #transport: typeof fetch;
  #history: Item[] = [];
  readonly #tools = new Map<string, Tool>();
  #active?: AbortController;
  #limit = false;
  constructor(options: AuthOptions) {
    this.#auth = new AuthManager(options);
    this.#transport = options.fetch ?? globalThis.fetch;
  }
  getSession() {
    return this.#auth.getSession();
  }
  async signIn(signal?: AbortSignal) {
    if (this.#active) throw new ConnectorError("busy");
    const s = await this.#auth.signIn(signal);
    this.clear();
    this.#limit = false;
    return s;
  }
  signOut() {
    this.#active?.abort();
    this.#history = [];
    this.#limit = false;
    return this.#auth.signOut();
  }
  clear() {
    if (this.#active) throw new ConnectorError("busy");
    this.#history = [];
  }
  resumeAfterLimit() {
    this.#limit = false;
  }
  registerTool<S extends z.ZodObject>(
    name: string,
    description: string,
    schema: S,
    handler: (
      args: z.output<S>,
      context: { round: number; signal: AbortSignal },
    ) => unknown,
  ) {
    if (!/^[a-zA-Z0-9_-]{1,64}$/.test(name) || this.#tools.has(name))
      throw new ConnectorError("duplicate");
    this.#tools.set(name, {
      schema: schema.strict(),
      description,
      handle: (args, ctx) => handler(args as z.output<S>, ctx),
    });
    return this;
  }
  private async request(
    path: "models" | "responses",
    signal: AbortSignal,
    body?: Item,
  ) {
    signal.throwIfAborted();
    const token = await this.#auth.getAccessToken(signal);
    signal.throwIfAborted();
    let r: Response;
    try {
      r = await this.#transport("https://api.openai.com/v1/" + path, {
        method: body ? "POST" : "GET",
        headers: {
          Authorization: "Bearer " + token,
          ...(body
            ? {
                "Content-Type": "application/json",
                Accept: "text/event-stream",
              }
            : {}),
        },
        body: body ? JSON.stringify(body) : undefined,
        redirect: "error",
        signal,
      });
    } catch {
      throw new ConnectorError("temporary");
    }
    if (!r.ok) throw serviceError(r.status, await r.json().catch(() => null));
    return r;
  }
  private async execute<T>(
    signal: AbortSignal | undefined,
    ms: number,
    fn: (s: AbortSignal) => Promise<T>,
  ) {
    if (this.#active) throw new ConnectorError("busy");
    const deadline = AbortSignal.timeout(ms);
    const cancel = (this.#active = new AbortController());
    const joined = AbortSignal.any([
      cancel.signal,
      deadline,
      ...(signal ? [signal] : []),
    ]);
    try {
      const result = await fn(joined);
      joined.throwIfAborted();
      return result;
    } catch (e) {
      if (joined.aborted)
        throw new ConnectorError(deadline.aborted ? "timeout" : "cancelled");
      if (e instanceof ConnectorError) {
        if (e.code === "unauthorized") {
          this.#history = [];
          await this.#auth.invalidate();
        }
        if (e.code === "limit") this.#limit = true;
      }
      throw e;
    } finally {
      this.#active = undefined;
    }
  }
  listModels(signal?: AbortSignal): Promise<Model[]> {
    return this.execute(signal, 30000, async (s) => {
      const response = await this.request("models", s);
      const body = await response.json().catch(() => null);
      const models: Model[] = [];
      if (Array.isArray(body?.models))
        for (const item of body.models) {
          const model = modelSchema.safeParse(item);
          if (model.success)
            models.push({
              slug: model.data.slug,
              display_name: model.data.display_name,
            });
        }
      if (!models.length) throw new ConnectorError("no_models");
      return models;
    });
  }
  chat(opts: RequestOptions) {
    return this.turn(opts, false);
  }
  run(opts: RequestOptions) {
    return this.turn(opts, true);
  }
  private turn(opts: RequestOptions, agent: boolean) {
    return this.execute(
      opts.signal,
      opts.timeoutMs ?? 120_000,
      async (signal) => {
        if (this.#limit) throw new ConnectorError("limit");
        if (
          looksLikeCredential(opts.text) ||
          looksLikeCredential(opts.instructions ?? "")
        )
          throw new ConnectorError("sensitive_input");
        const input: Item[] = [
          ...(agent ? [] : this.#history),
          { role: "user", content: opts.text },
        ];
        const tools = agent
          ? [...this.#tools].map(([name, t]) => {
              const { $schema, ...parameters } = z.toJSONSchema(t.schema, {
                target: "draft-7",
              });
              return {
                type: "function",
                name,
                description: t.description,
                parameters,
                strict: true,
              };
            })
          : [];
        if (looksLikeCredential(JSON.stringify(tools)))
          throw new ConnectorError("sensitive_input");
        const seen = new Set<string>();
        let toolBytes = 0;
        for (let round = 1; round <= 4; round++) {
          const response = await this.request("responses", signal, {
            model: opts.model,
            instructions: opts.instructions ?? "Reply in the user's language.",
            input,
            store: false,
            stream: true,
            include: ["reasoning.encrypted_content"],
            ...(tools.length
              ? {
                  tools: [
                    {
                      type: "namespace",
                      name: "local",
                      description: "Functions provided by this application",
                      tools,
                    },
                  ],
                }
              : {}),
          });
          const { text, output } = await receive(response, signal, opts.onText);
          signal.throwIfAborted();
          if (output.some((i) => i.status === "incomplete"))
            throw new ConnectorError("incomplete");
          if (
            output.some(
              (i) =>
                i.type !== "function_call" && String(i.type).endsWith("_call"),
            )
          )
            throw new ConnectorError("unknown_tool");
          const calls = output.filter((i) => i.type === "function_call");
          input.push(...output.filter(replayable));
          if (!calls.length) {
            const answer = textOf(output) || text;
            if (!agent) {
              if (!answer) throw new ConnectorError("incomplete");
              if (!textOf(output))
                input.push({ role: "assistant", content: answer });
              this.#history = input;
            }
            return answer;
          }
          if (round === 4 || seen.size + calls.length > 16)
            throw new ConnectorError("budget");
          // Validate the entire batch before giving any handler a chance to run.
          const batch = calls.map((raw) => {
            const call = callSchema.safeParse(raw);
            if (!agent || !call.success)
              throw new ConnectorError("unknown_tool");
            const { name, call_id, arguments: encoded } = call.data;
            if (seen.has(call_id)) throw new ConnectorError("duplicate");
            seen.add(call_id);
            const tool = this.#tools.get(name);
            if (!tool) throw new ConnectorError("unknown_tool");
            let parsed: unknown;
            try {
              parsed = JSON.parse(encoded);
            } catch {
              throw new ConnectorError("arguments");
            }
            const args = tool.schema.safeParse(parsed);
            if (!args.success) throw new ConnectorError("arguments");
            return { name, call_id, tool, args: args.data };
          });
          for (const { name, call_id, tool, args } of batch) {
            signal.throwIfAborted();
            opts.onTool?.({ name, callId: call_id, round, phase: "start" });
            const value = await withCancellation(
              () => tool.handle(args, { round, signal }),
              signal,
            );
            signal.throwIfAborted();
            let output: string | undefined;
            try {
              output = JSON.stringify(value);
            } catch {
              throw new ConnectorError("tool_output");
            }
            if (output === undefined) throw new ConnectorError("tool_output");
            toolBytes += Buffer.byteLength(output);
            if (toolBytes > 1024 * 1024) throw new ConnectorError("budget");
            if (looksLikeCredential(output))
              throw new ConnectorError("sensitive_input");
            input.push({
              type: "function_call_output",
              call_id,
              output,
            });
            opts.onTool?.({ name, callId: call_id, round, phase: "end" });
          }
        }
        throw new ConnectorError("budget");
      },
    );
  }
}

// A handler may be asynchronous. Give it the signal and bound the wait even if
// the handler is slow to observe cancellation.
async function withCancellation(invoke: () => unknown, signal: AbortSignal) {
  signal.throwIfAborted();
  let abort: () => void;
  const stopped = new Promise<never>((_, reject) => {
    abort = () => reject(signal.reason);
    signal.addEventListener("abort", abort, { once: true });
  });
  try {
    return await Promise.race([invoke(), stopped]);
  } finally {
    signal.removeEventListener("abort", abort!);
  }
}
