import { generateKeyPair, exportJWK, SignJWT } from "jose";
import { createHash } from "node:crypto";
import type { AuthOptions, AuthRecord, AuthStorage } from "../src/auth.js";

/** Fake only the identity provider and browser; AuthManager uses its real loopback listener. */
export class FakeIdentity {
  private constructor(
    private readonly keys: Awaited<ReturnType<typeof generateKeyPair>>,
  ) {}
  static async create(): Promise<FakeIdentity> {
    return new FakeIdentity(await generateKeyPair("RS256"));
  }
  record: AuthRecord | null = null;
  scope =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
  callbackError?: string;
  exchangeError?: string;
  wrongState = false;
  wrongNonce = false;
  wrongAudience = false;
  expiredToken = false;
  callbackClientId?: string;
  subject = "test-user";
  refreshRevoked = false;
  refreshError?: string;
  revocationFails = false;
  tokenLifetime = 3600;
  refreshes = 0;
  revocations = 0;
  browserURLs: URL[] = [];
  private authorization?: URL;
  readonly storage: AuthStorage = {
    get secure() {
      return true;
    },
    load: async () => (this.record ? structuredClone(this.record) : null),
    save: async (record) => {
      this.record = structuredClone(record);
    },
  };
  readonly openBrowser = async (value: string): Promise<void> => {
    const url = new URL(value);
    this.authorization = url;
    this.browserURLs.push(url);
    const callback = new URL(url.searchParams.get("redirect_uri")!);
    callback.searchParams.set(
      "state",
      this.wrongState ? "wrong" : url.searchParams.get("state")!,
    );
    if (this.callbackError)
      callback.searchParams.set("error", this.callbackError);
    else {
      callback.searchParams.set("code", "fake-code");
      callback.searchParams.set(
        "client_id",
        this.callbackClientId ??
          (url.searchParams.get("client_id") === "dynamic_agent_client"
            ? "oaiapp_test"
            : url.searchParams.get("client_id")!),
      );
    }
    await globalThis.fetch(callback);
  };
  readonly fetch: typeof globalThis.fetch = async (input, init) => {
    const url = String(input);
    if (url.endsWith("/jwks.json"))
      return Response.json({
        keys: [
          {
            ...(await exportJWK(this.keys.publicKey)),
            kid: "test",
            alg: "RS256",
            use: "sig",
          },
        ],
      });
    if (url.endsWith("/openid-configuration"))
      return Response.json({
        revocation_endpoint:
          "https://auth.openai.com/api/accounts/oauth/revoke",
      });
    if (url.endsWith("/oauth/revoke")) {
      this.revocations++;
      return new Response(null, { status: this.revocationFails ? 503 : 200 });
    }
    if (!url.endsWith("/oauth/token"))
      throw Error("Unexpected fake identity request");
    const body = new URLSearchParams(init?.body as URLSearchParams);
    const refresh = body.get("grant_type") === "refresh_token";
    if (refresh) {
      this.refreshes++;
      if (this.refreshRevoked || this.refreshError)
        return Response.json(
          { error: this.refreshError ?? "invalid_grant" },
          { status: 400 },
        );
    } else {
      const challenge = createHash("sha256")
        .update(body.get("code_verifier")!)
        .digest("base64url");
      if (
        challenge !== this.authorization?.searchParams.get("code_challenge") ||
        body.get("redirect_uri") !==
          this.authorization?.searchParams.get("redirect_uri")
      )
        throw Error("PKCE or callback mismatch");
      if (this.exchangeError)
        return Response.json(
          { error: { code: this.exchangeError, message: "private-fixture" } },
          { status: 400 },
        );
    }
    const id = await new SignJWT({
      nonce: this.wrongNonce
        ? "wrong"
        : this.authorization?.searchParams.get("nonce"),
      email: "test@example.invalid",
    })
      .setProtectedHeader({ alg: "RS256", kid: "test" })
      .setIssuer("https://auth.openai.com")
      .setAudience(this.wrongAudience ? "wrong" : body.get("client_id")!)
      .setSubject(this.subject)
      .setIssuedAt()
      .setExpirationTime(this.expiredToken ? "0s" : "1h")
      .sign(this.keys.privateKey);
    return Response.json({
      access_token: `access-${this.refreshes}`,
      refresh_token: `refresh-${this.refreshes}`,
      token_type: "Bearer",
      expires_in: this.tokenLifetime,
      id_token: id,
      scope: this.scope,
    });
  };
  options(appName = "Test app"): AuthOptions {
    return {
      appName,
      storage: this.storage,
      fetch: this.fetch,
      openBrowser: this.openBrowser,
      timeoutMs: 1000,
    };
  }
}
