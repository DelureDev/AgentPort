import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync, symlinkSync, existsSync, realpathSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { getSdk, target } from './get_sdk.mjs';
const fixtures = process.env.AGENTPORT_TEST_FIXTURES;
function temp(t) { const dir = mkdtempSync(join(realpathSync(tmpdir()), 'agentport-get-')); t.after(() => rmSync(dir, { recursive: true, force: true })); return join(dir, 'out'); }
const offline = async () => { throw new Error('offline'); };
test('supported targets and malformed inputs', () => {
  assert.equal(target('python', 'win32', 'x64'), 'agentport-0.7.0-py3-none-win_amd64.whl');
  assert.equal(target('node', 'darwin', 'arm64'), 'agentport-connector-0.7.0-osx-arm64.tgz');
  assert.equal(target('dotnet', 'linux', 'arm64'), 'AgentPort.linux-arm64.0.7.0.nupkg');
  for (const sdk of ['', '../node', 'NODE']) assert.throws(() => target(sdk));
  assert.throws(() => target('node', 'win32', 'arm64'));
});
test('missing release and network failure leave no files', async t => {
  const out = temp(t);
  await assert.rejects(getSdk('node', { out, fetcher: async () => new Response('', { status: 404 }) }), /unavailable/);
  await assert.rejects(getSdk('node', { out, fetcher: offline }), /offline/);
  assert.equal(existsSync(out), false);
});
test('unapproved manifest and oversized response fail closed', async t => {
  const out = temp(t);
  await assert.rejects(getSdk('node', { out, fetcher: async () => new Response('{}') }), /Unapproved/);
  await assert.rejects(getSdk('node', { out, fetcher: async () => new Response('x', { headers: { 'content-length': '99999999' } }) }), /Oversized/);
  await assert.rejects(getSdk('node', { out, fetcher: async () => new Response(new Uint8Array(65537)) }), /Oversized/);
  assert.equal(existsSync(out), false);
});
test('existing user files are preserved', async t => {
  const out = temp(t); mkdirSync(join(out, 'proofs'), { recursive: true });
  const path = join(out, 'proofs/agentport-release.json'); writeFileSync(path, 'user data');
  await assert.rejects(getSdk('node', { out, fetcher: offline }), /Unapproved/);
  assert.equal(readFileSync(path, 'utf8'), 'user data');
});
test('symlink output ancestor is rejected', async t => {
  const out = temp(t); const actual = temp(t); mkdirSync(actual);
  try { symlinkSync(actual, out, process.platform === 'win32' ? 'junction' : 'dir'); }
  catch (error) { if (error.code === 'EPERM') return t.skip('symlink privilege unavailable'); throw error; }
  await assert.rejects(getSdk('node', { out, fetcher: offline }), /Unsafe path/);
});
test('approved signed fixture download, offline cache, signature and package tampering', { skip: !fixtures && 'Set AGENTPORT_TEST_FIXTURES to a verified out directory' }, async t => {
  const name = target('node');
  const proofDir = n => n.startsWith('agentport-release.') ? 'proofs' : 'packages';
  const files = Object.fromEntries(['agentport-release.json', 'agentport-release.sig', 'SHA256SUMS', name].map(n => [n, readFileSync(join(fixtures, proofDir(n), n))]));
  const fetcher = async url => new Response(files[url.split('/').pop()]);
  const options = { out: temp(t), fetcher };
  const result = await getSdk('node', options);
  assert.match(result.command, /npm install --ignore-scripts/);
  assert.equal((await getSdk('node', { ...options, fetcher: offline })).path, result.path);
  writeFileSync(result.path, 'tampered');
  await assert.rejects(getSdk('node', options), /checksum/);
  assert.equal(readFileSync(result.path, 'utf8'), 'tampered');
  const badSignature = { ...files, 'agentport-release.sig': Buffer.from('bad') };
  await assert.rejects(getSdk('node', { ...options, out: temp(t), fetcher: async url => new Response(badSignature[url.split('/').pop()]) }), /signature/);
  const badChecksums = { ...files, SHA256SUMS: Buffer.from('bad') };
  await assert.rejects(getSdk('node', { ...options, out: temp(t), fetcher: async url => new Response(badChecksums[url.split('/').pop()]) }), /checksum/);
  const wrongTarget = { ...files, [name]: Buffer.from('wrong host package') };
  await assert.rejects(getSdk('node', { ...options, out: temp(t), fetcher: async url => new Response(wrongTarget[url.split('/').pop()]) }), /checksum/);
});
