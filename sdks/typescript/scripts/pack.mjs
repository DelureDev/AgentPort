import { cp, mkdir, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const binaries = args.indexOf('--binaries') >= 0 ? args[args.indexOf('--binaries') + 1] : undefined;
const output = args.indexOf('--output') >= 0 ? args[args.indexOf('--output') + 1] : undefined;
if (!binaries || !output || !process.env.npm_execpath) throw new Error('Use npm run pack:native -- --binaries ABSOLUTE_DIRECTORY --output DIRECTORY');
const files = ['win-x64/agentport-core.exe', 'osx-arm64/agentport-core', 'linux-x64/agentport-core', 'linux-arm64/agentport-core'];
for (const file of files) {
  const entry = await stat(join(resolve(binaries), file));
  if (!entry.isFile() || entry.size === 0) throw new Error(`Missing or empty core: ${file}`);
}
const build = spawnSync(process.execPath, [join(root, 'node_modules/typescript/bin/tsc'), '-p', join(root, 'tsconfig.json')], { cwd: root, stdio: 'inherit' });
if (build.status !== 0) process.exit(1);
await mkdir(join(root, '.validation'), { recursive: true });
const staging = await mkdtemp(join(root, '.validation', 'pack-'));
try {
  for (const file of ['dist', 'README.md', 'LICENSE']) await cp(join(root, file), join(staging, file), { recursive: true });
  const manifest = JSON.parse(await readFile(join(root, 'package.json'), 'utf8'));
  const notices = join(resolve(binaries), 'THIRD_PARTY_NOTICES.md');
  try {
    await writeFile(join(staging, 'THIRD_PARTY_NOTICES.md'), await readFile(notices));
    manifest.files.push('THIRD_PARTY_NOTICES.md');
  } catch (error) { if (error.code !== 'ENOENT') throw error; }
  delete manifest.devDependencies;
  delete manifest.scripts;
  await writeFile(join(staging, 'package.json'), JSON.stringify(manifest, null, 2) + '\n');
  for (const file of files) {
    await mkdir(dirname(join(staging, 'native', file)), { recursive: true });
    await writeFile(join(staging, 'native', file), await readFile(join(resolve(binaries), file)), { mode: 0o755 });
  }
  await mkdir(resolve(output), { recursive: true });
  const packed = spawnSync(process.execPath, [process.env.npm_execpath, 'pack', '--ignore-scripts', '--pack-destination', resolve(output), '--json'], { cwd: staging, stdio: 'inherit' });
  if (packed.status !== 0) process.exitCode = 1;
} finally { await rm(staging, { recursive: true, force: true }); }
