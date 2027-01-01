/** Strict app host. Importing this module performs no operations. */
import {AgentPort, AgentPortError, type CreateAgentSessionOptions, type SendAgentTurnOptions} from '@agentport/connector';

export const APP = 'AgentPortTypedCatalog';
const TOOL_IDENTITY = 'synthetic-catalog-v1';
type ObjectValue = Record<string, unknown>;
function object(value: unknown): ObjectValue {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) throw Error('Expected object');
  return value as ObjectValue;
}
function identifier(value: unknown): string {
  if (typeof value !== 'string' || !/^[A-Za-z0-9._-]{1,128}$/.test(value)) throw Error('Invalid identifier');
  return value;
}
function revision(value: unknown): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0) throw Error('Invalid revision');
  return value;
}
interface Session {sessionId: string; revision: number}
function session(value: unknown): Session {
  const row = object(value);
  return {sessionId: identifier(row.sessionId), revision: revision(row.revision)};
}
export interface Receipt {sessionId: string; turnId: string; revision: number; text: string}
function receipt(value: unknown): Receipt {
  const row = object(value);
  if (row.status !== 'completed' || typeof row.text !== 'string') throw Error('Turn needs explicit recovery');
  return {sessionId: identifier(row.sessionId), turnId: identifier(row.turnId), revision: revision(row.revision), text: row.text};
}
function same(actual: Receipt, expected: Receipt): void {
  if (actual.sessionId !== expected.sessionId || actual.turnId !== expected.turnId || actual.revision !== expected.revision || actual.text !== expected.text) throw Error('Receipt mismatch');
}
/** An application checkpoint, not a signature or proof of a tool side effect. Keep private. */
export interface Checkpoint {app: string; profile: string; sessionId: string; receipts: Receipt[]; pendingTurnId?: string}
function checkpoint(value: unknown, profile: string): Checkpoint {
  const row = object(value);
  if (row.app !== APP || row.profile !== profile || !Array.isArray(row.receipts)) throw Error('Checkpoint owner mismatch');
  const sessionId = identifier(row.sessionId);
  const receipts = row.receipts.map(value => receipt({...object(value), status: 'completed'}));
  if (receipts.some(r => r.sessionId !== sessionId) || new Set(receipts.map(r => r.turnId)).size !== receipts.length || receipts.some((r,i) => i > 0 && r.revision <= receipts[i-1].revision)) throw Error('Invalid receipt sequence');
  return {app: APP, profile, sessionId, receipts, ...(row.pendingTurnId === undefined ? {} : {pendingTurnId: identifier(row.pendingTurnId)})};
}
/** SDK results deliberately cross an unknown boundary and are checked before use. */
export interface SessionClient {
  createAgentSession(name: string, options: CreateAgentSessionOptions): Promise<unknown>;
  getAgentSession(sessionId: string): Promise<unknown>;
  openAgentSession(sessionId: string): Promise<unknown>;
  getAgentTurn(sessionId: string, turnId: string): Promise<unknown>;
  sendAgentTurn(sessionId: string, turnId: string, expectedRevision: number, text: string, options: SendAgentTurnOptions): Promise<unknown>;
}
export interface ToolClient {
  configure(...args: Parameters<AgentPort['configure']>): Promise<unknown>;
  registerTool(...args: Parameters<AgentPort['registerTool']>): unknown;
  onApproval(...args: Parameters<AgentPort['onApproval']>): unknown;
}
/** Await this before creating/running a session: a callback alone does not require approval. */
export async function installReadTool(client: ToolClient): Promise<void> {
  await client.configure({permissions: {'local.read_catalog': 'ask'}});
  client.registerTool('read_catalog', 'Read fixed synthetic catalog stock', {type: 'object', properties: {}, additionalProperties: false}, () => ({pencils: 17, pens: 9}));
  client.onApproval(p => p.name === 'local.read_catalog' && Object.keys(p.arguments).length === 0);
}

/** Supply an authenticated client and an atomic durable save callback only after user consent. */
export class CatalogHost {
  private state?: Checkpoint;
  private busy = false;
  private ready = false;
  private async exclusively<T>(action: () => Promise<T>): Promise<T> {
    if (this.busy) throw Error('Host operation already in progress');
    this.busy = true;
    try {return await action();} finally {this.busy = false;}
  }
  constructor(private readonly client: SessionClient, private readonly profile: string,
              private readonly save: (state: Checkpoint) => Promise<void>) {}
  private async persist(): Promise<void> { await this.save(structuredClone(this.state!)); }
  start(model: string): Promise<void> {return this.exclusively(() => this.startOnce(model));}
  private async startOnce(model: string): Promise<void> {
    if (this.state) throw Error('Host already started');
    const created = session(await this.client.createAgentSession('Catalog comparison', {model, persist: true, allowedTools: ['local.read_catalog']}));
    this.state = {app: APP, profile: this.profile, sessionId: created.sessionId, receipts: []};
    await this.persist();
    this.ready = true;
  }
  reopen(saved: unknown): Promise<void> {return this.exclusively(() => this.reopenOnce(saved));}
  private async reopenOnce(saved: unknown): Promise<void> {
    if (this.state) throw Error('Host already started');
    const stored = checkpoint(saved, this.profile);
    const current = session(await this.client.openAgentSession(stored.sessionId));
    if (current.sessionId !== stored.sessionId) throw Error('Session mismatch');
    for (const known of stored.receipts) {
      same(receipt(await this.client.getAgentTurn(stored.sessionId, known.turnId)), known);
      if (current.revision < known.revision) throw Error('Session revision regressed');
    }
    this.state = stored;
    if (stored.pendingTurnId) {
      // Inspect once, then stop. The application decides reconciliation/resume.
      await this.client.getAgentTurn(stored.sessionId, stored.pendingTurnId);
      throw Error('Pending turn requires explicit reconciliation; never resubmit');
    }
    this.ready = true;
  }
  compare(turnId: string, text: string, observations: string[] = []): Promise<Receipt> {
    return this.exclusively(() => this.compareOnce(turnId, text, observations));
  }
  private async compareOnce(turnId: string, text: string, observations: string[]): Promise<Receipt> {
    if (!this.ready || !this.state || this.state.pendingTurnId) throw Error('Host unavailable or recovery required');
    identifier(turnId);
    if (this.state.receipts.some(r => r.turnId === turnId)) throw Error('Turn ID already used');
    const before = session(await this.client.getAgentSession(this.state.sessionId));
    if (before.sessionId !== this.state.sessionId) throw Error('Session mismatch');
    this.state.pendingTurnId = turnId;
    await this.persist(); // Durable reservation before any potentially paid operation.
    const result = receipt(await this.client.sendAgentTurn(before.sessionId, turnId, before.revision, text,
      {observations, webSearch: 'off', toolIdentity: TOOL_IDENTITY, maxTokens: 12000, maxToolCalls: 8, maxToolRounds: 4}));
    if (result.sessionId !== before.sessionId || result.turnId !== turnId || result.revision <= before.revision) throw Error('Unexpected turn binding');
    same(receipt(await this.client.getAgentTurn(before.sessionId, turnId)), result);
    const committed = structuredClone(this.state);
    committed.receipts.push(result);
    delete committed.pendingTurnId;
    await this.save(structuredClone(committed));
    this.state = committed; // A failed save keeps the old pending marker latched.
    return structuredClone(result);
  }
}

// Offline native-free fixture. The second host represents an app process restart.
class Fixture implements SessionClient {
  revision = 0;
  sends = 0;
  turns = new Map<string, unknown>();
  async createAgentSession(_name: string, options: CreateAgentSessionOptions): Promise<unknown> {
    check(options.persist === true && options.allowedTools?.join() === 'local.read_catalog');
    return this.getAgentSession('fixture-session');
  }
  async getAgentSession(sessionId: string): Promise<unknown> {return {sessionId, revision: this.revision};}
  async openAgentSession(sessionId: string): Promise<unknown> {return this.getAgentSession(sessionId);}
  async getAgentTurn(_sessionId: string, turnId: string): Promise<unknown> {
    if (!this.turns.has(turnId)) throw Error('Unknown turn');
    return structuredClone(this.turns.get(turnId));
  }
  async sendAgentTurn(sessionId: string, turnId: string, expected: number, _text: string, options: SendAgentTurnOptions): Promise<unknown> {
    check(expected === this.revision && options.webSearch === 'off' && options.toolIdentity === TOOL_IDENTITY);
    this.sends++;
    const result = {sessionId, turnId, revision: ++this.revision, status: 'completed', text: this.sends === 1 ? '17 pencils; 9 pens.' : 'Pencils exceed pens by 8.'};
    this.turns.set(turnId, result);
    return result;
  }
}
function check(condition: boolean): void {if (!condition) throw Error('Offline assertion failed');}
async function rejects(action: () => unknown | Promise<unknown>): Promise<void> {
  try {await action();} catch {return;}
  throw Error('Expected rejection');
}
export async function runOfflineDemo(): Promise<void> {
  let disk: unknown;
  const fixture = new Fixture();
  const save = async (value: Checkpoint): Promise<void> => {disk = structuredClone(value);};
  const first = new CatalogHost(fixture, 'synthetic', save);
  await first.start('fixture');
  const initial = await first.compare('stock-1', 'Read the catalog stock.', ['Explicit synthetic observation: both items selected.']);
  check(initial.text === '17 pencils; 9 pens.');
  const restarted = new CatalogHost(fixture, 'synthetic', save);
  await restarted.reopen(disk); // Reopen verifies the archived first-turn receipt.
  const comparison = await restarted.compare('compare-2', 'Compare the two quantities from the previous turn.');
  check(comparison.text === 'Pencils exceed pens by 8.' && fixture.sends === 2);
  await rejects(() => restarted.compare('stock-1', 'Do not replay'));
  await rejects(() => new CatalogHost(fixture, 'other-profile', save).reopen(disk));
  const tampered = structuredClone(object(disk));
  const rows = tampered.receipts as Receipt[];
  rows[0].text = 'Changed receipt';
  await rejects(() => new CatalogHost(fixture, 'synthetic', save).reopen(tampered));
  const pending = {...object(disk), pendingTurnId: 'compare-2'};
  await rejects(() => new CatalogHost(fixture, 'synthetic', save).reopen(pending));
  for (const bad of [null, [], {sessionId: 'bad space', revision: 0}, {sessionId: 'valid', revision: -1}]) await rejects(() => session(bad));
  const unknownTurn = {...object(disk), pendingTurnId: 'not-submitted'};
  await rejects(() => new CatalogHost(fixture, 'synthetic', save).reopen(unknownTurn));
  check(fixture.sends === 2); // All inspection/refusal cases make zero extra submissions.
  const failedStore = new Fixture();
  let writes = 0;
  const blocked = new CatalogHost(failedStore, 'synthetic', async () => {if (++writes === 3) throw Error('Disk full fixture');});
  await blocked.start('fixture');
  await rejects(() => blocked.compare('saved-before-send', 'Read stock'));
  await rejects(() => blocked.compare('must-not-send', 'Retry forbidden'));
  check(failedStore.sends === 1);
  const concurrentFixture = new Fixture();
  const concurrent = new CatalogHost(concurrentFixture, 'synthetic', async () => {});
  await concurrent.start('fixture');
  const inFlight = concurrent.compare('one-at-a-time', 'Read stock');
  await rejects(() => concurrent.compare('racing-turn', 'Must refuse'));
  await inFlight;
  check(concurrentFixture.sends === 1);
  const actions: string[] = [];
  let approval: Parameters<AgentPort['onApproval']>[0] | undefined;
  let tool: Parameters<AgentPort['registerTool']>[3] | undefined;
  let releaseConfiguration!: () => void;
  const configured = new Promise<void>(resolve => {releaseConfiguration = resolve;});
  const tools: ToolClient = {
    async configure(config) {
      check(JSON.stringify(config) === JSON.stringify({permissions: {'local.read_catalog': 'ask'}}));
      actions.push('configure');
      await configured;
    },
    registerTool(name, _description, schema, handler) {
      check(name === 'read_catalog' && schema.additionalProperties === false);
      actions.push('register'); tool = handler;
    },
    onApproval(handler) {actions.push('approval'); approval = handler;}
  };
  const installing = installReadTool(tools);
  check(actions.join() === 'configure' && !approval && !tool);
  releaseConfiguration();
  await installing;
  check(actions.join() === 'configure,register,approval');
  if (!approval || !tool) throw Error('Tool installation incomplete');
  const request = {requestId: 1, server: 'local', name: 'local.read_catalog', arguments: {}, provider: 'chatgpt'};
  check(await approval(request) === true);
  check(await approval({...request, name: 'local.delete_catalog'}) === false);
  check(await approval({...request, arguments: {item: 'pencil'}}) === false);
  check(JSON.stringify(await tool({})) === JSON.stringify({pencils: 17, pens: 9}));
  let registeredAfterFailure = false;
  await rejects(() => installReadTool({
    async configure() {throw Error('Synthetic configure failure');},
    registerTool() {registeredAfterFailure = true;},
    onApproval() {registeredAfterFailure = true;}
  }));
  check(!registeredAfterFailure);
  const sdk = new AgentPort(APP);
  try {
    new CatalogHost(sdk, 'synthetic', save); // Compile-check actual SDK structural compatibility.
    // Never configure the real SDK in offline mode: configure would start Core.
    const installer: (client: ToolClient) => Promise<void> = installReadTool;
    void installer; // Structural compatibility is checked by the SDK assignment below.
    const actualToolClient: ToolClient = sdk;
    void actualToolClient;
    try {await sdk.inspectImage({image: new Uint8Array([71,73,70]), text: 'Invalid fixture'}); throw Error('Expected image guard');}
    catch (error: unknown) {check(error instanceof AgentPortError && error.code === 'invalid_params');}
  } finally {await sdk.close();}
  console.log('PASS typed catalog: two turns, verified reopen receipts, malformed results and replay/pending refusals; offline fixture only.');
}
