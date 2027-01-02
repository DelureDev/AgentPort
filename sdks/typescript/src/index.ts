import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { chmodSync, statSync, openSync, readSync, closeSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const LIMIT = 8 * 1024 * 1024;
export type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
export type JsonObject = { [key: string]: Json };
export interface Session { state: 'connected' | 'signed-out' | 'signed-in-no-plan' | 'reauth-required'; email?: string; warning?: string }
export interface Model { slug: string; display_name: string; capabilities?: {text?: boolean; vision?: boolean; webSearch?: boolean; tools?: boolean}; reasoningEfforts?: string[]; defaultReasoningEffort?: string; contextWindowTokens?: number }
export interface Approval { requestId: number; callId?: string; agent?: string; server: string; name: string; arguments: JsonObject; provider: string }
export type ApprovalHandler = (request: Approval) => boolean | Promise<boolean>;
export interface ToolInfo { annotations?: { readOnlyHint?: boolean; destructiveHint?: boolean; idempotentHint?: boolean }; name: string; server: string; tool: string; description: string; parameters: JsonObject; permission: 'ask' | 'allow' | 'deny' }
export interface Config { parallelTools?: string[]; operationKeys?: Record<string, string>; provider?: 'chatgpt'; memory?: boolean; mcpServers?: Record<string, { command: string; args?: string[] } | { url: string; tokenEnv?: string }>; permissions?: Record<string, 'ask' | 'allow' | 'deny'> }
export interface ConversationOptions { maxTokens?: number; contextWindowTokens?: number; autoCompact?: boolean; memoryKeys?: string[]; model?: string; reasoningEffort?: string; instructions?: string; signal?: AbortSignal; onText?: (delta: string) => void; timeoutMs?: number; modelTimeoutMs?: number }
export interface TeamBudget { maxModelCalls?: number; maxToolCalls?: number; maxToolRounds?: number; maxTokens?: number; maxContextBytes?: number; maxToolResultBytes?: number }
export interface TeamAgent { name: string; instructions: string; model?: string; reasoningEffort?: string; tools?: string[]; budget?: TeamBudget }
export interface AgentTeam { stages: TeamAgent[][]; maxDepth?: number; maxRepeatedCalls?: number }
export interface RunOptions extends ConversationOptions { team?: AgentTeam; maxStagnantRounds?: number; maxToolRounds?: number; maxToolCalls?: number; maxContextBytes?: number; maxToolResultBytes?: number; persist?: boolean; compact?: boolean; toolIdentity?: string }
export type ResumeOptions = Omit<RunOptions, 'memoryKeys' | 'model' | 'reasoningEffort' | 'instructions' | 'persist' | 'team'>;
export interface RunEvent extends JsonObject { requestId: number; runId: string; seq: number; type: string }
export type EventHandler = (event: RunEvent) => void | Promise<void>;
export interface UsageCounts { requests: number; reportedRequests: number; inputTokens: number; outputTokens: number; cachedInputTokens: number | null; totalTokens: number }
export interface UsageReport { byModel?: (UsageCounts & {model: string})[]; model: string | null; runId: string | null; totals: UsageCounts; coordinator: UsageCounts; specialists?: (UsageCounts & {callId: string; name?: string; model?: string; stage?: number})[]; segment: UsageCounts; maxTokens: number | null; remainingTokens: number | null; context: {estimatedInputTokens: number | null; windowTokens: number | null; percent: number | null; source: 'catalog' | 'override' | 'unknown'}; compactions: number; warnings: string[] }
export type Activity = { status: 'idle' } | { status: 'busy' | 'cancelling'; requestId: number };
export type WebSearchMode = 'off' | 'auto' | 'required';
export type SearchSource = { url: string; title?: string };
export type SearchCitation = SearchSource & { startIndex: number; endIndex: number };
export interface OperationResult extends JsonObject { text: string; status: string; model: string; requestId: number; sources: SearchSource[]; citations: SearchCitation[]; searchCalls: {id: string; status: string; action: 'search' | 'open_page' | 'find_in_page'}[]; searchPerformed: boolean; warnings: string[] }
export interface AgentSession extends JsonObject { sessionId: string; name: string; status: string; revision: number; persist: boolean; allowedTools: string[] }
export interface InspectImageOptions { image: Uint8Array; text: string; detail?: 'auto' | 'low' | 'high'; model?: string; timeoutMs?: number; maxTokens?: number; contextWindowTokens?: number; signal?: AbortSignal; onText?: (delta: string) => void }
export type SearchWebOptions = Omit<InspectImageOptions, 'image' | 'detail' | 'text'> & { webSearch?: WebSearchMode };
export interface CreateAgentSessionOptions { model?: string; instructions?: string; reasoningEffort?: string; persist?: boolean; allowedTools?: string[]; summary?: string }
export type UpdateAgentSessionOptions = Pick<CreateAgentSessionOptions, 'instructions' | 'summary' | 'allowedTools'> & {name?: string};
export type AgentTurnOptions = Pick<RunOptions, 'timeoutMs' | 'modelTimeoutMs' | 'maxTokens' | 'contextWindowTokens' | 'autoCompact' | 'maxToolRounds' | 'maxToolCalls' | 'maxContextBytes' | 'maxToolResultBytes' | 'maxStagnantRounds' | 'compact' | 'toolIdentity' | 'signal' | 'onText'>;
export type SendAgentTurnOptions = AgentTurnOptions & { observations?: string[]; webSearch?: WebSearchMode };
type ToolHandler = (arguments_: JsonObject) => Json | Promise<Json>;
type Tool = { schema: JsonObject; handler: ToolHandler };
type Pending = { active: boolean; cancelled: boolean; eventsEnabled: boolean; events?: Promise<void>; approval?: ApprovalHandler; resolve: (value: any) => void; reject: (error: Error) => void; onText?: (delta: string) => void; tools?: Map<string, Tool> };
export class AgentPortError extends Error {
  constructor(public readonly code: string, public readonly data: JsonObject = {}) { super(code); this.name = 'AgentPortError'; }
}
function corePath(): string {
  const rid = `${process.platform === 'win32' ? 'win' : process.platform === 'darwin' ? 'osx' : 'linux'}-${process.arch}`;
  if (!['win-x64', 'osx-arm64', 'linux-x64', 'linux-arm64'].includes(rid) || !['win32', 'darwin', 'linux'].includes(process.platform)) throw new AgentPortError('unsupported_platform');
  const path = fileURLToPath(new URL(`../native/${rid}/agentport-core${process.platform === 'win32' ? '.exe' : ''}`, import.meta.url));
  if (process.platform !== 'win32') {
    const mode = statSync(path).mode;
    if (!(mode & 0o111)) chmodSync(path, mode | 0o100);
  }
  return path;
}
/** Local AgentPort client. Call close() when finished. */
export class AgentPort {
  private child?: ChildProcessWithoutNullStreams;
  private initialization?: Promise<void>;
  private readonly pending = new Map<number, Pending>();
  private readonly tools = new Map<string, Tool>();
  private approval?: ApprovalHandler;
  private eventHandler?: EventHandler;
  onEvent(handler: EventHandler): this { this.eventHandler = handler; return this; }
  onApproval(handler: ApprovalHandler): this { this.approval = handler; return this; }
  private nextId = 0;
  private closed = false;
  private reasoningEffortSupported = false;
  private capabilities: Record<string, boolean> = {};
  private closePromise?: Promise<void>;
  private readonly profile: string;
  constructor(private readonly appName: string, options: { profile?: string } = {}) { this.profile = options.profile ?? 'default'; }
  private start(): Promise<void> {
    if (this.closed) return Promise.reject(new AgentPortError('client_closed'));
    return this.initialization ??= (async () => {
      try {
        this.child = spawn(corePath(), [], { stdio: 'pipe', windowsHide: true });
        let chunks: Buffer[] = []; let size = 0;
        this.child.stderr.resume();
        this.child.on('error', () => this.fail());
        this.child.on('close', () => this.fail());
        this.child.stdin.on('error', () => this.fail());
        this.child.stdout.on('error', () => this.fail());
        this.child.stderr.on('error', () => this.fail());
        this.child.stdout.on('data', (data: Buffer) => {
          try {
            let start = 0;
            while (start < data.length) {
              const end = data.indexOf(10, start);
              const part = data.subarray(start, end === -1 ? data.length : end);
              size += part.length;
              if (size + 1 > LIMIT) throw new Error();
              chunks.push(part);
              if (end === -1) break;
              const line = Buffer.concat(chunks, size); chunks = []; size = 0;
              this.frame(JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(line)));
              start = end + 1;
            }
          } catch { this.fail(); }
        });
        const result = await this.request('initialize', { protocol: 1, agentEvents: true, appName: this.appName, profile: this.profile }, {}, false);
        this.capabilities = result?.capabilities ?? {};
        this.reasoningEffortSupported = result?.capabilities?.reasoningEffort === true;
        if (result?.protocol !== 1) throw new AgentPortError('protocol_error');
      } catch (error) {
        this.fail();
        if (error instanceof AgentPortError) throw error;
        throw new AgentPortError('core_unavailable');
      }
    })();
  }
  private fail(): void {
    this.closed = true;
    for (const entry of this.pending.values()) { entry.active = false; entry.cancelled = true; entry.reject(new AgentPortError('core_unavailable')); }
    this.pending.clear();
    this.child?.kill('SIGKILL');
  }
  private send(frame: JsonObject): void {
    if (this.closed) throw new AgentPortError('client_closed');
    const line = JSON.stringify(frame) + '\n';
    if (Buffer.byteLength(line) > LIMIT) throw new AgentPortError('message_too_large');
    this.child!.stdin.write(line, 'utf8');
  }
  private frame(frame: any): void {
    if (!frame || typeof frame !== 'object' || frame.jsonrpc !== '2.0') throw new Error();
    if (frame.method === 'event') {
      const entry = this.pending.get(frame.params?.requestId);
      const handler = entry?.active && entry.eventsEnabled ? this.eventHandler : undefined;
      // Each request drains its own callbacks. A callback can await another
      // request, including a resume authorized from a terminal event.
      if (entry && handler) entry.events = (entry.events ?? Promise.resolve()).then(async () => {
        if (entry.cancelled || this.closed) return;
        try { await handler(frame.params); } catch { /* isolate user callbacks */ }
      });
    } else if (frame.method === 'text') {
      if (!Number.isSafeInteger(frame.params?.requestId) || typeof frame.params?.delta !== 'string') throw new Error();
      const entry = this.pending.get(frame.params.requestId);
      const callback = entry?.active ? entry.onText : undefined;
      if (callback) { try { callback(frame.params.delta); } catch { /* User callback errors never terminate RPC. */ } }
    } else if (frame.method === 'approve' && typeof frame.id === 'string') {
      if (this.pending.get(frame.params?.requestId)?.active) void this.approve(frame);
    } else if (frame.method === 'tool' && typeof frame.id === 'string') {
      if (this.pending.get(frame.params?.requestId)?.active) void this.tool(frame);
    } else if (Number.isSafeInteger(frame.id)) {
      const pending = this.pending.get(frame.id);
      if (!pending?.active) return;
      pending.active = false;
      if (frame.error) void (pending.events ?? Promise.resolve()).then(() => pending.reject(new AgentPortError(typeof frame.error.data?.code === 'string' ? frame.error.data.code : 'core_error', frame.error.data ?? {})));
      else if (Object.hasOwn(frame, 'result')) void (pending.events ?? Promise.resolve()).then(() => pending.resolve(frame.result));
      else throw new Error();
    } else throw new Error();
  }
  private async approve(frame: any): Promise<void> {
    let allowed = false;
    const p = frame.params;
    const entry = this.pending.get(p?.requestId);
    try {
      if (entry?.active && entry.approval && Number.isSafeInteger(p.requestId) && ['server', 'name', 'provider'].every(k => typeof p[k] === 'string') && p.arguments && typeof p.arguments === 'object' && !Array.isArray(p.arguments)) {
        allowed = await entry.approval(structuredClone(p)) === true && entry.active && this.pending.get(p.requestId) === entry;
      }
    } catch { }
    if (!this.pending.get(p?.requestId)?.active) return;
    try { this.send({ jsonrpc: '2.0', id: frame.id, result: allowed }); } catch { }
  }
  private async tool(frame: any): Promise<void> {
    const response: JsonObject = { jsonrpc: '2.0', id: frame.id };
    try {
      const params = frame.params;
      const entry = this.pending.get(params.requestId);
      if (!entry?.active) return;
      const tool = entry.tools?.get(params.name);
      if (!tool || !params.arguments || typeof params.arguments !== 'object' || Array.isArray(params.arguments)) throw new Error();
      response.result = await tool.handler(params.arguments);
      if (!entry.active) return;
      // Reject undefined, cycles, BigInts, non-finite numbers and oversized results.
      const serialized = JSON.stringify(response, (_key, value) => {
        if (value === undefined || typeof value === 'bigint' || typeof value === 'number' && !Number.isFinite(value)) throw new Error();
        return value;
      });
      if (Buffer.byteLength(serialized) + 1 > LIMIT) throw new Error();
    } catch { delete response.result; response.error = { code: -32000, message: 'tool_failed' }; }
    if (!this.pending.get(frame.params?.requestId)?.active) return;
    try { this.send(response); } catch { /* Closing cancels outstanding callbacks. */ }
  }
  private async request(method: string, params: JsonObject = {}, options: ConversationOptions = {}, initialize = true, runTools?: Map<string, Tool>): Promise<any> {
    const approval = ['run', 'resumeRun', 'sendAgentTurn', 'resumeAgentTurn', 'callTool'].includes(method) ? this.approval : undefined;
    if (options.timeoutMs !== undefined && !['chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'].includes(method)) options = { ...options, signal: options.signal ? AbortSignal.any([options.signal, AbortSignal.timeout(options.timeoutMs)]) : AbortSignal.timeout(options.timeoutMs) };
    options.signal?.throwIfAborted();
    if (initialize) {
      // Caller cancellation must not cancel shared initialization for other callers.
      await this.abortable(this.start(), options.signal);
    }
    options.signal?.throwIfAborted();
    if (method === 'getActivity' && this.capabilities.activity !== true) throw new AgentPortError('unsupported_activity');
    const feature = method === 'inspectImage' ? 'vision' : method === 'searchWeb' ? 'webSearch' : /Agent(Session|Sessions|Turn)$/.test(method) ? 'agentSessions' : undefined;
    if (feature && this.capabilities[feature] !== true) throw new AgentPortError({vision: 'unsupported_vision', webSearch: 'unsupported_web_search', agentSessions: 'unsupported_agent_sessions'}[feature]!);
    if (method === 'createAgentSession' && params.reasoningEffort !== undefined) {
      if (typeof params.reasoningEffort !== 'string') throw new AgentPortError('invalid_params');
      if (!this.reasoningEffortSupported || params.reasoningEffort === 'persistent' || params.reasoningEffort === 'ultra' && this.capabilities.ultra !== true) throw new AgentPortError('unsupported_reasoning_effort');
    }
    if (params.webSearch !== undefined && params.webSearch !== 'off' && this.capabilities.webSearch !== true) throw new AgentPortError('unsupported_web_search');
    if (method === 'run' && 'team' in params && this.capabilities.agentTeams !== true) throw new AgentPortError('unsupported_agent_teams');
    if (method === 'run' && params.team && typeof params.team === 'object' && !Array.isArray(params.team) && this.capabilities.agentTeamControls !== true) {
      const team = params.team;
      if (['maxDepth', 'maxRepeatedCalls'].some(key => key in team) || Array.isArray(team.stages) && team.stages.some(stage => Array.isArray(stage) && stage.some(member => member && typeof member === 'object' && !Array.isArray(member) && ['tools', 'budget'].some(key => key in member)))) throw new AgentPortError('unsupported_team_controls');
    }
    if ((method === 'chat' || method === 'run') && params.reasoningEffort !== undefined) {
      if (typeof params.reasoningEffort !== 'string' || typeof params.model !== 'string') throw new AgentPortError('invalid_params');
      if (!this.reasoningEffortSupported || params.reasoningEffort === 'persistent' || params.reasoningEffort === 'ultra' && this.capabilities.ultra !== true) throw new AgentPortError('unsupported_reasoning_effort');
    }
    if (['chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'].includes(method)) {
      for (const [key, low, high] of [['maxTokens', 1, 1000000000], ['contextWindowTokens', 256, 100000000], ['timeoutMs', 1, 86400000], ['modelTimeoutMs', 1, 86400000], ['maxToolRounds', 1, 512], ['maxToolCalls', 1, 512], ['maxStagnantRounds', 0, 512]] as const) {
        const value = params[key];
        if (value !== undefined && (typeof value !== 'number' || !Number.isInteger(value) || value < low || value > high)) throw new AgentPortError('invalid_params');
      }
      if (this.capabilities.longRuns !== true && (params.modelTimeoutMs !== undefined || params.maxStagnantRounds !== undefined || Number(params.timeoutMs ?? 0) > 600000 || Number(params.maxToolRounds ?? 0) > 20 || Number(params.maxToolCalls ?? 0) > 64)) throw new AgentPortError('unsupported');
    }
    if (['chat', 'run', 'resumeRun', 'inspectImage', 'searchWeb', 'sendAgentTurn', 'resumeAgentTurn'].includes(method)) {
      if (params.autoCompact !== undefined && typeof params.autoCompact !== 'boolean') throw new AgentPortError('invalid_params');
      if (['maxTokens', 'contextWindowTokens', 'autoCompact'].some(k => params[k] !== undefined) && this.capabilities.tokenUsage !== true) throw new AgentPortError('unsupported_token_usage');
    }
    if (method === 'getUsage' && this.capabilities.tokenUsage !== true) throw new AgentPortError('unsupported_token_usage');
    if (['saveChat', 'restoreChat', 'deleteChat', 'listChats'].includes(method)) {
      if (method !== 'listChats' && (typeof params.chatId !== 'string' || !/^[A-Za-z0-9_-]{1,64}(?![\s\S])/.test(params.chatId))) throw new AgentPortError('invalid_params');
      if (this.capabilities.chatStorage !== true) throw new AgentPortError('unsupported_chat_storage');
    }
    const id = ++this.nextId;
    let abort: (() => void) | undefined;
    try {
      return await new Promise((resolve, reject) => {
        const entry: Pending = { resolve, reject, active: true, cancelled: false, eventsEnabled: ['run','resumeRun','sendAgentTurn','resumeAgentTurn','inspectImage','searchWeb'].includes(method), approval, onText: options.onText, tools: runTools };
        this.pending.set(id, entry);
        abort = () => {
          entry.active = false; entry.cancelled = true;
          try { this.send({ jsonrpc: '2.0', method: 'cancel', params: { id } }); } catch { }
          this.pending.delete(id);
          reject(options.signal!.reason ?? new DOMException('Aborted', 'AbortError'));
        };
        options.signal?.addEventListener('abort', abort, { once: true });
        this.send({ jsonrpc: '2.0', id, method, params });
      });
    } finally { this.pending.delete(id); if (abort) options.signal?.removeEventListener('abort', abort); }
  }
  private abortable<T>(task: Promise<T>, signal?: AbortSignal): Promise<T> {
    if (!signal) return task;
    return new Promise((resolve, reject) => {
      const abort = () => reject(signal.reason ?? new DOMException('Aborted', 'AbortError'));
      signal.addEventListener('abort', abort, { once: true });
      task.then(resolve, reject).finally(() => signal.removeEventListener('abort', abort));
      if (signal.aborted) abort();
    });
  }
  configure(config: Config): Promise<{ provider: string; tools: ToolInfo[] }> { return this.request('configure', config as JsonObject); }
  async configureFile(path: string): Promise<{ provider: string; tools: ToolInfo[] }> {
    const fd = openSync(path, 'r');
    try {
      const buffer = Buffer.alloc(LIMIT + 1); let size = 0; let count;
      while (size < buffer.length && (count = readSync(fd, buffer, size, buffer.length - size, null))) size += count;
      if (size > LIMIT) throw new AgentPortError('message_too_large');
      let config;
      try { config = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(buffer.subarray(0, size))); }
      catch { throw new AgentPortError('invalid_params'); }
      if (!config || typeof config !== 'object' || Array.isArray(config)) throw new AgentPortError('invalid_params');
      return this.configure(config);
    } finally { closeSync(fd); }
  }
  /** Snapshot of this Core's activity, independent of host callback completion. */
  getActivity(options: { signal?: AbortSignal } = {}): Promise<Activity> { return this.request('getActivity', {}, options); }
  listTools(): Promise<ToolInfo[]> { return this.request('listTools'); }
  callTool(name: string, arguments_: JsonObject, options: ConversationOptions = {}): Promise<Json> { return this.request('callTool', { name, arguments: arguments_ }, options); }
  async remember(key: string, value: string): Promise<void> { await this.request('remember', { key, value }); }
  recall(key: string): Promise<string | null> { return this.request('recall', { key }); }
  async forget(key: string): Promise<void> { await this.request('forget', { key }); }
  getSession(): Promise<Session> { return this.request('getSession'); }
  signIn(options: { signal?: AbortSignal } = {}): Promise<Session> { return this.request('signIn', {}, options); }
  signOut(): Promise<Session> { return this.request('signOut'); }
  listModels(): Promise<Model[]> { return this.request('listModels'); }
  getUsage(): Promise<UsageReport | null> { return this.request('getUsage'); }
  saveChat(chatId: string): Promise<null> { return this.request('saveChat', { chatId }); }
  restoreChat(chatId: string): Promise<null> { return this.request('restoreChat', { chatId }); }
  deleteChat(chatId: string): Promise<null> { return this.request('deleteChat', { chatId }); }
  listChats(): Promise<{chatId: string; updatedAtMs: number; turns: number}[]> { return this.request('listChats'); }
  private newOptions(options: object, allowed: readonly string[]): JsonObject {
    if (!options || typeof options !== 'object' || Array.isArray(options) || Object.keys(options).some(key => !allowed.includes(key))) throw new AgentPortError('invalid_params');
    const params: JsonObject = {};
    for (const [key, value] of Object.entries(options)) if (value !== undefined && key !== 'signal' && key !== 'onText') params[key] = structuredClone(value) as Json;
    return params;
  }
  inspectImage(options: InspectImageOptions): Promise<OperationResult> {
    const { image, ...rest } = options;
    if (!(image instanceof Uint8Array) || image.byteLength === 0 || image.byteLength > 2 * 1024 * 1024) return Promise.reject(new AgentPortError('invalid_params'));
    const bytes = Buffer.from(image);
    const mimeType = bytes.subarray(0, 8).equals(Buffer.from([137,80,78,71,13,10,26,10])) ? 'image/png' : bytes[0] === 255 && bytes[1] === 216 && bytes[2] === 255 ? 'image/jpeg' : undefined;
    if (!mimeType || options.detail !== undefined && !['auto', 'low', 'high'].includes(options.detail)) return Promise.reject(new AgentPortError('invalid_params'));
    const params = this.newOptions(rest, ['text', 'detail', 'model', 'timeoutMs', 'maxTokens', 'contextWindowTokens', 'signal', 'onText']);
    return this.request('inspectImage', {...params, image: bytes.toString('base64'), mimeType}, options);
  }
  searchWeb(text: string, options: SearchWebOptions = {}): Promise<OperationResult> {
    const params = this.newOptions(options, ['webSearch', 'model', 'timeoutMs', 'maxTokens', 'contextWindowTokens', 'signal', 'onText']);
    if (options.webSearch !== undefined && !['off', 'auto', 'required'].includes(options.webSearch)) return Promise.reject(new AgentPortError('invalid_params'));
    return this.request('searchWeb', {text, webSearch: 'required', ...params}, options);
  }
  createAgentSession(name: string, options: CreateAgentSessionOptions = {}): Promise<AgentSession> {
    return this.request('createAgentSession', {name, persist: false, allowedTools: [], ...this.newOptions(options, ['model', 'instructions', 'reasoningEffort', 'persist', 'allowedTools', 'summary'])});
  }
  listAgentSessions(): Promise<AgentSession[]> { return this.request('listAgentSessions'); }
  getAgentSession(sessionId: string): Promise<AgentSession> { return this.request('getAgentSession', {sessionId}); }
  openAgentSession(sessionId: string): Promise<AgentSession> { return this.request('openAgentSession', {sessionId}); }
  closeAgentSession(sessionId: string): Promise<AgentSession> { return this.request('closeAgentSession', {sessionId}); }
  deleteAgentSession(sessionId: string): Promise<Json> { return this.request('deleteAgentSession', {sessionId}); }
  updateAgentSession(sessionId: string, expectedRevision: number, options: UpdateAgentSessionOptions): Promise<AgentSession> {
    return this.request('updateAgentSession', {sessionId, expectedRevision, ...this.newOptions(options, ['instructions', 'summary', 'allowedTools', 'name'])});
  }
  private agentTurn(method: string, sessionId: string, turnId: string, base: JsonObject, options: SendAgentTurnOptions): Promise<OperationResult> {
    const allowed = ['timeoutMs', 'modelTimeoutMs', 'maxTokens', 'contextWindowTokens', 'autoCompact', 'maxToolRounds', 'maxToolCalls', 'maxContextBytes', 'maxToolResultBytes', 'maxStagnantRounds', 'compact', 'toolIdentity', 'signal', 'onText'];
    if (method === 'sendAgentTurn') allowed.push('observations', 'webSearch');
    const params = this.newOptions(options, allowed);
    if (params.webSearch !== undefined && !['off', 'auto', 'required'].includes(params.webSearch as string)) throw new AgentPortError('invalid_params');
    const snapshot = new Map(this.tools);
    return this.request(method, {sessionId, turnId, ...base, ...params, tools: [...snapshot.values()].map(tool => structuredClone(tool.schema))}, options, true, snapshot);
  }
  sendAgentTurn(sessionId: string, turnId: string, expectedRevision: number, text: string, options: SendAgentTurnOptions = {}): Promise<OperationResult> { return this.agentTurn('sendAgentTurn', sessionId, turnId, {expectedRevision, text, webSearch: 'off'}, options); }
  resumeAgentTurn(sessionId: string, turnId: string, options: AgentTurnOptions = {}): Promise<OperationResult> { return this.agentTurn('resumeAgentTurn', sessionId, turnId, {}, options); }
  cancelAgentTurn(sessionId: string, turnId: string): Promise<JsonObject> { return this.request('cancelAgentTurn', {sessionId, turnId}); }
  pauseAgentTurn(sessionId: string, turnId: string): Promise<JsonObject> { return this.request('pauseAgentTurn', {sessionId, turnId}); }
  getAgentTurn(sessionId: string, turnId: string): Promise<JsonObject> { return this.request('getAgentTurn', {sessionId, turnId}); }
  resolveAgentTurn(sessionId: string, turnId: string, callId: string, result: Json): Promise<JsonObject> { return this.request('resolveAgentTurn', {sessionId, turnId, callId, result}); }
  async clear(): Promise<void> { await this.request('clear'); }
  async resumeAfterLimit(): Promise<void> { await this.request('resumeAfterLimit'); }
  registerTool(name: string, description: string, parameters: JsonObject, handler: ToolHandler): this {
    if (!parameters || typeof parameters !== 'object' || Array.isArray(parameters)) throw new TypeError('parameters must be a JSON Schema object');
    this.tools.set(name, { schema: { name, description, parameters: structuredClone(parameters) }, handler });
    return this;
  }
  chat(text: string, options: ConversationOptions = {}): Promise<string> { return this.conversation('chat', text, options); }
  run(text: string, options: RunOptions = {}): Promise<string> { return this.conversation('run', text, options); }
  private conversation(method: string, text: string, options: RunOptions): Promise<string> {
    if (method !== 'run' && 'team' in options) return Promise.reject(new AgentPortError('invalid_params'));
    const params: JsonObject = { text };
    if ('team' in options) params.team = options.team as unknown as Json;
    if (options.memoryKeys !== undefined) params.memoryKeys = [...options.memoryKeys];
    if (options.reasoningEffort !== undefined) params.reasoningEffort = options.reasoningEffort;
    if (options.model !== undefined) params.model = options.model;
    if (options.instructions !== undefined) params.instructions = options.instructions;
    if (options.timeoutMs !== undefined) params.timeoutMs = options.timeoutMs;
    for (const key of ['maxTokens', 'contextWindowTokens', 'autoCompact', 'modelTimeoutMs', 'maxStagnantRounds', 'maxToolRounds', 'maxToolCalls', 'maxContextBytes', 'maxToolResultBytes', 'persist', 'compact', 'toolIdentity'] as const) if (options[key] !== undefined) params[key] = options[key]!;
    const runTools = method === 'run' ? new Map(this.tools) : undefined;
    if (runTools) params.tools = [...runTools.values()].map(tool => tool.schema);
    return this.request(method, params, options, true, runTools);
  }
  pause(runId: string): Promise<Json> { return this.request('pauseRun', { runId }); }
  cancel(runId: string): Promise<Json> { return this.request('cancelRun', { runId }); }
  getRun(runId: string): Promise<JsonObject> { return this.request('getRun', { runId }); }
  listRuns(): Promise<JsonObject[]> { return this.request('listRuns'); }
  deleteRun(runId: string): Promise<Json> { return this.request('deleteRun', { runId }); }
  resolveRun(runId: string, callId: string, result: Json): Promise<Json> { return this.request('resolveRun', { runId, callId, result }); }
  resume(runId: string, options: ResumeOptions = {}): Promise<string> {
    if ('model' in options || 'reasoningEffort' in options || 'team' in options) return Promise.reject(new AgentPortError('invalid_params'));
    const params: JsonObject = { runId };
    for (const key of ['maxTokens', 'contextWindowTokens', 'autoCompact', 'modelTimeoutMs', 'maxStagnantRounds', 'maxToolRounds', 'maxToolCalls', 'maxContextBytes', 'maxToolResultBytes', 'timeoutMs', 'compact', 'toolIdentity'] as const) if (options[key] !== undefined) params[key] = options[key]!;
    const snapshot = new Map(this.tools);
    params.tools = [...snapshot.values()].map(tool => tool.schema);
    return this.request('resumeRun', params, options, true, snapshot);
  }
  close(): Promise<void> {
    return this.closePromise ??= (async () => {
      const child = this.child;
      let exited: Promise<void> | undefined;
      if (child?.pid && child.exitCode === null && child.signalCode === null) exited = new Promise(resolve => child.once('close', () => resolve()));
      this.closed = true;
      if (exited && child) {
        const timeout = setTimeout(() => child.kill('SIGKILL'), 2000);
        child.stdin.end();
        try { await exited; } finally { clearTimeout(timeout); }
      }
      this.fail();
    })();
  }
}
