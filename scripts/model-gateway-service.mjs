// The model gateway as a service (R12-SEC-9078, owner decision 33.270).
//
// One Cloud Run service holds the only identity with `roles/aiplatform.user`.
// A worker holds none: it asks this service, and this service decides.
// The failure prevented is a gateway that is only a library the caller can
// skip. `chatCompletion` refuses an unlisted pair, but a caller that holds the
// model-call right can build the Vertex request itself; moving the right here
// makes the gateway the only path that can reach a model at all, and a direct
// call from a worker fails at Google for want of a grant.
//
// What it refuses, each before a token is fetched or a byte leaves:
//   - any field but `model`, `messages` and `max_tokens`. A base URL, a
//     provider, an extra body or any other key is a claim about where or how
//     the request goes, and the destination here is fixed;
//   - a model that is not on scripts/fleet/approved-models.json for the
//     vertex preset (`unapprovedPair`), the empty list included;
//   - `max_tokens` above the service's own ceiling. Refused, not clamped;
//   - a body that is not whole JSON within MAX_BODY_BYTES.
// Every request, answered or refused, is recorded as one JSON line on
// standard output (Cloud Logging) without its content: who it asked for, how
// big it was, what the gateway decided and what Google said.
//
// Nothing in this file is billed or deployed by being imported.

import { createServer } from "node:http";
import { randomUUID } from "node:crypto";
import { fileURLToPath } from "node:url";
import { APPROVED_MODELS, GCP_PROJECT_ID, PROVIDERS, chatCompletion, unapprovedPair } from "./model-gateway.mjs";

export const MAX_BODY_BYTES = 256 * 1024;
export const GATEWAY_PROVIDER = "vertex";
const ALLOWED_FIELDS = new Set(["model", "messages", "max_tokens"]);
const ROLES = new Set(["system", "user", "assistant"]);

function refusal(status, reason) {
  return { status, body: JSON.stringify({ error: reason }), reason };
}

/** The fields of a request body this gateway will forward, or the refusal. */
export function screenRequest(raw, { maxTokensCeiling }) {
  let body;
  try {
    body = JSON.parse(raw);
  } catch {
    return refusal(400, "the body is not JSON");
  }
  if (body === null || typeof body !== "object" || Array.isArray(body)) return refusal(400, "the body must be a JSON object");
  const stray = Object.keys(body).filter((key) => !ALLOWED_FIELDS.has(key));
  if (stray.length > 0) {
    return refusal(
      400,
      `the field(s) ${stray.join(", ")} are not accepted; the gateway takes model, messages and max_tokens, ` +
        "and the destination is fixed (R12-SEC-9078)",
    );
  }
  if (typeof body.model !== "string" || body.model.trim() === "") return refusal(400, "model must be a non-empty string");
  if (!Array.isArray(body.messages) || body.messages.length === 0) return refusal(400, "messages must be a non-empty array");
  for (const message of body.messages) {
    if (message === null || typeof message !== "object" || !ROLES.has(message.role) || typeof message.content !== "string") {
      return refusal(400, "each message is { role: system|user|assistant, content: string }");
    }
  }
  const maxTokens = body.max_tokens ?? maxTokensCeiling;
  if (!Number.isInteger(maxTokens) || maxTokens <= 0) return refusal(400, "max_tokens must be a positive integer");
  if (maxTokens > maxTokensCeiling) {
    return refusal(400, `max_tokens ${maxTokens} is above this gateway's ceiling ${maxTokensCeiling}; ask for no more, it is not clamped`);
  }
  return { ok: true, model: body.model, messages: body.messages, maxTokens };
}

/**
 * The request handler, with everything it touches passed in so a test drives
 * it with no network. `audit` receives one record per request.
 */
export function createGatewayHandler({
  project,
  maxTokensCeiling = 4000,
  approved = APPROVED_MODELS,
  fetchImpl = fetch,
  audit = (record) => console.log(JSON.stringify(record)),
  upstreamTimeoutMs = 120_000,
  now = () => Date.now(),
} = {}) {
  if (!GCP_PROJECT_ID.test(project ?? "")) {
    throw new Error(`the gateway's project '${project}' is not a Google Cloud project id; it becomes part of the upstream URL`);
  }
  const baseUrl = PROVIDERS[GATEWAY_PROVIDER].baseUrlFor(project);
  const preset = PROVIDERS[GATEWAY_PROVIDER];

  return async function handle(method, path, raw) {
    const id = randomUUID();
    const started = now();
    const record = { event: "model_gateway_request", id, method, path, bytes: Buffer.byteLength(raw ?? ""), model: null, decision: null, upstream_status: null, ms: 0 };
    const finish = (result, decision) => {
      record.decision = decision;
      record.ms = now() - started;
      audit(record);
      return result;
    };
    if (method !== "POST" || path !== "/v1/chat") return finish(refusal(404, "POST /v1/chat is the one route"), "refused_route");
    if (Buffer.byteLength(raw ?? "") > MAX_BODY_BYTES) return finish(refusal(413, `the body is over ${MAX_BODY_BYTES} bytes`), "refused_size");
    const screened = screenRequest(raw ?? "", { maxTokensCeiling });
    if (!screened.ok) return finish(screened, "refused_shape");
    record.model = screened.model;
    const config = {
      provider: GATEWAY_PROVIDER,
      baseUrl,
      chatPath: preset.chatPath,
      credential: preset.credential,
      model: screened.model,
      maxTokens: screened.maxTokens,
      extraBody: {},
    };
    const unapproved = unapprovedPair(config, approved);
    if (unapproved) return finish(refusal(403, unapproved), "refused_pair");
    try {
      const upstream = await chatCompletion(config, screened.messages, { fetchImpl, timeoutMs: upstreamTimeoutMs, approved });
      record.upstream_status = upstream.status;
      return finish({ status: upstream.status, body: await upstream.text() }, "forwarded");
    } catch (cause) {
      return finish(refusal(502, `the model call failed: ${cause?.message ?? cause}`), "upstream_failed");
    }
  };
}

/** The node:http server around a handler. */
export function createGatewayServer(handle) {
  return createServer((req, res) => {
    const chunks = [];
    let size = 0;
    let over = false;
    req.on("data", (chunk) => {
      size += chunk.length;
      if (size > MAX_BODY_BYTES) over = true;
      else chunks.push(chunk);
    });
    req.on("end", async () => {
      const raw = over ? "x".repeat(MAX_BODY_BYTES + 1) : Buffer.concat(chunks).toString("utf8");
      const result = await handle(req.method, req.url, raw);
      res.writeHead(result.status, { "content-type": "application/json" });
      res.end(result.body);
    });
  });
}

// Only the entry point listens; a test imports the functions above. The
// project is the service's own, from its environment, and is not accepted
// from a request.
if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const project = process.env.ALGORIK_WORKER_VERTEX_PROJECT;
  const port = Number(process.env.PORT ?? 8080);
  const ceiling = Number(process.env.GATEWAY_MAX_TOKENS ?? 4000);
  if (!Number.isInteger(port) || port <= 0 || !Number.isInteger(ceiling) || ceiling <= 0) {
    console.error("refused: PORT and GATEWAY_MAX_TOKENS must be positive integers");
    process.exit(78);
  }
  try {
    createGatewayServer(createGatewayHandler({ project, maxTokensCeiling: ceiling })).listen(port);
  } catch (cause) {
    console.error(`refused: ${cause.message}`);
    process.exit(78);
  }
}
