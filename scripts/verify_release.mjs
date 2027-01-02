// Use this file and the public key from a trusted checkout. No network or artifact execution.
import { createHash, createPublicKey, verify } from 'node:crypto';
import { lstatSync, readFileSync, readdirSync, realpathSync } from 'node:fs';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const version = JSON.parse(readFileSync(join(root, 'sdks/typescript/package.json'), 'utf8')).version;
const hosts = { 'win-x64': 'win_amd64', 'osx-arm64': 'macosx_11_0_arm64',
  'linux-x64': 'manylinux_2_35_x86_64', 'linux-arm64': 'manylinux_2_35_aarch64' };
const rids = Object.keys(hosts);
export function wheelVersion(version) {
  requireValid(typeof version === 'string' &&
    /^(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)(?:-rc\.[1-9][0-9]*)?$/.test(version),
    'Unexpected release version');
  return version.replace('-rc.', 'rc');
}
const expectedFiles = version => ['SHA256SUMS', 'THIRD_PARTY_NOTICES.md', ...rids.flatMap(rid => [
  `agentport-${wheelVersion(version)}-py3-none-${hosts[rid]}.whl`, `agentport-connector-${version}-${rid}.tgz`,
  `AgentPort.${rid}.${version}.nupkg`,
])];
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const sameNames = (a, b) => JSON.stringify([...a].sort()) === JSON.stringify([...b].sort());
function requireValid(value, message) { if (!value) throw new Error(message); }
function ordinary(path) {
  requireValid(lstatSync(path).isFile(), `Expected a regular file: ${basename(path)}`);
  return readFileSync(path);
}

export function authenticate(bytes, signature, publicKey, expectedVersion = version) {
  const key = createPublicKey(publicKey);
  requireValid(key.asymmetricKeyType === 'ec' && key.asymmetricKeyDetails.namedCurve === 'prime256v1' &&
    verify('sha256', bytes, key, signature), 'Invalid release signature');
  const data = JSON.parse(bytes.toString('utf8'));
  requireValid(data.schema === 1 && data.project === 'AgentPort' && data.version === expectedVersion &&
    typeof data.source === 'string' && /^[a-f0-9]{40}$/.test(data.source), 'Unexpected project, schema, version or source commit');
  for (const [map, names] of [[data.files, expectedFiles(expectedVersion)], [data.cores, rids]]) {
    requireValid(map && sameNames(Object.keys(map), names) &&
      Object.values(map).every(s => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s)),
      'Unexpected release inventory');
  }
  return data;
}

export function check(data, out, args) {
  const expected = expectedFiles(data.version);
  const packages = join(out, 'packages');
  function match(path, digest) {
    requireValid(digest && sha(ordinary(path)) === digest, `Unrecognized or changed file: ${basename(path)}`);
  }
  if (args.length === 2 && args[0] === '--file') {
    match(args[1], data.files[basename(args[1])]);
  } else if (args.length === 3 && args[0] === '--core' && rids.includes(args[1])) {
    match(args[2], data.cores[args[1]]);
  } else {
    requireValid(args.length === 0 || (args.length === 1 && args[0] === '--packages'),
      'Usage: node scripts/verify_release.mjs [--packages | --file PATH | --core RID PATH]');
    requireValid(sameNames(readdirSync(packages), expected), 'Incomplete or unexpected package set');
    for (const name of expected) match(join(packages, name), data.files[name]);
    if (args.length === 0) {
      for (const rid of rids) match(join(out, 'cores', rid,
        rid === 'win-x64' ? 'agentport-core.exe' : 'agentport-core'), data.cores[rid]);
    }
  }
}

if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    const args = process.argv.slice(2);
    let out = join(root, 'out');
    if (args[0] === '--out') {
      requireValid(args.length >= 2 && args[1].length > 0, 'Expected a release directory');
      out = args[1];
      args.splice(0, 2);
    }
    const data = authenticate(ordinary(join(out, 'proofs/agentport-release.json')),
      ordinary(join(out, 'proofs/agentport-release.sig')), ordinary(join(root, 'keys/agentport-v1.pub')));
    check(data, out, args);
    console.log(`PASS AgentPort ${version} signed manifest, source ${data.source}, ${args[0] || 'packages and cores'} verified`);
  } catch (error) {
    console.error('STOP', error.message);
    process.exitCode = 1;
  }
}
