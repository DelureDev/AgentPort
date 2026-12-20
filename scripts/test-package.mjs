import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = process.cwd();
const env = { ...process.env };
delete env.NODE_PATH;
delete env.NODE_OPTIONS;
const node = (cwd, ...args) =>
  execFileSync(process.execPath, args, {
    cwd,
    env,
    encoding: "utf8",
    timeout: 90000,
  });
const dir = await mkdtemp(join(tmpdir(), "agentport-consumer-"));
try {
  const pkg = JSON.parse(await readFile("package.json", "utf8"));
  const npm = process.env.npm_execpath;
  assert.ok(npm, "Run this check through npm run test:package");
  const [tarball] = JSON.parse(
    node(
      root,
      npm,
      "pack",
      "--json",
      "--ignore-scripts",
      "--pack-destination",
      dir,
    ),
  );
  const expected = [
    "README.md",
    "LICENSE",
    "THIRD_PARTY_NOTICES.md",
    "GUIDE.md",
    "SECURITY.md",
    "FAQ.md",
    "package.json",
    ...["index", "auth", "storage", "electron", "responses"].flatMap((x) => [
      "dist/" + x + ".js",
      "dist/" + x + ".d.ts",
    ]),
  ];
  assert.deepEqual(tarball.files.map((f) => f.path).sort(), expected.sort());
  assert.equal(pkg.license, "MIT");
  assert.equal(pkg.private, true);
  const notices = (await readFile("THIRD_PARTY_NOTICES.md", "utf8")).replaceAll(
    "\r\n",
    "\n",
  );
  for (const [name, version] of Object.entries(pkg.dependencies)) {
    const dir = join(root, "node_modules", name);
    const info = JSON.parse(await readFile(join(dir, "package.json"), "utf8"));
    assert.equal(info.version, version);
    assert.equal(info.license, "MIT");
    const license = await readFile(join(dir, "LICENSE"), "utf8").catch(() =>
      readFile(join(dir, "LICENSE.md"), "utf8"),
    );
    assert.ok(
      notices.includes(
        "## " +
          name +
          " " +
          version +
          "\n\n```text\n" +
          license.replaceAll("\r\n", "\n").trim() +
          "\n```",
      ),
      "Update third-party notices for " + name,
    );
  }
  await writeFile(
    join(dir, "package.json"),
    JSON.stringify({ name: "consumer", private: true, type: "module" }),
  );
  node(
    dir,
    npm,
    "install",
    "--prefer-offline",
    "--ignore-scripts",
    "--no-audit",
    "--no-fund",
    "--no-save",
    join(dir, tarball.filename),
    "@types/node@" + pkg.devDependencies["@types/node"],
  );
  const example = `
import { Connector, profileStorage } from "@agentport/connector";
import { electronOptions } from "@agentport/connector/electron";
import { z } from "zod";
import assert from "node:assert/strict";
import { mkdir } from "node:fs/promises";
await mkdir("profile",{mode:0o700});
assert.equal(typeof electronOptions,"function");
const client = new Connector({
  appName:"Local fixture",
  storage:profileStorage("profile"),
  async openBrowser(){ throw Error("No live sign-in during package check"); }
});
client.registerTool("double","Double a number", z.strictObject({ value:z.number() }), ({ value })=>value*2);
assert.equal((await client.getSession()).state,"signed-out");
await assert.rejects(client.listModels(),{code:"reauth_required"});
await assert.rejects(import("@agentport/connector/" + "dist/auth.js"), {code:"ERR_PACKAGE_PATH_NOT_EXPORTED"});
`;
  await writeFile(join(dir, "consumer.ts"), example);
  const snippets = [];
  for (const file of expected.filter((name) => name.endsWith(".md"))) {
    const body = await readFile(
      join(dir, "node_modules/@agentport/connector", file),
      "utf8",
    );
    for (const match of body.matchAll(/\]\((?!https?:\/\/)([^)#]+)/g))
      assert.ok(
        expected.includes(match[1]),
        "Missing packaged link: " + match[1],
      );
    for (const match of body.matchAll(/```ts\r?\n([\s\S]*?)```/g)) {
      if (match[1].includes('from "electron"')) continue;
      const name = "doc-" + snippets.length + ".ts";
      await writeFile(join(dir, name), match[1]);
      snippets.push(name);
    }
  }
  assert.ok(snippets.length >= 5);
  node(
    dir,
    resolve(root, "node_modules/typescript/bin/tsc"),
    "--strict",
    "--target",
    "ES2023",
    "--module",
    "NodeNext",
    "--moduleResolution",
    "NodeNext",
    "--lib",
    "ES2023",
    "--types",
    "node",
    "consumer.ts",
    ...snippets,
  );
  node(dir, "consumer.js");
  if (process.argv.includes("--keep")) {
    const bytes = await readFile(join(dir, tarball.filename));
    const digest = createHash("sha256").update(bytes).digest("hex");
    await writeFile(tarball.filename, bytes);
    await writeFile("SHA256SUMS", digest + "  " + tarball.filename + "\n");
    console.log("Verified archive", tarball.filename, "SHA256", digest);
  }
  console.log(
    "Packed consumer PASS. Plain Node ESM, TypeScript NodeNext, optional Electron entry without Electron,",
    tarball.files.length,
    "allowlisted files.",
  );
} finally {
  await rm(dir, {
    recursive: true,
    force: true,
    maxRetries: 4,
    retryDelay: 200,
  });
}
