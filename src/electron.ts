import { mkdir } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { profileStorage, type Encryption } from "./storage.js";
import type { AuthOptions } from "./auth.js";

interface Network {
  fetch(
    url: string,
    options: RequestInit & { bypassCustomProtocolHandlers: boolean },
  ): Promise<Response>;
}
interface Sessions<T extends Network> {
  fromPartition(name: string, options: { cache: boolean }): T;
}
interface ElectronHost {
  session: Sessions<Network>;
  safeStorage: Encryption & {
    isAsyncEncryptionAvailable(): Promise<boolean>;
    getSelectedStorageBackend(): string;
  };
  shell: { openExternal(url: string): Promise<void> };
}

/** Call from the Electron main process after app.whenReady(). */
export async function electronOptions(
  host: ElectronHost,
  appName: string,
  profile: string,
): Promise<AuthOptions> {
  await mkdir(profile, { recursive: true, mode: 0o700 });
  const vault = host.safeStorage;
  const secure =
    (await vault.isAsyncEncryptionAvailable().catch(() => false)) &&
    !(
      process.platform === "linux" &&
      vault.getSelectedStorageBackend() === "basic_text"
    );
  return {
    appName,
    storage: profileStorage(profile, secure ? vault : undefined),
    fetch: desktopFetch(connectorSession(host.session)),
    openBrowser: async (url) => {
      const target = new URL(url);
      if (
        target.origin !== "https://auth.openai.com" ||
        target.protocol !== "https:" ||
        target.pathname !== "/api/accounts/authorize" ||
        target.username ||
        target.password ||
        target.hash ||
        [
          "login_hint",
          "id_token_hint",
          "id_token",
          "access_token",
          "refresh_token",
          "code_verifier",
          "client_secret",
        ].some((key) => target.searchParams.has(key))
      )
        throw new TypeError("Unexpected sign-in URL");
      await host.shell.openExternal(target.href);
    },
  };
}

// Keep the window and browser cookie jars out of the connector. Chromium
// applies the system network policy and verifies TLS for each HTTPS request.
export function connectorSession<T extends Network>(session: Sessions<T>): T {
  return session.fromPartition("agentport-connector-" + randomUUID(), {
    cache: false,
  });
}

export function desktopFetch(network: Network): typeof fetch {
  return async (input, init) => {
    // The connector supplies only URLs and explicit request options. Reject
    // prebuilt Requests, which could carry their own cookies or credentials.
    if (typeof input !== "string" && !(input instanceof URL))
      throw new TypeError("Expected a connector URL");
    const url = new URL(input);
    if (
      url.protocol !== "https:" ||
      !["https://auth.openai.com", "https://api.openai.com"].includes(
        url.origin,
      ) ||
      url.username ||
      url.password ||
      url.hash
    )
      throw new TypeError("Unexpected connector endpoint");
    const headers = new Headers(init?.headers);
    for (const key of headers.keys()) {
      if (!["accept", "content-type", "authorization"].includes(key))
        throw new TypeError("Unexpected connector header");
    }
    if (headers.has("authorization") && url.origin !== "https://api.openai.com")
      throw new TypeError("Unexpected bearer destination");
    init?.signal?.throwIfAborted();
    return network.fetch(url.href, {
      method: init?.method,
      body: init?.body,
      headers,
      signal: init?.signal,
      credentials: "omit",
      cache: "no-store",
      redirect: "error",
      referrerPolicy: "no-referrer",
      bypassCustomProtocolHandlers: true,
    });
  };
}
