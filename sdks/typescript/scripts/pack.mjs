import { cp, mkdir, mkdtemp, readFile, rm, writeFile, rename } from 'node:fs/promises';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const option = name => args.indexOf(name) >= 0 ? args[args.indexOf(name) + 1] : undefined;
const binaries = option('--binaries'), output = option('--output'), rid = option('--rid'), notices = option('--notices');
const targets = { 'win-x64': ['win32', 'x64'], 'osx-arm64': ['darwin', 'arm64'], 'linux-x64': ['linux', 'x64'], 'linux-arm64': ['linux', 'arm64'] };
if (!binaries || !output || !notices || !Object.hasOwn(targets, rid) || !process.env.npm_execpath)
  throw new Error('Use npm run pack:native -- --binaries ABSOLUTE_DIRECTORY --notices FILE --rid RID --output DIRECTORY');
const file = `${rid}/agentport-core${rid === 'win-x64' ? '.exe' : ''}`;
const binary = await readFile(join(resolve(binaries), file));
// Validate the selected machine before creating any package.
const machine = rid === 'win-x64' ? binary.length >= 70 && binary.subarray(0, 2).equals(Buffer.from('MZ')) && binary.readUInt32LE(60) >= 64 && binary.subarray(binary.readUInt32LE(60), binary.readUInt32LE(60) + 6).equals(Buffer.from([80, 69, 0, 0, 100, 134]))
  : rid === 'osx-arm64' ? binary.subarray(0, 8).equals(Buffer.from([207, 250, 237, 254, 12, 0, 0, 1]))
  : binary.length >= 20 && binary.subarray(0, 6).equals(Buffer.from([127, 69, 76, 70, 2, 1])) && binary.readUInt16LE(18) === (rid === 'linux-arm64' ? 183 : 62);
if (!machine) throw new Error(`Wrong native machine for ${rid}`);
const build = spawnSync(process.execPath, [join(root, 'node_modules/typescript/bin/tsc'), '-p', join(root, 'tsconfig.json')], { cwd: root, stdio: 'inherit' });
if (build.status !== 0) process.exit(1);
await mkdir(join(root, '.validation'), { recursive: true });
const staging = await mkdtemp(join(root, '.validation', 'pack-'));
try {
  for (const file of ['dist', 'README.md', 'LICENSE']) await cp(join(root, file), join(staging, file), { recursive: true });
  const manifest = JSON.parse(await readFile(join(root, 'package.json'), 'utf8'));
  await writeFile(join(staging, 'THIRD_PARTY_NOTICES.md'), await readFile(resolve(notices)));
  manifest.files.push('THIRD_PARTY_NOTICES.md');
  manifest.os = [targets[rid][0]]; manifest.cpu = [targets[rid][1]];
  delete manifest.devDependencies;
  delete manifest.scripts;
  delete manifest.private;
  await writeFile(join(staging, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
  await mkdir(dirname(join(staging, 'native', file)), { recursive: true });
  await writeFile(join(staging, 'native', file), binary, { mode: 0o755 });
  await mkdir(resolve(output), { recursive: true });
  const packed = spawnSync(process.execPath, [process.env.npm_execpath, 'pack', '--ignore-scripts', '--pack-destination', resolve(output), '--json'], { cwd: staging, encoding: 'utf8' });
  if (packed.status !== 0) throw new Error(packed.stderr || 'npm pack failed');
  const [{ filename }] = JSON.parse(packed.stdout);
  const destination = join(resolve(output), `agentport-connector-${manifest.version}-${rid}.tgz`);
  await rename(join(resolve(output), filename), destination);
  console.log(destination);
} finally { await rm(staging, { recursive: true, force: true }); }
