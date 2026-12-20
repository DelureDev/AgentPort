import { randomUUID } from "node:crypto";
import { readFile, writeFile, rename, unlink } from "node:fs/promises";
import { join } from "node:path";
import { z } from "zod";
import type { AuthStorage, AuthRecord } from "./auth.js";

export interface Encryption {
  encryptStringAsync(s: string): Promise<Buffer>;
  decryptStringAsync(b: Buffer): Promise<{ result: string }>;
}
const registration = z.object({
  hostId: z.string().min(1),
  clientId: z
    .string()
    .regex(/^[A-Za-z0-9._~-]{1,256}$/)
    .optional(),
  subject: z.string().min(1).optional(),
});
const session = registration.extend({
  email: z.string().optional(),
  accessToken: z.string().min(1).optional(),
  refreshToken: z.string().min(1).optional(),
  expiresAt: z.number().optional(),
  scopes: z.array(z.string()).optional(),
  reauthRequired: z.boolean().optional(),
  revocationUncertain: z.boolean().optional(),
  pending: z
    .object({
      accessToken: z.string().min(1),
      refreshToken: z.string().min(1),
      expiresAt: z.number().finite(),
      scopes: z.array(z.string()),
      idToken: z.string().min(1).optional(),
    })
    .optional(),
});

async function read(path: string) {
  try {
    return await readFile(path);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw e;
  }
}
async function remove(path: string) {
  try {
    await unlink(path);
  } catch (e) {
    if ((e as NodeJS.ErrnoException).code !== "ENOENT") throw e;
  }
}
async function replace(path: string, bytes: Buffer) {
  const tmp = path + "." + randomUUID();
  try {
    await writeFile(tmp, bytes, { flag: "wx", mode: 0o600, flush: true });
    await rename(tmp, path);
  } catch (e) {
    await unlink(tmp).catch(() => {});
    throw e;
  }
}

export function profileStorage(
  profile: string,
  vault?: Encryption,
): AuthStorage {
  const protectedFile = join(profile, "session.bin");
  const publicFile = join(profile, "registration.json");
  return {
    secure: !!vault,
    async load() {
      if (vault) {
        const bytes = await read(protectedFile);
        if (bytes) {
          const { result } = await vault.decryptStringAsync(bytes);
          // Project legacy files onto the current schema, dropping old ID tokens.
          const parsed = JSON.parse(result);
          const record = session.parse(parsed);
          if ("idToken" in parsed)
            await replace(
              protectedFile,
              await vault.encryptStringAsync(JSON.stringify(record)),
            );
          return record;
        }
      }
      // Plain registration data never authorizes a request, even on recovery.
      const bytes = await read(publicFile);
      return bytes ? registration.parse(JSON.parse(bytes.toString())) : null;
    },
    async save(record: AuthRecord, replaceSession = true) {
      if (vault) {
        const bytes = await vault.encryptStringAsync(
          JSON.stringify(session.parse(record)),
        );
        await replace(protectedFile, bytes);
        await remove(publicFile);
      } else {
        // A transient outage at startup alone must not destroy a saved login.
        // Explicit login, logout or invalidation supersedes any dormant session.
        if (replaceSession) await remove(protectedFile);
        await replace(
          publicFile,
          Buffer.from(JSON.stringify(registration.parse(record))),
        );
      }
    },
  };
}
