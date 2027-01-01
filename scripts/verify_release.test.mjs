import test from 'node:test';
import assert from 'node:assert/strict';
import { createHash, generateKeyPairSync, sign } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { authenticate, check, wheelVersion } from './verify_release.mjs';

const version = JSON.parse(readFileSync(new URL('../sdks/typescript/package.json', import.meta.url))).version;
const { publicKey, privateKey } = generateKeyPairSync('ec', { namedCurve: 'prime256v1' });
const pem = publicKey.export({ type: 'spki', format: 'pem' });
const hash = value => createHash('sha256').update(value).digest('hex');
const cores = { 'win-x64': 'win_amd64', 'osx-arm64': 'macosx_11_0_arm64',
  'linux-x64': 'manylinux_2_35_x86_64', 'linux-arm64': 'manylinux_2_35_aarch64' };
const files = ['SHA256SUMS', 'THIRD_PARTY_NOTICES.md'];
for (const [rid, target] of Object.entries(cores)) {
  files.push(`agentport-${version.replace('-rc.', 'rc')}-py3-none-${target}.whl`, `AgentPort.${rid}.${version}.nupkg`,
    `agentport-connector-${version}-${rid}.tgz`);
}
const inventory = names => Object.fromEntries(names.map(name => [name, hash(name)]));
const record = { version, source: 'a'.repeat(40), schema: 1, project: 'AgentPort',
  files: inventory(files), cores: inventory(Object.keys(cores)) };
const bytes = Buffer.from(JSON.stringify(record));
const signature = sign('sha256', bytes, privateKey);

test('rejects altered manifest, invalid signature and wrong key', () => {
  assert.deepEqual(authenticate(bytes, signature, pem), record);
  assert.throws(() => authenticate(bytes, signature, pem, '0.0.0'), /version/);
  const wrong = generateKeyPairSync('ec', { namedCurve: 'prime256v1' }).publicKey.export({ type: 'spki', format: 'pem' });
  assert.throws(() => authenticate(bytes, signature, wrong), /signature/);
  assert.throws(() => authenticate(Buffer.concat([bytes, Buffer.from(' ')]), signature, pem), /signature/);
  assert.throws(() => authenticate(bytes, signature.subarray(1), pem), /signature/);
});

test('rejects even signed records with the wrong project, version, inventory or path', () => {
  for (const change of [{ project: 'Other' }, { version: '0.0.0' }, { cores: {} },
    { files: { ...record.files, '../other': hash('other') } }]) {
    const bad = Buffer.from(JSON.stringify({ ...record, ...change }));
    assert.throws(() => authenticate(bad, sign('sha256', bad, privateKey), pem), /Unexpected/);
  }
});

test('checks every file, standalone SDKs and extracted native cores without executing them', t => {
  const out = mkdtempSync(join(tmpdir(), 'agentport-check-'));
  t.after(() => rmSync(out, { recursive: true, force: true }));
  mkdirSync(join(out, 'packages'));
  for (const name of files) writeFileSync(join(out, 'packages', name), name);
  for (const rid of Object.keys(cores)) {
    const dir = join(out, 'cores', rid);
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, rid === 'win-x64' ? 'agentport-core.exe' : 'agentport-core'), rid);
  }
  check(record, out, []);
  check(record, out, ['--packages']);
  const path = join(out, 'packages', files[4]);
  check(record, out, ['--file', path]);
  const binary = join(out, 'cores/win-x64/agentport-core.exe');
  check(record, out, ['--core', 'win-x64', binary]);
  assert.throws(() => check(record, out, ['--core', 'linux-x64', binary]), /changed file/);
  writeFileSync(binary, 'changed');
  assert.throws(() => check(record, out, []), /changed file/);
  writeFileSync(path, 'changed');
  assert.throws(() => check(record, out, ['--file', path]), /changed file/);
  assert.throws(() => check(record, out, ['--packages']), /changed file/);
  writeFileSync(join(out, 'packages/extra'), '');
  assert.throws(() => check(record, out, ['--packages']), /package set/);
});

test('stable and RC signatures use canonical Python wheel names only', () => {
  for (const bad of [null, 1, '1.0', '01.2.3', '1.2.3rc1', '1.2.3-rc.01', '1.2.3-rc.0',
    '1.2.3-rc.1\n', '1.2.3-alpha.1', '1.2.3+build', '1.2.٣']) {
    assert.throws(() => wheelVersion(bad), /version/);
  }
  for (const [semver, wheel] of [['0.8.1', '0.8.1'], ['1.0.0-rc.1', '1.0.0rc1'], ['1.2.3-rc.12', '1.2.3rc12']]) {
    const names = ['SHA256SUMS', 'THIRD_PARTY_NOTICES.md'];
    for (const [rid, host] of Object.entries(cores)) {
      names.push(`agentport-${wheel}-py3-none-${host}.whl`, `AgentPort.${rid}.${semver}.nupkg`,
        `agentport-connector-${semver}-${rid}.tgz`);
    }
    const proof = Buffer.from(JSON.stringify({ ...record, version: semver, files: inventory(names) }));
    assert.equal(authenticate(proof, sign('sha256', proof, privateKey), pem, semver).version, semver);
    const wrong = Buffer.from(JSON.stringify({ ...record, version: semver,
      files: inventory(names.map(name => name.replace(`agentport-${wheel}-py3`, 'agentport-1.0.0-rc.1-py3'))) }));
    assert.throws(() => authenticate(wrong, sign('sha256', wrong, privateKey), pem, semver), /inventory/);
  }
});
