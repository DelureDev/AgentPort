// Offline authentication only. Never fetch, install or execute fixture content here.
import {authenticate, check} from '../verify_release.mjs';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {join} from 'node:path';
const [root, ...names] = process.argv.slice(2);
const pins = readFileSync(new URL('../get_sdk.mjs', import.meta.url), 'utf8');
const pin = name => {
  const match = pins.match(new RegExp(`const ${name} = '([a-z0-9.]+)'`));
  if (!match) throw Error('Missing trusted release pin');
  return match[1];
};
const bytes = readFileSync(join(root, 'proofs/agentport-release.json'));
if (pin('published') !== '0.8.1' || createHash('sha256').update(bytes).digest('hex') !== pin('manifestHash')) throw Error('Unapproved legacy manifest');
const manifest = authenticate(bytes, readFileSync(join(root, 'proofs/agentport-release.sig')), readFileSync(new URL('../../keys/agentport-v1.pub', import.meta.url)), '0.8.1');
if (manifest.source !== pin('source')) throw Error('Unapproved legacy source');
for (const name of ['SHA256SUMS', ...names]) check(manifest, root, ['--file', join(root, 'packages', name)]);
console.log(JSON.stringify(manifest));
