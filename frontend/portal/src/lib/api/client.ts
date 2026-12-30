/**
 * The browser's only route to the platform.
 *
 * Every call goes to this app's own gateway handler on the same origin, which
 * forwards it upstream with the deployment's credential attached. That keeps
 * the token out of the browser and means the backend needs no CORS policy to
 * be usable from here.
 *
 * The return type is a total account of what can come back — data, a stated
 * absence, a route that does not exist, a refusal, or an unreachable platform.
 * Callers switch on it; nothing in this module ever substitutes a value.
 */

import { isUnavailable, type Unavailable } from "./types";
import type * as T from "./types";

export const GATEWAY_PREFIX = "/api/gateway";

/** How the gateway classified the attempt, echoed in a response header. */
export type GatewayDisposition =
  | "upstream"
  | "unreachable"
  | "timeout"
  | "misconfigured"
  /** This gateway refused to forward it; the platform was never asked. */
  | "refused"
  /**
   * The gateway's circuit to the platform is open after consecutive failures
   * to reach it, so it refused fast rather than waiting out another timeout.
   * Rendered as unreachable — which is what the breaker has measured — with
   * the gateway's own reason as the detail.
   */
  | "open";

export const GATEWAY_HEADER = "x-qip-gateway";

export type ApiOutcome<D> =
  | { readonly kind: "ok"; readonly data: D }
  /** The platform answered, and the answer was "nothing here, because…". */
  | {
      readonly kind: "unavailable";
      readonly subject: string;
      readonly reason: string;
      /**
       * The whole body, because a refusal is allowed to carry evidence beside
       * its reason — `/correlation` lists the instruments it saw and how many
       * closes each holds, `/regimes` names the stream topic and whether it
       * is published — and a page that could only show the reason would have
       * to state those facts from memory.
       */
      readonly body: Unavailable & Readonly<Record<string, unknown>>;
    }
  /** The platform has no such route. */
  | { readonly kind: "missing"; readonly endpoint: string; readonly status: number; readonly detail: string }
  /** The credential this deployment holds is not permitted to call it. */
  | { readonly kind: "denied"; readonly endpoint: string; readonly status: number; readonly detail: string }
  /** The gateway could not reach the platform at all. */
  | { readonly kind: "unreachable"; readonly endpoint: string; readonly detail: string }
  | {
      readonly kind: "error";
      readonly endpoint: string;
      readonly status: number | null;
      readonly detail: string;
    };

export interface ApiResponse<D> {
  readonly outcome: ApiOutcome<D>;
  /** Wall-clock time the answer landed, for freshness accounting. */
  readonly receivedAt: number;
  readonly latencyMs: number;
}

export function isOk<D>(outcome: ApiOutcome<D>): outcome is { kind: "ok"; data: D } {
  return outcome.kind === "ok";
}

/** A one-line description of a non-ok outcome, for a status strip. */
export function describeOutcome(outcome: ApiOutcome<unknown>): string {
  switch (outcome.kind) {
    case "ok":
      return "ok";
    case "unavailable":
      return `${outcome.subject}: not available`;
    case "missing":
      return `${outcome.endpoint} is not served by this platform (${outcome.status})`;
    case "denied":
      return `${outcome.endpoint} refused the console's credential (${outcome.status})`;
    case "unreachable":
      return `the platform is unreachable: ${outcome.detail}`;
    case "error":
      return outcome.status === null
        ? outcome.detail
        : `${outcome.endpoint} answered ${outcome.status}: ${outcome.detail}`;
  }
}

interface RequestOptions {
  readonly method?: "GET" | "POST" | "DELETE";
  readonly body?: unknown;
  readonly signal?: AbortSignal;
  readonly query?: Readonly<Record<string, string>>;
}

/** Longest a body that is not the platform's JSON may be quoted at. */
const MAX_QUOTED_DETAIL = 200;

const LOOKS_LIKE_MARKUP = /^\s*(?:<!doctype\b|<\?xml\b|<html\b)/i;
const DOCUMENT_TITLE = /<title[^>]*>([^<]{1,160})<\/title>/i;

/**
 * Describe a body that did not parse as JSON, instead of pasting it.
 *
 * `QIP_API_BASE_URL` is the API's own Cloud Run URL
 * (`infrastructure/terraform/outputs.tf`, `api_internal_base_url`), so when
 * `qip-api` has no healthy revision the thing that answers the gateway is
 * Cloud Run's front end, with a status and roughly a kilobyte and a half of
 * HTML. This function used to return any non-empty string verbatim, which
 * meant every panel on the dashboard rendered that page's source as its
 * reason — six panels, re-fetched every five to thirty seconds. Markup filling
 * the screen reads as a console that is broken; the truth was a backend that
 * had not started, and the two send an operator to different problems.
 *
 * Nothing is invented and nothing is concealed. A document is described by its
 * own `<title>` where it has one, and any other text is truncated rather than
 * replaced. The status code, which is the fact that actually distinguishes the
 * causes, is added by the caller and is untouched by this.
 */
function summariseOpaqueBody(text: string, fallback: string): string {
  if (LOOKS_LIKE_MARKUP.test(text)) {
    const title = DOCUMENT_TITLE.exec(text)?.[1]?.trim();
    const head = "the answer was an HTML page, not the platform's JSON";
    return title ? `${head}: "${title}"` : head;
  }
  const collapsed = text.replace(/\s+/g, " ").trim();
  if (collapsed.length === 0) return fallback;
  return collapsed.length > MAX_QUOTED_DETAIL
    ? `${collapsed.slice(0, MAX_QUOTED_DETAIL)}…`
    : collapsed;
}

function detailFrom(body: unknown, fallback: string): string {
  if (typeof body === "object" && body !== null) {
    const record = body as Record<string, unknown>;
    for (const key of ["error", "detail", "message", "reason"]) {
      const value = record[key];
      if (typeof value === "string" && value.length > 0) return value;
    }
  }
  if (typeof body === "string" && body.length > 0) return summariseOpaqueBody(body, fallback);
  return fallback;
}

export async function request<D>(
  path: string,
  options: RequestOptions = {},
): Promise<ApiResponse<D>> {
  const started = Date.now();
  const method = options.method ?? "GET";
  const search = options.query ? `?${new URLSearchParams(options.query).toString()}` : "";
  const url = `${GATEWAY_PREFIX}${path}${search}`;

  const finish = (outcome: ApiOutcome<D>): ApiResponse<D> => ({
    outcome,
    receivedAt: Date.now(),
    latencyMs: Date.now() - started,
  });

  let response: Response;
  try {
    const init: RequestInit = {
      method,
      cache: "no-store",
      headers: options.body === undefined ? undefined : { "content-type": "application/json" },
      ...(options.body === undefined ? {} : { body: JSON.stringify(options.body) }),
      ...(options.signal ? { signal: options.signal } : {}),
    };
    response = await fetch(url, init);
  } catch (cause) {
    const detail = cause instanceof Error ? cause.message : "the request could not be sent";
    return finish({ kind: "unreachable", endpoint: path, detail });
  }

  const disposition = (response.headers.get(GATEWAY_HEADER) ?? "upstream") as GatewayDisposition;

  let body: unknown = null;
  const text = await response.text();
  if (text.length > 0) {
    try {
      body = JSON.parse(text);
    } catch {
      body = text;
    }
  }

  if (
    disposition === "unreachable" ||
    disposition === "timeout" ||
    disposition === "misconfigured" ||
    disposition === "open"
  ) {
    return finish({
      kind: "unreachable",
      endpoint: path,
      detail: detailFrom(body, `the gateway reported ${disposition}`),
    });
  }

  if (disposition === "refused") {
    // The gateway's own refusal, kept distinct from the platform's. "This
    // console does not declare that write" and "the platform refused this
    // credential" are two different faults with two different remedies, and a
    // console that conflated them would send an operator to the wrong one.
    return finish({
      kind: "error",
      endpoint: path,
      status: response.status,
      detail: detailFrom(body, "the gateway does not forward that write"),
    });
  }

  if (response.status === 404 || response.status === 501) {
    return finish({
      kind: "missing",
      endpoint: path,
      status: response.status,
      detail: detailFrom(body, "no such route"),
    });
  }

  if (response.status === 401 || response.status === 403) {
    return finish({
      kind: "denied",
      endpoint: path,
      status: response.status,
      detail: detailFrom(body, "the credential was refused"),
    });
  }

  if (!response.ok) {
    return finish({
      kind: "error",
      endpoint: path,
      status: response.status,
      detail: detailFrom(body, response.statusText || "the request failed"),
    });
  }

  if (isUnavailable(body)) {
    const absence = body as Unavailable & Readonly<Record<string, unknown>>;
    return finish({ kind: "unavailable", subject: absence.subject, reason: absence.reason, body: absence });
  }

  return finish({ kind: "ok", data: body as D });
}

/** The typed surface pages call. One function per route the console reads. */
export const platform = {
  health: (signal?: AbortSignal) => request<T.Health>("/health", withSignal(signal)),
  systemStatus: (signal?: AbortSignal) => request<T.SystemStatus>("/system/status", withSignal(signal)),
  systemMetrics: (signal?: AbortSignal) => request<T.SystemMetrics>("/system/metrics", withSignal(signal)),
  governance: (signal?: AbortSignal) => request<T.Governance>("/system/governance", withSignal(signal)),
  mesh: (signal?: AbortSignal) => request<T.MeshStatus>("/mesh", withSignal(signal)),
  portfolio: (signal?: AbortSignal) => request<T.Portfolio>("/portfolio", withSignal(signal)),
  opportunities: (signal?: AbortSignal) => request<T.Opportunities>("/opportunities", withSignal(signal)),
  proposals: (signal?: AbortSignal) => request<T.Proposals>("/proposals", withSignal(signal)),
  orders: (signal?: AbortSignal) => request<T.Orders>("/orders", withSignal(signal)),
  fills: (signal?: AbortSignal) => request<T.Fills>("/fills", withSignal(signal)),
  agents: (signal?: AbortSignal) => request<T.Agents>("/agents", withSignal(signal)),
  autonomy: (signal?: AbortSignal) => request<T.Autonomy>("/autonomy", withSignal(signal)),
  system: (signal?: AbortSignal) => request<T.SystemView>("/system", withSignal(signal)),
  regions: (signal?: AbortSignal) => request<T.Regions>("/regions", withSignal(signal)),
  markets: (signal?: AbortSignal) => request<unknown>("/markets", withSignal(signal)),
  assets: (signal?: AbortSignal) => request<unknown>("/assets", withSignal(signal)),
  arbitrage: (signal?: AbortSignal) => request<unknown>("/arbitrage", withSignal(signal)),
  strategies: (signal?: AbortSignal) => request<T.Strategies>("/strategies", withSignal(signal)),
  models: (signal?: AbortSignal) => request<T.Models>("/models", withSignal(signal)),
  capital: (signal?: AbortSignal) => request<T.Capital>("/capital", withSignal(signal)),
  risk: (signal?: AbortSignal) => request<T.Risk>("/risk", withSignal(signal)),
  pnl: (signal?: AbortSignal) => request<T.ProfitAndLoss>("/pnl", withSignal(signal)),
  dataSources: (signal?: AbortSignal) => request<unknown>("/data-sources", withSignal(signal)),
  training: (signal?: AbortSignal) => request<unknown>("/training", withSignal(signal)),
  quantum: (signal?: AbortSignal) => request<T.Quantum>("/quantum", withSignal(signal)),

  /**
   * The research routes. Each answers Role::Viewer, and each is allowed to
   * answer with a stated absence: `/correlation` and `/regimes` do so at the
   * top level, which `request` reports as `unavailable` with the body kept;
   * `/predictions` and `/backtests` do so per section, which the page reads.
   */
  predictions: (signal?: AbortSignal) => request<T.Predictions>("/predictions", withSignal(signal)),
  correlation: (signal?: AbortSignal) => request<T.Correlation>("/correlation", withSignal(signal)),
  backtests: (signal?: AbortSignal) => request<T.Backtests>("/backtests", withSignal(signal)),
  /** Answers `unavailable` today; typed as `unknown` because no available shape exists yet. */
  regimes: (signal?: AbortSignal) => request<unknown>("/regimes", withSignal(signal)),
  /**
   * Answers `unavailable` unconditionally: `routes.rs` matches `GET /news`
   * to one expression returning `unavailable("news", NO_NARRATIVE_ADAPTER)`,
   * with no second arm. Typed as `unknown` for the same reason as `regimes`.
   * Read so the news page renders the platform's own reason rather than a
   * paraphrase — the page told its reader the route did not exist for as
   * long as nothing here called it.
   */
  news: (signal?: AbortSignal) => request<unknown>("/news", withSignal(signal)),

  /**
   * The route table the process is serving right now.
   *
   * Read live rather than assumed from `endpoints.ts`: a console that lists
   * routes from a constant will keep listing one the platform stopped serving.
   */
  openapi: (signal?: AbortSignal) =>
    request<T.OpenApiDocument>("/openapi.json", withSignal(signal)),

  /**
   * The three writes this console performs, and the only ones it may.
   *
   * Each is an operational control over the loop — advance it, stop it, start
   * it again — and none of them names an instrument, a side or a quantity.
   * There is deliberately no fourth: a function here that posted an order body
   * would be an order-submitting control whatever the platform answered to it,
   * and `POST /api/v1/orders` returning 405 today is the platform's fact, not
   * this console's guarantee. See `tests/boundary.spec.ts`.
   */
  runCycle: () => request<T.CycleReport>("/cycle", { method: "POST" }),
  tripKillSwitch: (reason: string) =>
    request<T.KillSwitchResponse>("/kill-switch", { method: "POST", query: { reason } }),
  clearKillSwitch: () => request<T.KillSwitchResponse>("/kill-switch", { method: "DELETE" }),
} as const;

function withSignal(signal: AbortSignal | undefined): RequestOptions {
  return signal ? { signal } : {};
}
