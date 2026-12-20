import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFile, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const args = process.argv.slice(2);
const simulate = args.length === 1 && args[0] === "--simulate";
assert.ok(!args.length || simulate, "Only --simulate is supported");
assert.ok(simulate || !process.env.CI, "Live sign-in is disabled in CI");
assert.equal(process.platform, "win32", "This release check requires Windows");
const { version } = JSON.parse(await readFile("package.json", "utf8"));
const name = "agentport-connector-" + version + ".tgz";
const bytes = await readFile(name);
const hash = createHash("sha256").update(bytes).digest("hex");
assert.ok(
  (await readFile("SHA256SUMS", "utf8")).trim() === hash + "  " + name,
  "Archive checksum mismatch",
);
console.info(
  simulate ? "Synthetic" : "Owner-operated",
  "release check",
  hash,
  process.version,
  process.platform,
);
const fixture = createRequire(
  new URL("../tests/electron/package.json", import.meta.url),
);
const electron = fixture("electron");
const npm = process.env.npm_execpath;
assert.ok(npm, "Use npm run verify:live");
const dir = await mkdtemp(join(tmpdir(), "agentport-release-"));
try {
  const env = { ...process.env };
  delete env.NODE_PATH;
  delete env.NODE_OPTIONS;
  delete env.ELECTRON_RUN_AS_NODE;
  await writeFile(
    join(dir, "package.json"),
    JSON.stringify({ name: "release-check", private: true }),
  );
  await writeFile(join(dir, name), bytes);
  execFileSync(
    process.execPath,
    [
      npm,
      "install",
      "--prefer-offline",
      "--ignore-scripts",
      "--no-audit",
      "--no-fund",
      "--no-save",
      join(dir, name),
    ],
    { cwd: dir, env, windowsHide: true, timeout: 90000, stdio: "inherit" },
  );
  const host = join(dir, "host.cjs");
  await copyFile("scripts/check-host.cjs", host);
  if (simulate)
    await fixture("esbuild").build({
      entryPoints: ["tests/release-fixture.ts"],
      outfile: join(dir, "fixture.cjs"),
      platform: "node",
      target: "node24",
      bundle: true,
      format: "cjs",
    });
  // Reopen the same disposable OS-protected profile in each new process.
  for (const stage of ["connect", "exercise", "confirm"]) {
    execFileSync(electron, [host, stage, simulate ? "synthetic" : "owner"], {
      cwd: dir,
      env: { ...env, APPDATA: dir },
      // On Windows a hidden process also hides its first native consent dialog.
      windowsHide: simulate,
      stdio: "inherit",
      ...(simulate ? { timeout: 45000 } : {}),
    });
    console.info("PASS", stage);
  }
} catch {
  console.error(
    "Release check incomplete." +
      (simulate
        ? ""
        : " If a connection was granted, disconnect AgentPort Release Check in ChatGPT settings and review usage."),
  );
  process.exitCode = 1;
} finally {
  await rm(dir, {
    recursive: true,
    force: true,
    maxRetries: 6,
    retryDelay: 300,
  });
}
