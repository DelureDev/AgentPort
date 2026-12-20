import { execFileSync } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { build } from "esbuild";
import electron from "electron";
const dir = await mkdtemp(join(tmpdir(), "agentport-network-"));
try {
  const entry = join(dir, "network.cjs");
  await build({
    entryPoints: ["network.ts"],
    outfile: entry,
    bundle: true,
    platform: "node",
    target: "node24",
    format: "cjs",
    external: ["electron"],
  });
  const env = { ...process.env, APPDATA: dir, AGENTPORT_TEMP: dir };
  delete env.ELECTRON_RUN_AS_NODE;
  execFileSync(electron, [entry], {
    env,
    timeout: 30000,
    windowsHide: true,
    stdio: "inherit",
  });
} finally {
  await rm(dir, {
    recursive: true,
    force: true,
    maxRetries: 4,
    retryDelay: 200,
  });
}
