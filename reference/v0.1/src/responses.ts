import { createParser } from "eventsource-parser";
import { z } from "zod";

const errors = {
  sensitive_input: "Remove credentials or sign-in links before submitting.",
  busy: "An operation is already in progress.",
  timeout: "The request timed out.",
  cancelled: "The request was cancelled.",
  interrupted: "The response stream ended unexpectedly.",
  incomplete: "The model did not complete its response.",
  unauthorized: "Access denied. Confirm the account and sign in again.",
  forbidden: "Access is restricted for this account, region or workspace.",
  limit: "The app or plan usage limit was reached. Review usage in ChatGPT.",
  temporary: "The service is temporarily unavailable.",
  unsupported: "The selected model does not support the requested capability.",
  invalid: "The service rejected the request.",
  unknown_tool: "The model requested an unregistered or invalid tool.",
  arguments: "Tool arguments did not match the schema.",
  duplicate: "Duplicate tool name or call ID.",
  budget: "The request exceeded a tool, response size or round limit.",
  no_models: "No models are available. Check the plan permissions.",
  tool_output: "The tool did not return a JSON-serializable result.",
} as const;
export class ConnectorError extends Error {
  constructor(
    public readonly code: keyof typeof errors,
    public readonly status?: number,
    public readonly serviceCode?: string,
  ) {
    super(errors[code]);
  }
}

export function serviceError(status: number, data: unknown) {
  const inner = z.object({ error: z.unknown().optional() }).safeParse(data);
  const detail = z
    .object({
      code: z.string().optional(),
      param: z.string().nullable().optional(),
      type: z.string().optional(),
    })
    .safeParse(inner.data?.error ?? data).data;
  const code = detail?.code ?? detail?.type ?? "";
  const kind =
    status === 429 ||
    /usage_limit_exceeded|insufficient_quota|rate_limit_exceeded/.test(code)
      ? "limit"
      : status === 401 ||
          /invalid_user$|invalid_token|token_expired|token_revoked|unauthorized/.test(
            code,
          )
        ? "unauthorized"
        : status === 403 ||
            /not_eligible|not_authorized|access_denied|permission_denied|route_not_supported/.test(
              code,
            )
          ? "forbidden"
          : /unsupported|tool_not_supported/.test(code) ||
              detail?.param?.startsWith("tools")
            ? "unsupported"
            : status >= 500 ||
                status === 408 ||
                /unavailable|server_error|timeout/.test(code)
              ? "temporary"
              : "invalid";
  return new ConnectorError(
    kind,
    status,
    /^[a-z0-9_]{1,90}$/.test(code) ? code : undefined,
  );
}

export type Item = Record<string, unknown>;
const eventSchema = z.object({
  type: z.string(),
  delta: z.unknown().optional(),
  response: z
    .object({
      output: z.array(z.record(z.string(), z.unknown())).optional(),
      status: z.string().optional(),
      error: z.unknown().optional(),
    })
    .optional(),
});

export async function receive(
  response: Response,
  signal: AbortSignal,
  onText?: (text: string) => void,
) {
  const fail = () => new ConnectorError("interrupted");
  if (!response.body) throw fail();
  let text = "";
  let receivedBytes = 0;
  let output: Item[] | undefined;
  const parser = createParser({
    maxBufferSize: 8 * 1024 * 1024,
    onError(e) {
      if (e.type === "max-buffer-size-exceeded") throw fail();
    },
    onEvent(event) {
      if (output || event.data === "[DONE]") return;
      let raw: unknown;
      try {
        raw = JSON.parse(event.data);
      } catch {
        throw fail();
      }
      const result = eventSchema.safeParse(raw);
      if (!result.success) throw fail();
      const { type, delta, response: r } = result.data;
      switch (type) {
        case "response.output_text.delta":
        case "response.refusal.delta":
          if (typeof delta !== "string") throw fail();
          text += delta;
          onText?.(delta);
          break;
        case "response.failed":
        case "error":
          throw serviceError(response.status, r?.error ?? raw);
        case "response.incomplete":
        case "response.cancelled":
          throw new ConnectorError("incomplete");
        case "response.completed":
          if (!r || (r.status && r.status !== "completed"))
            throw new ConnectorError("incomplete");
          if (r.error) throw serviceError(response.status, r.error);
          output = r.output ?? [];
          break;
      }
    },
  });
  // Only terminal output is authoritative. Never run argument deltas or output_item.done.
  const reader = response.body.getReader();
  const cancel = () => {
    void reader.cancel().catch(() => {});
  };
  signal.addEventListener("abort", cancel, { once: true });
  const decoder = new TextDecoder("utf-8", { fatal: true });
  try {
    while (!output) {
      signal.throwIfAborted();
      const chunk = await reader.read();
      if (chunk.done) throw fail();
      receivedBytes += chunk.value.byteLength;
      if (receivedBytes > 8 * 1024 * 1024) throw new ConnectorError("budget");
      parser.feed(decoder.decode(chunk.value, { stream: true }));
    }
  } catch (e) {
    if (e instanceof ConnectorError) throw e;
    throw fail();
  } finally {
    signal.removeEventListener("abort", cancel);
    cancel();
    reader.releaseLock();
  }
  return { output: output as Item[], text };
}
