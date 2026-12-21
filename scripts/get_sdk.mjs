// Run from a trusted checkout. Downloads are verified, never executed.
import { createHash } from 'node:crypto';
import { lstatSync, mkdirSync, readFileSync, writeFileSync, realpathSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { authenticate, check } from './verify_release.mjs';

const root = fileURLToPath(new URL('../', import.meta.url));
const source = '77b0db15949aa0ac1fbd602647d2306937451a19';
const manifestHash = '1db6df18a8f3531bd5aea036f721db86c22a15b24eeeb5b79a32d2a349c9681b';
// The public SDK and the build under review can have different versions.
const published = '0.4.0';
const base = `https://github.com/DelureDev/AgentPort/releases/download/v${published}/`;
const proofNames = ['agentport-release.json', 'agentport-release.sig'];
const sha = bytes => createHash('sha256').update(bytes).digest('hex');
const wheels = { 'win-x64': 'win_amd64', 'osx-arm64': 'macosx_11_0_arm64',
  'linux-x64': 'manylinux_2_35_x86_64', 'linux-arm64': 'manylinux_2_35_aarch64' };
function need(value, message) { if (!value) throw new Error(message); }
export function target(sdk, platform = process.platform, arch = process.arch) {
  need(['python', 'node', 'dotnet'].includes(sdk), 'Usage: node scripts/get_sdk.mjs python|node|dotnet');
  const rid = `${platform === 'win32' ? 'win' : platform === 'darwin' ? 'osx' : platform}-${arch}`;
  need(Object.hasOwn(wheels, rid), `Unsupported host: ${platform}/${arch}. Build from source.`);
  return sdk === 'python' ? `agentport-${published}-py3-none-${wheels[rid]}.whl`
    : sdk === 'node' ? `agentport-connector-${published}-${rid}.tgz` : `AgentPort.${rid}.${published}.nupkg`;
}
// Check every existing ancestor; never follow an output symlink or replace a file.
function safePath(path, directory = false) {
  const absolute = resolve(path);
  const parent = dirname(absolute);
  if (parent !== absolute) safePath(parent, true);
  let stat;
  try { stat = lstatSync(absolute); } catch (error) { if (error.code !== 'ENOENT') throw error; }
  if (stat) need(directory ? stat.isDirectory() : stat.isFile(), `Unsafe path: ${absolute}`);
  return stat;
}
function cached(path, limit) {
  const stat = safePath(path);
  if (!stat) return undefined;
  need(stat.size <= limit, `Oversized file: ${basename(path)}`);
  return readFileSync(path);
}
async function download(name, limit, fetcher) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 30_000);
  let reader;
  try {
    const response = await fetcher(base + name, { signal: controller.signal, credentials: 'omit', headers: { Accept: 'application/octet-stream' } });
    need(response.ok, `Release asset unavailable: ${name} (HTTP ${response.status})`);
    need(response.body, `Empty response: ${name}`);
    const length = response.headers.get('content-length');
    need(length === null || (/^\d+$/.test(length) && Number(length) <= limit), `Oversized response: ${name}`);
    reader = response.body.getReader();
    const chunks = []; let size = 0;
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      size += value.byteLength;
      need(size <= limit, `Oversized response: ${name}`);
      chunks.push(value);
    }
    return Buffer.concat(chunks);
  } finally { clearTimeout(timer); if (reader) await reader.cancel().catch(() => {}); }
}
export async function getSdk(sdk, { out = join(root, 'out'), platform = process.platform, arch = process.arch, fetcher = fetch } = {}) {
  const name = target(sdk, platform, arch);
  if (platform === 'linux' && process.platform === 'linux') {
    const glibc = process.report.getReport().header.glibcVersionRuntime;
    const [major, minor] = (glibc || '').split('.').map(Number);
    need(major > 2 || (major === 2 && minor >= 35), 'Linux packages require glibc 2.35 or newer. Build from source.');
  }
  const proofs = join(out, 'proofs'); const packages = join(out, 'packages');
  const paths = [...proofNames.map(n => join(proofs, n)), join(packages, 'SHA256SUMS'), join(packages, name)];
  const limits = [64 * 1024, 4096, 32 * 1024, 128 * 1024 * 1024];
  const existing = paths.map((p, i) => cached(p, limits[i]));
  const read = i => existing[i] ?? download(basename(paths[i]), limits[i], fetcher);
  const bytes = [await read(0)];
  need(sha(bytes[0]) === manifestHash, 'Unapproved release manifest');
  bytes.push(await read(1));
  const data = authenticate(bytes[0], bytes[1], readFileSync(join(root, 'keys/agentport-v1.pub')), published);
  need(data.source === source, 'Unapproved source commit');
  for (const i of [2, 3]) {
    const file = await read(i);
    need(sha(file) === data.files[basename(paths[i])], 'Package checksum mismatch');
    bytes.push(file);
  }
  for (const dir of [out, proofs, packages]) { safePath(dir, true); mkdirSync(dir, { recursive: true }); safePath(dir, true); }
  for (let i = 0; i < paths.length; i++) {
    safePath(paths[i]);
    if (!existing[i]) writeFileSync(paths[i], bytes[i], { flag: 'wx', mode: 0o600 });
  }
  for (const file of paths.slice(2)) check(data, out, ['--file', file]);
  // Use only fixed, relative paths so that shell metacharacters in a checkout never enter commands.
  const relative = `./out/packages/${name}`;
  const command = sdk === 'python' ? `python -m pip install --no-index --no-deps "${relative}"`
    : sdk === 'node' ? `npm install --ignore-scripts --offline --no-save --no-audit --no-fund --package-lock=false --prefix examples "${relative}"`
      : 'dotnet restore examples/FirstChat.csproj --source ./out/packages';
  return { path: paths[3], command };
}
if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  try {
    need(process.argv.length === 3, 'Usage: node scripts/get_sdk.mjs python|node|dotnet');
    const result = await getSdk(process.argv[2]);
    console.log(`Verified ${result.path}\nFor the example, run this from the checkout root (use a virtual environment for Python).\n${result.command}`);
  } catch (error) {
    console.error(`STOP: ${error.message}\nSource fallback: https://github.com/DelureDev/AgentPort/blob/${source}/docs/LOCAL-BUILD.md`);
    process.exitCode = 1;
  }
}
