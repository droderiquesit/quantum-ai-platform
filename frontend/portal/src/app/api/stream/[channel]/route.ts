import { NextResponse, type NextRequest } from "next/server";
import { STREAM_CHANNELS, type StreamChannel } from "@/lib/api/endpoints";
import { authRequired } from "@/lib/server/auth-gate";
import { sessionForRequest } from "@/lib/server/auth-http";
import { gatewayBreakers } from "@/lib/server/breaker";
import { API_VERSION_PREFIX, upstream, upstreamHeaders, type Upstream } from "@/lib/server/upstream";

/**
 * The server-sent event gateway.
 *
 * `/api/stream/<channel>` is piped from `<QIP_API_BASE_URL>/api/v1/stream/
 * <channel>` byte for byte. `Last-Event-ID` is forwarded so a reconnecting
 * client resumes where it stopped rather than restarting the sequence, which is
 * the whole reason the platform stamps one.
 *
 * Nothing is buffered or transformed on the way through: an event that is late
 * because a proxy held it is indistinguishable, downstream, from an event the
 * platform sent late, and a stale-data indicator that cannot tell those apart
 * is worthless.
 *
 * It shares the REST gateway's per-upstream circuit breaker and timeout
 * (R12-GCP-8119). Only the wait for the response *headers* is timed: a stream
 * that has begun is meant to last, and the breaker learns from the opening
 * handshake alone. An open circuit refuses with 503 before touching the
 * network, so a dead platform is not asked once per reconnecting EventSource.
 */

export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export const fetchCache = "force-no-store";

interface RouteContext {
  params: Promise<{ channel: string }>;
}

function isChannel(value: string): value is StreamChannel {
  return (STREAM_CHANNELS as readonly string[]).includes(value);
}

export async function GET(request: NextRequest, context: RouteContext): Promise<Response> {
  // The same session boundary the REST gateway holds. This handler used to
  // have none: with the gate on, `/api/gateway/orders` answered 401 to an
  // anonymous caller while `/api/stream/orders` — the same data over time,
  // forwarded with the same bearer token — answered it in full. A stream is
  // read-only, so no CSRF pair is asked for; the session is.
  if (authRequired() && !(await sessionForRequest(request))) {
    return NextResponse.json(
      { error: "sign in to use this console", gateway: "unauthenticated" },
      { status: 401, headers: { "x-qip-gateway": "upstream", "cache-control": "no-store" } },
    );
  }
  const { channel } = await context.params;
  if (!isChannel(channel)) {
    return NextResponse.json(
      {
        error: `there is no stream channel named ${JSON.stringify(channel)}`,
        channels: STREAM_CHANNELS,
      },
      { status: 404, headers: { "x-qip-gateway": "misconfigured", "cache-control": "no-store" } },
    );
  }

  let target: Upstream;
  let headers: Headers;
  try {
    target = upstream();
    // Inside the same `try` as `upstream()`; see the gateway route for why a
    // failure to mint the Cloud Run identity token is a configuration fault
    // reported here rather than a 403 collected from Google later.
    headers = await upstreamHeaders(target, {
      accept: "text/event-stream",
      "cache-control": "no-store",
    });
  } catch (cause) {
    const detail = cause instanceof Error ? cause.message : "the gateway is not configured";
    return NextResponse.json(
      { error: detail, gateway: "misconfigured" },
      { status: 500, headers: { "x-qip-gateway": "misconfigured", "cache-control": "no-store" } },
    );
  }

  const url = `${target.baseUrl}${API_VERSION_PREFIX}/stream/${channel}`;
  const lastEventId = request.headers.get("last-event-id");
  if (lastEventId) headers.set("last-event-id", lastEventId);

  // After the headers are built, as in the gateway: an identity-minting
  // failure past this line would strand an admitted trial.
  const breakerKey = target.baseUrl;
  const admission = gatewayBreakers.admit(breakerKey, target.breaker);
  if (!admission.admitted) {
    return NextResponse.json(
      { error: admission.reason, gateway: "open", upstream: `${API_VERSION_PREFIX}/stream/${channel}` },
      {
        status: 503,
        headers: {
          "x-qip-gateway": "open",
          "cache-control": "no-store",
          "retry-after": String(Math.max(1, Math.ceil(admission.retryAfterMs / 1000))),
        },
      },
    );
  }

  const controller = new AbortController();
  const onReaderGone = () => controller.abort();
  request.signal.addEventListener("abort", onReaderGone, { once: true });
  const timer = setTimeout(() => controller.abort(), target.timeoutMs);
  let reported = false;

  try {
    const response = await fetch(url, {
      headers,
      signal: controller.signal,
      cache: "no-store",
      redirect: "manual",
    });
    // Headers arrived: the platform answered, whatever the status. The timer
    // stops here so that a healthy long-lived stream is not cut at the timeout.
    clearTimeout(timer);
    gatewayBreakers.succeeded(breakerKey);
    reported = true;

    if (!response.ok || !response.body) {
      const text = await response.text().catch(() => "");
      return NextResponse.json(
        {
          error: `${url} answered ${response.status}`,
          gateway: "upstream",
          status: response.status,
          body: text.slice(0, 512),
        },
        {
          status: response.status === 404 ? 404 : 502,
          headers: { "x-qip-gateway": "upstream", "cache-control": "no-store" },
        },
      );
    }

    return new Response(response.body, {
      status: 200,
      headers: {
        "content-type": "text/event-stream; charset=utf-8",
        "cache-control": "no-store, no-transform",
        connection: "keep-alive",
        // Nginx and friends buffer text/event-stream by default, which turns a
        // live feed into a batch delivery.
        "x-accel-buffering": "no",
        "x-qip-gateway": "upstream",
      },
    });
  } catch (cause) {
    if (request.signal.aborted) {
      // The reader went away. Not an error, and nothing left to answer.
      if (!reported) gatewayBreakers.abandoned(breakerKey, target.breaker);
      return new Response(null, { status: 499, headers: { "x-qip-gateway": "upstream" } });
    }
    if (!reported) gatewayBreakers.failed(breakerKey, target.breaker);
    const timedOut = controller.signal.aborted;
    // The path, never the resolved URL: see the gateway route.
    const path = `${API_VERSION_PREFIX}/stream/${channel}`;
    const detail = timedOut
      ? `the platform did not answer ${path} within ${target.timeoutMs}ms`
      : `${path} could not be reached: ${cause instanceof Error ? cause.message : "unknown error"}`;
    return NextResponse.json(
      { error: detail, gateway: timedOut ? "timeout" : "unreachable", upstream: path },
      {
        status: timedOut ? 504 : 502,
        headers: {
          "x-qip-gateway": timedOut ? "timeout" : "unreachable",
          "cache-control": "no-store",
        },
      },
    );
  } finally {
    // Only the header wait is timed. The reader-gone listener stays: it is
    // what ends the upstream body when the browser closes the stream.
    clearTimeout(timer);
  }
}
