import { createServer } from "node:http";
import { randomUUID, randomBytes } from "node:crypto";
import { createLocalJWKSet, jwtVerify, type JSONWebKeySet } from "jose";
import {
  generateRandomState,
  generateRandomNonce,
  generateRandomCodeVerifier,
  calculatePKCECodeChallenge,
} from "oauth4webapi";

const ISSUER = "https://auth.openai.com";
const TOKEN = `${ISSUER}/api/accounts/oauth/token`;
const RESOURCE = "https://api.openai.com/v1";
const PLAN = "chatgpt.tokens.use.direct";
const uncertainRotation =
  "The refresh result is unknown. Remote revocation was not confirmed. Disconnect the app in ChatGPT settings.";
// Never authorize a request from a pending response. Keep it separate from
// the active session until identity verification and the final write succeed.
interface Rotation {
  accessToken: string;
  refreshToken: string;
  expiresAt: number;
  scopes: string[];
  idToken?: string;
}
export interface AuthRecord {
  hostId: string;
  clientId?: string;
  subject?: string;
  email?: string;
  accessToken?: string;
  refreshToken?: string;
  expiresAt?: number;
  scopes?: string[];
  reauthRequired?: boolean;
  revocationUncertain?: boolean;
  pending?: Rotation;
}
/** save must atomically replace the complete record in this application's own profile. */
export interface AuthStorage {
  secure: boolean;
  load(): Promise<AuthRecord | null>;
  // A committed login/logout supersedes sessions from earlier storage modes.
  save(record: AuthRecord, replaceSession?: boolean): Promise<void>;
}
export interface Session {
  state: "signed-out" | "signed-in-no-plan" | "connected" | "reauth-required";
  email?: string;
  warning?: string;
}
export class AuthError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly status?: number,
    public readonly serviceCode?: string,
  ) {
    super(message);
    this.name = "AuthError";
  }
}
const invalidSession = new Set([
  "invalid_grant",
  "invalid_refresh_token",
  "token_expired",
  "refresh_token_expired",
  "refresh_token_invalidated",
  "refresh_token_reused",
]);
// Never interpolate the service's free-form error, URL, or description into IPC.
const allowedCodes = new Set([
  ...invalidSession,
  "invalid_request",
  "invalid_client",
  "invalid_scope",
  "invalid_resource",
  "unauthorized_client",
  "unsupported_grant_type",
  "invalid_target",
  "access_denied",
  "3p_delegated_access_policy_denied",
  "subscription_sharing_user_not_eligible",
  "unsupported_country_region_territory",
  "region_not_supported",
  "account_deactivated",
  "invalid_code_verifier",
  "invalid_authorization_code",
  "redirect_uri_mismatch",
  "rate_limit_exceeded",
  "too_many_requests",
  "temporarily_unavailable",
  "server_error",
  "invalid_request_error",
  "forbidden",
  "permission_denied",
  "invalid_client_id",
]);
function rejectionMessage(
  status: number,
  code: string | undefined,
  refresh: boolean,
) {
  if (
    code &&
    (invalidSession.has(code) || code === "invalid_authorization_code")
  )
    return refresh
      ? "The session expired or was revoked. Sign in again."
      : "The code was rejected. Start a fresh sign-in in the new browser tab.";
  if (code === "3p_delegated_access_policy_denied")
    return "The organization restricts access. Contact its administrator.";
  if (code === "subscription_sharing_user_not_eligible")
    return "Plan usage is unavailable for this account or workspace.";
  if (
    code === "unsupported_country_region_territory" ||
    code === "region_not_supported"
  )
    return "OpenAI does not support the detected connection region. Contact OpenAI Support if this is incorrect.";
  if (code === "invalid_client" || code === "invalid_client_id")
    return "OpenAI rejected the application registration.";
  if (status === 407)
    return "The network proxy requires authentication. Contact your network administrator.";
  if (status === 429) return "Too many attempts. Try again later.";
  if (status >= 500)
    return "The service is temporarily unavailable. Try again later.";
  if (status === 403)
    return "Access denied. Check account and workspace eligibility.";
  return "Request rejected. Check the selected account and workspace.";
}
function tokenError(response: Response, body: unknown, refresh: boolean) {
  const obj = (value: unknown): Record<string, unknown> =>
    typeof value === "object" && value !== null
      ? (value as Record<string, unknown>)
      : {};
  const data = obj(body),
    error = obj(data.error),
    detail = obj(data.detail);
  const code = [
    error.code,
    data.error_code,
    data.error,
    detail.code,
    detail.error_code,
    data.code,
    error.type,
  ].find((v): v is string => typeof v === "string" && allowedCodes.has(v));
  const status = response.status;
  const terminal = !!code && invalidSession.has(code);
  const description = rejectionMessage(status, code, refresh);
  const step = refresh ? "Session refresh" : "Authorization code exchange";
  return new AuthError(
    terminal
      ? "reauth_required"
      : code === "invalid_client"
        ? "invalid_registration"
        : "network",
    step +
      " · HTTP " +
      status +
      (code ? " · " + code : "") +
      ". " +
      description,
    status,
    code,
  );
}
export interface AuthOptions {
  appName: string;
  storage: AuthStorage;
  openBrowser(url: string): Promise<void>;
  fetch?: typeof globalThis.fetch;
  timeoutMs?: number;
}
export class AuthManager {
  private record?: AuthRecord;
  private loading?: Promise<void>;
  private refreshing?: Promise<void>;
  private attempt?: AbortController;
  private generation = 0;
  private signingOut?: Promise<Session>;
  private saving: Promise<void> = Promise.resolve();
  private readonly fetcher: typeof globalThis.fetch;
  private warning?: string;
  constructor(private readonly options: AuthOptions) {
    this.fetcher = options.fetch ?? globalThis.fetch;
    if (!options.storage.secure)
      this.warning =
        "Protected storage is unavailable. Tokens remain in memory only.";
  }
  private async init(): Promise<void> {
    this.loading ??= (async () => {
      try {
        const saved = await this.options.storage.load();
        this.record = saved ?? { hostId: `urn:uuid:${randomUUID()}` };
        if (!this.options.storage.secure)
          this.record = this.publicRecord(this.record);
        if (!saved) await this.persist(this.record, false);
      } catch {
        throw new AuthError(
          "storage",
          "Could not read the local credential store.",
        );
      }
    })();
    await this.loading;
  }
  private publicRecord(r: AuthRecord): AuthRecord {
    return {
      hostId: r.hostId,
      clientId: r.clientId,
      subject: r.subject,
    };
  }
  private async persist(r: AuthRecord, replaceSession = true): Promise<void> {
    const snapshot = this.options.storage.secure
      ? structuredClone(r)
      : this.publicRecord(r);
    const save = this.saving
      .catch(() => {})
      .then(() => this.options.storage.save(snapshot, replaceSession));
    this.saving = save;
    try {
      await save;
    } catch {
      throw new AuthError("storage", "Could not save the session.");
    }
  }
  async getSession(): Promise<Session> {
    await this.init();
    if (this.record!.pending && !this.signingOut && !this.attempt)
      await this.renew();
    const r = this.record!;
    return {
      state: r.reauthRequired
        ? "reauth-required"
        : !r.accessToken
          ? "signed-out"
          : r.scopes?.includes(PLAN)
            ? "connected"
            : "signed-in-no-plan",
      email: r.accessToken ? r.email : undefined,
      warning: r.revocationUncertain ? uncertainRotation : this.warning,
    };
  }
  private async json(
    url: string,
    init?: RequestInit,
  ): Promise<Record<string, unknown>> {
    try {
      const response = await this.fetcher(url, {
        ...init,
        signal: init?.signal ?? AbortSignal.timeout(15000),
        redirect: "error",
      });
      const body: unknown = await response.json().catch(() => null);
      if (!response.ok) {
        if (url === TOKEN)
          throw tokenError(
            response,
            body,
            init?.body instanceof URLSearchParams &&
              init.body.get("grant_type") === "refresh_token",
          );
        throw new AuthError(
          "network",
          "The authorization service is unavailable.",
          response.status,
        );
      }
      if (!body || typeof body !== "object" || Array.isArray(body))
        throw new AuthError(
          "network",
          "Invalid response from the authorization service.",
        );
      return body as Record<string, unknown>;
    } catch (e) {
      if (e instanceof AuthError) throw e;
      throw new AuthError(
        "network",
        "The authorization service is unavailable.",
      );
    }
  }
  private async identity(
    token: string,
    clientId: string,
    nonce?: string,
  ): Promise<{ subject: string; email?: string }> {
    // Key discovery can fail temporarily. Retain the protected checkpoint
    // in this case, but never treat a failed JWT check as a network error.
    const keys = await this.json(`${ISSUER}/.well-known/jwks.json`);
    try {
      const { payload } = await jwtVerify(
        token,
        createLocalJWKSet(keys as unknown as JSONWebKeySet),
        {
          issuer: ISSUER,
          audience: clientId,
          algorithms: ["RS256"],
          maxTokenAge: nonce ? "10m" : undefined,
          requiredClaims: ["sub", "exp", "iat", ...(nonce ? ["nonce"] : [])],
        },
      );
      if (
        !payload.sub ||
        (nonce && payload.nonce !== nonce) ||
        (Array.isArray(payload.aud) &&
          payload.aud.length > 1 &&
          payload.azp !== clientId) ||
        (payload.azp !== undefined && payload.azp !== clientId)
      )
        throw Error();
      return {
        subject: payload.sub,
        email: typeof payload.email === "string" ? payload.email : undefined,
      };
    } catch {
      throw new AuthError(
        "invalid_identity",
        "Could not verify the account identity.",
      );
    }
  }
  private parseGrant(body: Record<string, unknown>, previous?: AuthRecord) {
    if (
      typeof body.access_token !== "string" ||
      !body.access_token ||
      String(body.token_type).toLowerCase() !== "bearer" ||
      typeof body.expires_in !== "number" ||
      body.expires_in <= 0 ||
      !Number.isFinite(Date.now() + body.expires_in * 1000) ||
      (body.id_token !== undefined &&
        (typeof body.id_token !== "string" || !body.id_token)) ||
      (body.refresh_token !== undefined &&
        (typeof body.refresh_token !== "string" || !body.refresh_token)) ||
      (body.scope !== undefined && typeof body.scope !== "string")
    )
      throw new AuthError(
        "invalid_identity",
        "Invalid authorization response.",
      );
    return {
      accessToken: body.access_token,
      refreshToken:
        typeof body.refresh_token === "string"
          ? body.refresh_token
          : previous?.refreshToken,
      scopes:
        typeof body.scope === "string"
          ? body.scope.split(/\s+/)
          : (previous?.scopes ?? []),
      expiresAt: Date.now() + body.expires_in * 1000,
      idToken: typeof body.id_token === "string" ? body.id_token : undefined,
    };
  }
  private async tokenRecord(
    grant: Omit<Rotation, "refreshToken"> & { refreshToken?: string },
    base: AuthRecord,
    nonce?: string,
  ): Promise<AuthRecord> {
    let identity: { subject?: string; email?: string } = {
      subject: base.subject,
      email: base.email,
    };
    if (grant.idToken)
      identity = await this.identity(grant.idToken, base.clientId!, nonce);
    else if (nonce)
      throw new AuthError("invalid_identity", "Missing ID token.");
    if (base.subject && identity.subject !== base.subject)
      throw new AuthError(
        "invalid_identity",
        "The account does not match the saved registration.",
      );
    return {
      ...this.publicRecord(base),
      ...identity,
      accessToken: grant.accessToken,
      refreshToken: grant.refreshToken,
      scopes: grant.scopes,
      expiresAt: grant.expiresAt,
      reauthRequired: false,
    };
  }
  async signIn(signal?: AbortSignal): Promise<Session> {
    await this.init();
    if (this.attempt || this.signingOut || this.refreshing)
      throw new AuthError("busy", "A sign-in is already in progress.");
    if (signal?.aborted) throw new AuthError("cancelled", "Sign-in cancelled.");
    const controller = new AbortController();
    this.attempt = controller;
    const abort = () =>
      controller.abort(new AuthError("cancelled", "Sign-in cancelled."));
    signal?.addEventListener("abort", abort, { once: true });
    let mismatched = false;
    let claimed = false;
    const timer = setTimeout(
      () =>
        controller.abort(
          mismatched && !claimed
            ? new AuthError(
                "state_mismatch",
                "The browser response did not match this sign-in attempt.",
              )
            : new AuthError("timeout", "Sign-in timed out."),
        ),
      this.options.timeoutMs ?? 180000,
    );
    const server = createServer();
    const base = { ...this.record! };
    const generation = this.generation;
    try {
      const state = generateRandomState(),
        nonce = generateRandomNonce(),
        verifier = generateRandomCodeVerifier();
      const challenge = await calculatePKCECodeChallenge(verifier);
      await new Promise<void>((resolve, reject) => {
        server.once("error", reject);
        server.listen(0, "127.0.0.1", resolve);
      });
      const address = server.address();
      if (!address || typeof address === "string") throw Error();
      const redirect = `http://127.0.0.1:${address.port}/auth/callback`;
      const callback = new Promise<URL>((resolve, reject) => {
        controller.signal.addEventListener(
          "abort",
          () => reject(controller.signal.reason),
          { once: true },
        );
        if (controller.signal.aborted) {
          reject(controller.signal.reason);
          return;
        }
        server.on("request", (req, res) => {
          let url: URL;
          try {
            url = new URL(req.url ?? "/", redirect);
          } catch {
            res.writeHead(400).end();
            return;
          }
          const pageNonce = randomBytes(18).toString("base64");
          res.setHeader("Content-Type", "text/html; charset=utf-8");
          res.setHeader("Cache-Control", "no-store");
          res.setHeader("Referrer-Policy", "no-referrer");
          res.setHeader(
            "Content-Security-Policy",
            `default-src 'none'; script-src 'nonce-${pageNonce}'; style-src 'nonce-${pageNonce}'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'`,
          );
          res.setHeader("X-Content-Type-Options", "nosniff");
          if (
            req.method !== "GET" ||
            req.headers.host !== new URL(redirect).host ||
            url.origin !== new URL(redirect).origin ||
            url.pathname !== "/auth/callback"
          ) {
            res.writeHead(404).end();
            return;
          }
          if (claimed || controller.signal.aborted) {
            res.writeHead(409).end();
            return;
          }
          if (
            url.searchParams.getAll("state").length !== 1 ||
            url.searchParams.get("state") !== state
          ) {
            mismatched = true;
            res.writeHead(400).end();
            return;
          }
          claimed = true;
          // Remove the authorization query from the visible address without
          // requiring a second request or exposing the code to another page.
          res.end(
            `<!doctype html><html lang="en"><meta charset="utf-8">
            <script nonce="${pageNonce}">history.replaceState(null,"","/auth/received")</script>
            <title>Sign-in response received</title>
            <style nonce="${pageNonce}">body{font:17px/1.5 system-ui;color:#202936;background:#f6f7fa;margin:16vh auto;padding:24px;max-width:570px}h1{font-size:28px;line-height:1.2}p{color:#4a5667}</style>
            <h1>Return to the app</h1>
            <p>The app received the browser response. Check the app for the sign-in result.</p>
            <p>You can close this tab. Never share a sign-in code or URL.</p></html>`,
            () => resolve(url),
          );
        });
      });
      // Attach rejection handler before opening the browser to avoid unhandled cancellation.
      void callback.catch(() => {});
      const url = new URL(`${ISSUER}/api/accounts/authorize`);
      url.search = new URLSearchParams({
        client_id: base.clientId ?? "dynamic_agent_client",
        ext_agent_host_id: base.hostId,
        response_type: "code",
        redirect_uri: redirect,
        scope:
          "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct",
        resource: RESOURCE,
        state,
        nonce,
        code_challenge: challenge,
        code_challenge_method: "S256",
      }).toString();
      if (!base.clientId)
        url.searchParams.set("agent_name_hint", this.options.appName);
      // Use the documented account selector. No identity token or email in
      // browser history or in the URL handed to the operating system.
      if (base.accessToken && !base.scopes?.includes(PLAN))
        url.searchParams.set("prompt", "consent");
      const returned = await Promise.race([
        callback,
        this.options.openBrowser(url.href).then(() => callback),
      ]);
      if (
        ["code", "client_id", "error"].some(
          (key) => returned.searchParams.getAll(key).length > 1,
        )
      )
        throw new AuthError(
          "invalid_registration",
          "Ambiguous authorization response.",
        );
      if (returned.searchParams.has("error"))
        throw new AuthError(
          "access_denied",
          "Sign-in permission was not granted.",
        );
      const clientId = returned.searchParams.get("client_id") ?? base.clientId;
      if (
        !clientId ||
        !/^[a-zA-Z0-9._~-]{1,256}$/.test(clientId) ||
        clientId === "dynamic_agent_client" ||
        (base.clientId && base.clientId !== clientId)
      )
        throw new AuthError(
          "invalid_registration",
          "Invalid application registration.",
        );
      const code = returned.searchParams.get("code");
      if (!code)
        throw new AuthError(
          "invalid_registration",
          "Missing authorization code.",
        );
      // Registration precedes the exchange. Retain the issued client on an
      // expired code, but never activate an identity until its JWT is verified.
      if (!base.clientId && generation === this.generation) {
        base.clientId = clientId;
        await this.persist(base, false);
        this.record = base;
      }
      const body = await this.json(TOKEN, {
        method: "POST",
        headers: {
          "Content-Type": "application/x-www-form-urlencoded",
          Accept: "application/json",
        },
        signal: controller.signal,
        body: new URLSearchParams({
          grant_type: "authorization_code",
          client_id: clientId,
          code,
          code_verifier: verifier,
          redirect_uri: redirect,
          resource: RESOURCE,
        }),
      });
      const next = await this.tokenRecord(
        this.parseGrant(body),
        { ...base, clientId },
        nonce,
      );
      if (controller.signal.aborted) throw controller.signal.reason;
      if (generation !== this.generation)
        throw new AuthError("cancelled", "Sign-in cancelled.");
      await this.persist(next);
      if (controller.signal.aborted && generation === this.generation)
        await this.persist(base);
      if (generation !== this.generation || controller.signal.aborted)
        throw new AuthError("cancelled", "Sign-in cancelled.");
      this.record = next;
      return await this.getSession();
    } catch (error) {
      if (controller.signal.aborted) throw controller.signal.reason;
      if (error instanceof AuthError) throw error;
      throw new AuthError("network", "Could not open sign-in in the browser.");
    } finally {
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      server.closeAllConnections();
      server.close();
      this.attempt = undefined;
    }
  }
  async getAccessToken(signal?: AbortSignal): Promise<string> {
    await this.init();
    if (signal?.aborted) throw new AuthError("cancelled", "Request cancelled.");
    const r = this.record!;
    if (
      this.signingOut ||
      this.attempt ||
      r.reauthRequired ||
      (!r.pending && !r.accessToken)
    )
      throw new AuthError("reauth_required", "Sign in again.");
    if (!r.pending && !r.scopes?.includes(PLAN))
      throw new AuthError(
        "plan_required",
        "Grant permission to use the ChatGPT plan.",
      );
    if (r.pending || (r.expiresAt ?? 0) <= Date.now() + 60000)
      await this.renew();
    if (signal?.aborted) throw new AuthError("cancelled", "Request cancelled.");
    const current = this.record!;
    if (
      !current.accessToken ||
      this.signingOut ||
      current.reauthRequired ||
      current.pending ||
      (current.expiresAt ?? 0) <= Date.now()
    )
      throw new AuthError("reauth_required", "Sign in again.");
    if (!current.scopes?.includes(PLAN))
      throw new AuthError(
        "plan_required",
        "Grant permission to use the ChatGPT plan.",
      );
    return current.accessToken;
  }
  private renew(): Promise<void> {
    this.refreshing ??= this.refresh().finally(() => {
      this.refreshing = undefined;
    });
    return this.refreshing;
  }
  private async refresh(): Promise<void> {
    const r = this.record!;
    const generation = this.generation;
    const check = () => {
      if (this.signingOut || generation !== this.generation)
        throw new AuthError("cancelled", "The session changed.");
    };
    if (!r.clientId || !r.subject || (!r.pending && !r.refreshToken)) {
      await this.invalidate();
      throw new AuthError("reauth_required", "Sign in again.");
    }
    let pending = r.pending;
    if (!pending) {
      // Retire the durable predecessor before a single-use exchange. If the
      // process dies in flight, restart requires login instead of token reuse.
      if (this.options.storage.secure) {
        const marker = {
          ...this.publicRecord(r),
          reauthRequired: true,
          revocationUncertain: true,
        };
        try {
          await this.persist(marker);
        } catch (error) {
          if (!this.signingOut) this.record = marker;
          throw error;
        }
      }
      check();
      let body: Record<string, unknown>;
      try {
        body = await this.json(TOKEN, {
          method: "POST",
          headers: {
            "Content-Type": "application/x-www-form-urlencoded",
            Accept: "application/json",
          },
          body: new URLSearchParams({
            grant_type: "refresh_token",
            client_id: r.clientId,
            refresh_token: r.refreshToken!,
            resource: RESOURCE,
          }),
        });
      } catch (error) {
        if (!(error instanceof AuthError && error.status)) {
          this.record = {
            ...this.publicRecord(r),
            reauthRequired: true,
            revocationUncertain: true,
          };
        }
        check();
        // A dropped response or a malformed success may already have consumed
        // this grant. Only an explicit nonterminal rejection permits reuse.
        if (
          error instanceof AuthError &&
          error.status &&
          error.code !== "reauth_required"
        ) {
          if (this.options.storage.secure) await this.persist(r);
        } else if (error instanceof AuthError && error.status) {
          await this.invalidate();
        }
        throw error;
      }
      try {
        const grant = this.parseGrant(body, r);
        pending = { ...grant, refreshToken: grant.refreshToken! };
      } catch (error) {
        this.record = {
          ...this.publicRecord(r),
          reauthRequired: true,
          revocationUncertain: true,
        };
        throw error;
      }
      // Logout waits for this operation. Give it the newest revocation
      // candidate even if it started while the exchange was in flight.
      this.record = { ...this.publicRecord(r), email: r.email, pending };
    }
    check();
    if (this.options.storage.secure) await this.persist(this.record!);
    check();
    let next: AuthRecord;
    try {
      if (pending.expiresAt <= Date.now())
        throw new AuthError(
          "reauth_required",
          "The pending session expired. Sign in again.",
        );
      next = await this.tokenRecord(pending, r);
      if (pending.expiresAt <= Date.now())
        throw new AuthError(
          "reauth_required",
          "The pending session expired. Sign in again.",
        );
    } catch (error) {
      check();
      if (
        error instanceof AuthError &&
        (error.code === "invalid_identity" || error.code === "reauth_required")
      )
        await this.invalidate();
      throw error;
    }
    check();
    await this.persist(next);
    check();
    this.record = next;
  }
  async invalidate(): Promise<void> {
    await this.init();
    this.generation++;
    const next = { ...this.publicRecord(this.record!), reauthRequired: true };
    // A failed disk write must never make a rejected bearer usable again.
    this.record = next;
    await this.persist(next);
  }
  signOut(): Promise<Session> {
    this.signingOut ??= this.disconnect().finally(() => {
      this.signingOut = undefined;
    });
    return this.signingOut;
  }
  private async disconnect(): Promise<Session> {
    await this.init();
    this.generation++;
    this.attempt?.abort(new AuthError("cancelled", "Sign-in cancelled."));
    await this.refreshing?.catch(() => {});
    const r = this.record!;
    const revocationToken = r.pending?.refreshToken ?? r.refreshToken;
    if (r.revocationUncertain) this.warning = uncertainRotation;
    if (revocationToken) {
      let confirmed = false;
      for (let attempt = 0; attempt < 2; attempt++) {
        try {
          const metadata = await this.json(
            `${ISSUER}/.well-known/openid-configuration`,
          );
          const endpoint = new URL(String(metadata.revocation_endpoint));
          if (endpoint.origin !== ISSUER || endpoint.protocol !== "https:")
            throw Error();
          const response = await this.fetcher(endpoint.href, {
            method: "POST",
            body: new URLSearchParams({
              token: revocationToken,
              token_type_hint: "refresh_token",
              client_id: r.clientId!,
            }),
            signal: AbortSignal.timeout(10000),
            redirect: "error",
          });
          if (response.status === 200) {
            confirmed = true;
            break;
          }
          if (response.status < 500) break;
        } catch {
          /* bounded retry; local logout always proceeds */
        }
        if (attempt === 0)
          await new Promise((resolve) => setTimeout(resolve, 200));
      }
      if (!confirmed)
        this.warning =
          "Signed out locally. Revocation was not confirmed. Disconnect the app in ChatGPT settings.";
    }
    const next = this.publicRecord(r);
    this.record = next;
    await this.persist(next);
    return await this.getSession();
  }
}
