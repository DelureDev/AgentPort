// Offline authentication only. Never fetch, install or execute fixture content here.
import {authenticate, check} from '../verify_release.mjs';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const [root, ...names] = process.argv.slice(2);
// Immutable 0.8.1 test fixture. Never follow the moving public SDK pins.
const source = '49a9514bfa6878dcb513fa81bce990a8a2041a85';
const manifestHash = '866e42467fb917fc8066eb1071c20b1961b72e128e21bb54570a10227fd951a6';
const bytes = readFileSync(join(root, 'proofs/agentport-release.json'));
if (createHash('sha256').update(bytes).digest('hex') !== manifestHash) throw Error('Unapproved legacy manifest');
const manifest = authenticate(bytes, readFileSync(join(root, 'proofs/agentport-release.sig')), readFileSync(new URL('../../keys/agentport-v1.pub', import.meta.url)), '0.8.1');
if (manifest.source !== source) throw Error('Unapproved legacy source');
for (const name of ['SHA256SUMS', ...names]) check(manifest, root, ['--file', join(root, 'packages', name)]);
console.log(JSON.stringify(manifest));
