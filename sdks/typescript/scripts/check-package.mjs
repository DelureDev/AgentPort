import { stat } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
for (const path of ['dist/index.js', 'dist/index.d.ts', 'native/win-x64/agentport-core.exe', 'native/osx-arm64/agentport-core', 'native/linux-x64/agentport-core', 'native/linux-arm64/agentport-core']) {
  const entry = await stat(fileURLToPath(new URL('../' + path, import.meta.url))).catch(() => undefined);
  if (!entry?.isFile() || !entry.size) throw new Error('Incomplete package. Use npm run pack:native -- --binaries ABSOLUTE_DIRECTORY --output DIRECTORY');
}
