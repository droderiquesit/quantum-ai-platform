/**
 * The gateway's own tests: `node --test scripts/model-gateway.test.mjs`.
 *
 * Each test names the failure it prevents. The gateway is the one program
 * here that sends repository source to a third party, so what it refuses
 * matters more than what it does.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  METADATA_TOKEN_URL,
  PROVIDERS,
  chatCompletion,
  completionText,
  configure,
  inapplicable,
  metadataToken,
  probe,
  run,
  screenPayload,
  spent,
} from "./model-gateway.mjs";
import { GATEWAY_URL, gatewayCompletion } from "./model-gateway.mjs";
import { MAX_BODY_BYTES, createGatewayHandler, screenRequest } from "./model-gateway-service.mjs";

test("an empty completion is a refusal naming the finish reason, not an empty success", () => {
  // Premise: a non-empty completion is accepted as-is.
  assert.deepEqual(completionText({ choices: [{ message: { content: "x" } }] }), { ok: true, text: "x" });
  const out = completionText({
    choices: [{ finish_reason: "length", message: { content: "", reasoning: "…" } }],
    usage: { completion_tokens: 6000 },
  });
  assert.equal(out.ok, false);
  assert.ok(out.reason.includes("length") && out.reason.includes("6000"), out.reason);
});

test("an extra body is merged but may not override the model, messages or budget", () => {
  const good = configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "m", HF_TOKEN: "hf_x", ...budget, ALGORIK_WORKER_EXTRA_BODY: '{"chat_template_kwargs":{"enable_thinking":false}}' },
    () => "",
  );
  assert.deepEqual(good.extraBody, { chat_template_kwargs: { enable_thinking: false } });
  assert.deepEqual(good.problems, []);
  const bad = configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "m", HF_TOKEN: "hf_x", ...budget, ALGORIK_WORKER_EXTRA_BODY: '{"model":"other"}' },
    () => "",
  );
  assert.ok(bad.problems.some((p) => p.includes("may not set model")), JSON.stringify(bad.problems));
});

// Tests of the gateway's own behaviour hand it a list approving the pairs they
// use; the committed list approves no model, and the tests of that read the file.
const TEST_APPROVED = { schema: 1, providers: { huggingface: { models: ["org/model", "m"] }, vertex: { models: ["m", "org/model", "google/gemini-2.5-flash-lite"] } } };
const budget = { ALGORIK_WORKER_MAX_CALLS: "5", ALGORIK_WORKER_DAILY_CALLS: "50", ALGORIK_WORKER_MONTHLY_CALLS: "500", ALGORIK_WORKER_BUILD_CALLS: "50", ALGORIK_WORKER_TOOL_CALLS: "50" };

test("a hugging face token in a payload is refused by name, never sent", () => {
  // Premise: the shape is plausible for a real token and clean text passes.
  const token = `hf_${"A".repeat(34)}`;
  assert.deepEqual(screenPayload("fn main() {}"), []);
  const found = screenPayload(`configured with HF_TOKEN=${token}`);
  assert.ok(found.includes("Hugging Face token"), `found ${JSON.stringify(found)}`);
});

test("the huggingface preset fixes the base url and reads the vendor's own token variable from a file", () => {
  const config = configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", HF_TOKEN_FILE: "/run/secrets/hf", ...budget },
    (path) => {
      assert.equal(path, "/run/secrets/hf");
      return "hf_secret\n";
    },
  );
  assert.deepEqual(config.problems, []);
  assert.equal(config.baseUrl, PROVIDERS.huggingface.baseUrl);
  assert.equal(config.provider, "huggingface");
  assert.equal(config.apiKey, "hf_secret");
});

test("a preset and a disagreeing base url is refused rather than one silently winning", () => {
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_BASE_URL: "https://example.invalid",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN: "hf_x",
      ...budget,
    },
    () => "",
  );
  assert.ok(config.problems.some((p) => p.includes("disagrees")), JSON.stringify(config.problems));
});

test("without any credential the gateway is not configured, for the preset as for a custom provider", () => {
  for (const env of [
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", ...budget },
    { ALGORIK_WORKER_BASE_URL: "https://api.example", ALGORIK_WORKER_MODEL: "m", ...budget },
  ]) {
    const config = configure(env, () => "");
    assert.equal(config.apiKey, null);
    assert.ok(config.problems.some((p) => p.startsWith("no credential")), JSON.stringify(config.problems));
  }
});

test("a token file and a token variable both set is an ambiguity the gateway refuses", () => {
  const config = configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", HF_TOKEN_FILE: "/f", HF_TOKEN: "hf_x", ...budget },
    () => "hf_from_file",
  );
  assert.equal(config.apiKey, null);
  assert.ok(config.problems.some((p) => p.includes("both set")), JSON.stringify(config.problems));
});

test("an unknown provider name is refused rather than treated as custom", () => {
  const config = configure({ ALGORIK_WORKER_PROVIDER: "someone-else", ALGORIK_WORKER_MODEL: "m", ...budget }, () => "");
  assert.ok(config.problems.some((p) => p.includes("not a known provider")), JSON.stringify(config.problems));
});

test("the probe sends no authorization header and names the providers a model resolves to", async () => {
  const requests = [];
  const fetchImpl = async (url, init) => {
    requests.push({ url, init });
    return {
      ok: true,
      status: 200,
      json: async () => ({
        data: [{ id: "org/model", providers: [{ provider: "acme", status: "live", is_free: false }] }],
      }),
    };
  };
  const lines = [];
  const original = console.log;
  console.log = (line) => lines.push(line);
  let code;
  try {
    code = await probe({ provider: "huggingface", baseUrl: "https://router.example", model: "org/model" }, fetchImpl);
  } finally {
    console.log = original;
  }
  assert.equal(code, 0);
  assert.equal(requests.length, 1, "exactly one request");
  assert.equal(requests[0].url, "https://router.example/v1/models");
  assert.equal(requests[0].init.headers, undefined, "no headers at all, so no credential can be sent");
  assert.ok(lines.some((l) => l.includes("resolves to: acme")), JSON.stringify(lines));
});

test("the probe reports a model absent from the catalogue as a failure", async () => {
  const fetchImpl = async () => ({ ok: true, status: 200, json: async () => ({ data: [{ id: "other" }] }) });
  const original = console.log;
  console.log = () => {};
  let code;
  try {
    code = await probe({ provider: "huggingface", baseUrl: "https://router.example", model: "org/model" }, fetchImpl);
  } finally {
    console.log = original;
  }
  assert.equal(code, 1);
});

// --- the vertex preset (ADR 0102, slice step 3) ----------------------------

const VERTEX_BASE =
  "https://aiplatform.googleapis.com/v1/projects/algorik-platform-dev/locations/global/endpoints/openapi";
const vertex = {
  ALGORIK_WORKER_PROVIDER: "vertex",
  ALGORIK_WORKER_VERTEX_PROJECT: "algorik-platform-dev",
  ALGORIK_WORKER_MODEL: "google/gemini-2.5-flash-lite",
  ...budget,
};

/** A fetch that answers from a list and remembers what it was asked. */
function scripted(...answers) {
  const requests = [];
  const fetchImpl = async (url, init) => {
    requests.push({ url, init });
    return answers[requests.length - 1];
  };
  return { requests, fetchImpl };
}

const tokenAnswer = { ok: true, status: 200, json: async () => ({ access_token: "tok", token_type: "Bearer" }) };

test("the vertex preset fixes the base url to the project's global openapi endpoint and holds no key", () => {
  const config = configure(vertex, () => "");
  assert.deepEqual(config.problems, []);
  // The whole URL, not a fragment of it: `locations/global` is the only
  // place the model was observed answering, and a host or a location that
  // drifted would send source somewhere nobody read the terms of.
  assert.equal(config.baseUrl, VERTEX_BASE);
  assert.equal(config.chatPath, "/chat/completions");
  assert.equal(config.credential, "metadata");
  assert.equal(config.apiKey, null);
});

test("the vertex preset refuses a missing or malformed project id rather than building a url from it", () => {
  // Premise: the same environment with a good project is accepted.
  assert.deepEqual(configure(vertex, () => "").problems, []);
  for (const project of [undefined, "", "Algorik-Platform", "short", "ends-with-hyphen-", "a/locations/us", "algorik-platform-dev/../x"]) {
    const config = configure({ ...vertex, ALGORIK_WORKER_VERTEX_PROJECT: project }, () => "");
    assert.ok(
      config.problems.some((p) => p.startsWith("ALGORIK_WORKER_VERTEX_PROJECT is")),
      `project ${JSON.stringify(project)} was accepted: ${JSON.stringify(config.problems)}`,
    );
    assert.equal(config.baseUrl, undefined, `a url was built from ${JSON.stringify(project)}`);
  }
});

test("the vertex preset refuses every variable a key could arrive in, because its only credential is the metadata token", () => {
  // One variable at a time: a loop that set all four would pass with three
  // of them forgotten. A key file is in the list on purpose; that is what a
  // downloaded service-account key looks like from here.
  for (const name of ["ALGORIK_WORKER_API_KEY", "ALGORIK_WORKER_API_KEY_FILE", "GOOGLE_API_KEY", "GOOGLE_APPLICATION_CREDENTIALS"]) {
    const config = configure({ ...vertex, [name]: "x" }, () => "x");
    assert.ok(
      config.problems.some((p) => p.startsWith(`${name} is set`) && p.includes("takes no key")),
      `${name} was accepted: ${JSON.stringify(config.problems)}`,
    );
    assert.equal(config.apiKey, null);
  }
});

test("the vertex preset refuses a differing base url, and a refused project never lets that url through", () => {
  const disagreeing = configure({ ...vertex, ALGORIK_WORKER_BASE_URL: "https://example.invalid" }, () => "");
  assert.ok(disagreeing.problems.some((p) => p.includes("disagrees")), JSON.stringify(disagreeing.problems));
  assert.equal(disagreeing.baseUrl, VERTEX_BASE);
  // The hole a `preset ?? explicit` fallback opens: no project, so no preset
  // URL, so the environment's URL becomes the destination.
  const noProject = configure(
    { ...vertex, ALGORIK_WORKER_VERTEX_PROJECT: "", ALGORIK_WORKER_BASE_URL: "https://example.invalid" },
    () => "",
  );
  assert.equal(noProject.baseUrl, undefined);
  assert.ok(noProject.problems.some((p) => p.includes("disagrees")), JSON.stringify(noProject.problems));
});

test("the metadata token is asked for with the Metadata-Flavor header and a deadline", async () => {
  const { requests, fetchImpl } = scripted(tokenAnswer);
  assert.equal(await metadataToken(fetchImpl), "tok");
  assert.equal(requests.length, 1);
  assert.equal(
    requests[0].url,
    "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token",
  );
  assert.equal(requests[0].url, METADATA_TOKEN_URL);
  // Without the header the server answers 403; without the signal a machine
  // that is not Google's hangs here instead of refusing.
  assert.deepEqual(requests[0].init.headers, { "Metadata-Flavor": "Google" });
  assert.ok(requests[0].init.signal instanceof AbortSignal, "no deadline on the metadata request");
});

test("a metadata server that refuses or answers without a token is an error, never a blank bearer", async () => {
  // Premise: a good answer yields its token.
  assert.equal(await metadataToken(scripted(tokenAnswer).fetchImpl), "tok");
  await assert.rejects(metadataToken(scripted({ ok: false, status: 403 }).fetchImpl), /refused a token \(403\)/);
  for (const body of [{}, { access_token: "" }, { access_token: 7 }]) {
    await assert.rejects(
      metadataToken(scripted({ ok: true, status: 200, json: async () => body }).fetchImpl),
      /without an access_token/,
      `accepted ${JSON.stringify(body)}`,
    );
  }
});

test("a vertex chat call carries the metadata token to the preset's chat path with the configured model and max_tokens", async () => {
  const config = configure({ ...vertex, ALGORIK_WORKER_MAX_TOKENS: "321" }, () => "");
  assert.deepEqual(config.problems, []);
  const { requests, fetchImpl } = scripted(tokenAnswer, { ok: true, status: 200 });
  await chatCompletion(config, [{ role: "user", content: "hi" }], { fetchImpl, timeoutMs: 1000, approved: TEST_APPROVED });
  assert.deepEqual(
    requests.map((r) => r.url),
    [METADATA_TOKEN_URL, `${VERTEX_BASE}/chat/completions`],
  );
  assert.equal(requests[1].init.headers.authorization, "Bearer tok");
  assert.ok(requests[1].init.signal instanceof AbortSignal, "the caller's deadline did not reach the request");
  assert.deepEqual(JSON.parse(requests[1].init.body), {
    model: "google/gemini-2.5-flash-lite",
    max_tokens: 321,
    messages: [{ role: "user", content: "hi" }],
  });
});

test("the vertex preset refuses --probe and --check, which would ask a catalogue it lacks with a key it does not hold", () => {
  const keyless = configure(vertex, () => "");
  for (const flag of ["--probe", "--check"]) {
    assert.ok(inapplicable(keyless, [flag])?.startsWith("--probe and --check do not apply to vertex"), flag);
  }
  // Only those two, and only that preset: a task still runs, and the
  // keyless probe still works for the provider it was written for.
  assert.equal(inapplicable(keyless, ["--task", "task.json"]), null);
  const keyed = configure({ ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "m", HF_TOKEN_FILE: "/f", ...budget }, () => "t");
  assert.equal(inapplicable(keyed, ["--probe"]), null);
  assert.equal(inapplicable(keyed, ["--check"]), null);
});

test("a keyed provider's chat call is unchanged: its own key, the v1 path, and no metadata request", async () => {
  const config = configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", HF_TOKEN_FILE: "/f", ...budget },
    () => "from-file\n",
  );
  assert.deepEqual(config.problems, []);
  const { requests, fetchImpl } = scripted({ ok: true, status: 200 });
  await chatCompletion(config, [{ role: "user", content: "hi" }], { fetchImpl, approved: TEST_APPROVED });
  assert.equal(requests.length, 1, "a keyed provider asked the metadata server for something");
  assert.equal(requests[0].url, "https://router.huggingface.co/v1/chat/completions");
  assert.equal(requests[0].init.headers.authorization, "Bearer from-file");
  // No deadline was given, so none is set: the command line never had one.
  assert.equal(requests[0].init.signal, undefined);
  assert.equal(JSON.parse(requests[0].init.body).max_tokens, 4000);
});

// --- one request, one audit line (CICD-035), and the call ceiling (CICD-030) ---

/** A scratch directory: `task(body)` writes a task file, `lines()` reads the ledger back. */
function desk() {
  const dir = mkdtempSync(join(tmpdir(), "gateway-"));
  const ledger = join(dir, "ledger.jsonl");
  let n = 0;
  return {
    ledger,
    task(body) {
      const path = join(dir, `task-${n++}.json`);
      writeFileSync(path, JSON.stringify(body));
      return path;
    },
    lines: () =>
      readFileSync(ledger, "utf8")
        .split("\n")
        .filter(Boolean)
        .map((line) => JSON.parse(line)),
    remove: () => rmSync(dir, { recursive: true, force: true }),
  };
}

const keyed = (maxCalls) =>
  configure(
    { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", HF_TOKEN_FILE: "/f", ALGORIK_WORKER_MAX_CALLS: String(maxCalls), ALGORIK_WORKER_DAILY_CALLS: "50", ALGORIK_WORKER_MONTHLY_CALLS: "500", ALGORIK_WORKER_BUILD_CALLS: "50", ALGORIK_WORKER_TOOL_CALLS: "50" },
    () => "k",
  );
const goodTask = { task: "summarise the module", context: "fn main() {}", acceptance: "one paragraph", paths: ["notes.md"] };
const answer = (content) => ({
  ok: true,
  status: 200,
  json: async () => ({ choices: [{ message: { content } }], usage: { prompt_tokens: 3, completion_tokens: 2 } }),
});

test("every request leaves exactly one audit line naming the agent, the model and the decision, whether it was allowed or refused", async () => {
  // The failure: the ledger was written only when the provider answered, so
  // the gateway's refusals left no trace and a count of ledger lines was not
  // a count of requests.
  const d = desk();
  const token = `hf_${"A".repeat(34)}`;
  const answers = [answer("done"), { ok: false, status: 503, statusText: "busy" }, answer(""), "throw"];
  const requests = [];
  const fetchImpl = async (url, init) => {
    requests.push({ url, init });
    const next = answers[requests.length - 1];
    if (next === "throw") throw new Error("socket hang up");
    return next;
  };
  const as = (config, task, agent = "test-engineer") => run(config, d.task(task), { agent, fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });
  const config = keyed(3);
  // Premise: the configuration is one the gateway accepts, so every refusal
  // below is the one its request was built to draw.
  assert.deepEqual(config.problems, []);

  const codes = [
    await as(config, goodTask),
    await as(config, { ...goodTask, acceptance: "" }),
    await as(config, { ...goodTask, context: `configured with ${token}` }),
    await as(config, goodTask),
    await as(config, goodTask),
    await as(config, goodTask),
    await as(config, goodTask),
    await as(configure({ ALGORIK_WORKER_PROVIDER: "huggingface", HF_TOKEN_FILE: "/f", ...budget }, () => "k"), goodTask),
    // No agent named at all. `null`, because `undefined` would take the default.
    await as(config, goodTask, null),
  ];
  assert.deepEqual(codes, [0, 2, 4, 5, 6, 5, 3, 78, 78]);

  const lines = d.lines();
  assert.equal(lines.length, codes.length, "the number of audit lines is not the number of requests");
  assert.deepEqual(
    lines.map((line) => line.decision),
    [
      "allowed",
      "refused:task-contract",
      "refused:credential",
      "refused:provider",
      "refused:empty-completion",
      "failed:transport",
      "refused:budget",
      "refused:unconfigured",
      "refused:unconfigured",
    ],
  );
  assert.deepEqual(
    lines.map((line) => line.agent),
    [...Array(8).fill("test-engineer"), null],
    "a line does not name the agent that asked, or names one for the request that gave none",
  );
  assert.deepEqual(
    lines.map((line) => line.model),
    ["org/model", "org/model", "org/model", "org/model", "org/model", "org/model", "org/model", null, "org/model"],
  );
  // Only what reached the provider was sent, and the refused credential is
  // in neither the requests nor the ledger.
  assert.equal(requests.length, 4);
  assert.ok(!readFileSync(d.ledger, "utf8").includes(token), "the ledger holds the credential it refused to send");
  assert.deepEqual(lines[2].shapes, ["Hugging Face token"]);
  d.remove();
});

test("a spent call ceiling refuses the next task before anything is sent, and a refusal spends none of it", async () => {
  // The failure: a ceiling nothing ever exercised. Every other test hands the
  // gateway a budget as a fixture and none reaches it.
  const d = desk();
  const { requests, fetchImpl } = scripted(answer("one"), answer("two"));
  const as = (task) => run(keyed(1), d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // A refusal first: it is audited and it is not spend.
  assert.equal(await as({ ...goodTask, paths: "" }), 2);
  assert.equal(spent(d.ledger), 0, "a refused request was counted against the call ceiling");

  // Premise: with the ceiling unspent the call goes out.
  assert.equal(await as(goodTask), 0);
  assert.equal(requests.length, 1);
  assert.equal(spent(d.ledger), 1);

  assert.equal(await as(goodTask), 3, "a second call was made past a ceiling of one");
  assert.equal(requests.length, 1, "the refused call was sent anyway");
  assert.deepEqual(d.lines().at(-1).decision, "refused:budget");
  d.remove();
});

test("without a positive call ceiling the gateway is not configured, and a task run against it sends nothing", async () => {
  const base = { ALGORIK_WORKER_PROVIDER: "huggingface", ALGORIK_WORKER_MODEL: "org/model", HF_TOKEN_FILE: "/f", ALGORIK_WORKER_DAILY_CALLS: "50", ALGORIK_WORKER_MONTHLY_CALLS: "500", ALGORIK_WORKER_BUILD_CALLS: "50", ALGORIK_WORKER_TOOL_CALLS: "50" };
  const complaint = (config) => config.problems.filter((p) => p.startsWith("ALGORIK_WORKER_MAX_CALLS must be a positive number"));
  // Premise: a positive ceiling draws no complaint, so the complaint below is
  // about the ceiling and not about the rest of the fixture.
  assert.deepEqual(configure({ ...base, ALGORIK_WORKER_MAX_CALLS: "5" }, () => "k").problems, []);
  for (const value of [undefined, "0", "-1", "many"]) {
    const config = configure({ ...base, ...(value === undefined ? {} : { ALGORIK_WORKER_MAX_CALLS: value }) }, () => "k");
    assert.equal(complaint(config).length, 1, `a ceiling of ${value} was accepted`);

    const d = desk();
    const { requests, fetchImpl } = scripted(answer("sent"));
    assert.equal(await run(config, d.task(goodTask), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED }), 78);
    assert.equal(requests.length, 0, `a task was sent under a ceiling of ${value}`);
    d.remove();
  }
});

test("without a daily, a monthly, a build and a tool budget the gateway is not configured, and the first call against it is never sent", async () => {
  // R12-FINOPS-10140. The failure: these budgets were optional, an unset one
  // read as zero and zero as "no limit", so a gateway with a per-run ceiling
  // and nothing else spent without a calendar bound while looking configured.
  const full = {
    ALGORIK_WORKER_PROVIDER: "huggingface",
    ALGORIK_WORKER_MODEL: "org/model",
    HF_TOKEN_FILE: "/f",
    ALGORIK_WORKER_MAX_CALLS: "5",
    ALGORIK_WORKER_DAILY_CALLS: "50",
    ALGORIK_WORKER_MONTHLY_CALLS: "500",
    ALGORIK_WORKER_BUILD_CALLS: "50",
    ALGORIK_WORKER_TOOL_CALLS: "50",
  };
  // Premise: with every budget set the fixture draws no complaint at all.
  assert.deepEqual(configure(full, () => "k").problems, []);
  for (const variable of [
    "ALGORIK_WORKER_DAILY_CALLS",
    "ALGORIK_WORKER_MONTHLY_CALLS",
    "ALGORIK_WORKER_BUILD_CALLS",
    "ALGORIK_WORKER_TOOL_CALLS",
  ]) {
    for (const value of [undefined, "", "0", "-3", "lots"]) {
      const env = { ...full };
      if (value === undefined) delete env[variable];
      else env[variable] = value;
      const config = configure(env, () => "k");
      assert.deepEqual(
        config.problems.map((p) => p.split(" ")[0]),
        [variable],
        `${variable}=${JSON.stringify(value)} drew ${JSON.stringify(config.problems)}`,
      );

      const d = desk();
      const { requests, fetchImpl } = scripted(answer("sent"));
      assert.equal(await run(config, d.task(goodTask), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED }), 78);
      assert.equal(requests.length, 0, `the first call was sent with ${variable}=${JSON.stringify(value)}`);
      d.remove();
    }
  }
});

test("a ledger line the budget cannot read, or one written before refusals were recorded, counts as spent", () => {
  const d = desk();
  writeFileSync(
    d.ledger,
    [
      JSON.stringify({ at: "2026-09-01T00:00:00Z", task: "old", model: "m", ms: 1 }),
      "not json at all",
      JSON.stringify({ decision: "refused:budget", billed: false }),
      JSON.stringify({ decision: "allowed", billed: true }),
      "",
    ].join("\n"),
  );
  // Three: the legacy line, the unreadable one and the allowed one. Not four,
  // and not one.
  assert.equal(spent(d.ledger), 3);
  d.remove();
});

// --- daily, monthly, and work-type budgets (FINOPS-017) ---

test("a spent daily call budget refuses further calls today and is audited with the limit and usage", async () => {
  // The failure: the daily budget was never enforced, so an agent could make
  // unlimited model calls within a day as long as monthly and per-call ceilings held.
  const d = desk();
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN_FILE: "/f",
      ALGORIK_WORKER_MAX_CALLS: "100",
      ALGORIK_WORKER_BUILD_CALLS: "1000",
      ALGORIK_WORKER_TOOL_CALLS: "1000",
      ALGORIK_WORKER_MONTHLY_CALLS: "10000",
      ALGORIK_WORKER_DAILY_CALLS: "1",
    },
    () => "k",
  );
  assert.deepEqual(config.problems, []);

  const today = new Date().toISOString().split("T")[0];
  // Pre-populate ledger with one allowed call today
  writeFileSync(d.ledger, JSON.stringify({ at: `${today}T10:00:00Z`, decision: "allowed", billed: true, model: "org/model", agent: "test-engineer" }) + "\n");

  const { requests, fetchImpl } = scripted(answer("refused"));
  const as = (task) => run(config, d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // Second call today exceeds daily budget
  assert.equal(await as(goodTask), 3);
  assert.equal(requests.length, 0, "a daily-budget refusal sent a request anyway");
  const lastLine = d.lines().at(-1);
  assert.equal(lastLine.decision, "refused:daily-budget");
  assert.equal(lastLine.used, 1);
  assert.equal(lastLine.daily_max, 1);

  d.remove();
});

test("a spent monthly call budget refuses further calls this month and is audited with the limit and usage", async () => {
  // The failure: the monthly budget was never enforced, so an agent could make
  // unlimited calls within a month once daily ceilings rotated.
  const d = desk();
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN_FILE: "/f",
      ALGORIK_WORKER_MAX_CALLS: "100",
      ALGORIK_WORKER_BUILD_CALLS: "1000",
      ALGORIK_WORKER_TOOL_CALLS: "1000",
      ALGORIK_WORKER_DAILY_CALLS: "1000",
      ALGORIK_WORKER_MONTHLY_CALLS: "2",
    },
    () => "k",
  );
  assert.deepEqual(config.problems, []);

  const thisMonth = new Date().toISOString().substring(0, 7);
  // Pre-populate ledger with two allowed calls this month
  writeFileSync(
    d.ledger,
    [
      JSON.stringify({ at: `${thisMonth}-05T10:00:00Z`, decision: "allowed", billed: true, model: "org/model", agent: "test-engineer" }),
      JSON.stringify({ at: `${thisMonth}-15T14:00:00Z`, decision: "allowed", billed: true, model: "org/model", agent: "test-engineer" }),
    ].join("\n") + "\n",
  );

  const { requests, fetchImpl } = scripted(answer("refused"));
  const as = (task) => run(config, d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // Third call this month exceeds monthly budget
  assert.equal(await as(goodTask), 3);
  assert.equal(requests.length, 0, "a monthly-budget refusal sent a request anyway");
  const lastLine = d.lines().at(-1);
  assert.equal(lastLine.decision, "refused:monthly-budget");
  assert.equal(lastLine.used, 2);
  assert.equal(lastLine.monthly_max, 2);

  d.remove();
});

test("a spent build-type budget refuses further build-type calls and is audited with the limit and usage", async () => {
  // The failure: the build-type budget was never enforced, so the gateway did
  // not meter different call types separately as the platform intended.
  const d = desk();
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN_FILE: "/f",
      ALGORIK_WORKER_MAX_CALLS: "100",
      ALGORIK_WORKER_TOOL_CALLS: "1000",
      ALGORIK_WORKER_DAILY_CALLS: "1000",
      ALGORIK_WORKER_MONTHLY_CALLS: "10000",
      ALGORIK_WORKER_BUILD_CALLS: "1",
    },
    () => "k",
  );
  assert.deepEqual(config.problems, []);

  // Pre-populate ledger with one build-type call
  writeFileSync(d.ledger, JSON.stringify({ decision: "allowed", billed: true, model: "org/model", agent: "test-engineer", work_type: "build" }) + "\n");

  const { requests, fetchImpl } = scripted(answer("refused"));
  const as = (task) => run(config, d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // Second build-type call exceeds build budget
  assert.equal(await as({ ...goodTask, work_type: "build" }), 3);
  assert.equal(requests.length, 0, "a build-budget refusal sent a request anyway");
  const lastLine = d.lines().at(-1);
  assert.equal(lastLine.decision, "refused:build-budget");
  assert.equal(lastLine.used, 1);
  assert.equal(lastLine.build_max, 1);

  d.remove();
});

test("a spent tool-type budget refuses further tool-type calls and is audited with the limit and usage", async () => {
  // The failure: the tool-type budget was never enforced, so tool calls
  // were not metered separately from model and build calls.
  const d = desk();
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN_FILE: "/f",
      ALGORIK_WORKER_MAX_CALLS: "100",
      ALGORIK_WORKER_BUILD_CALLS: "1000",
      ALGORIK_WORKER_DAILY_CALLS: "1000",
      ALGORIK_WORKER_MONTHLY_CALLS: "10000",
      ALGORIK_WORKER_TOOL_CALLS: "1",
    },
    () => "k",
  );
  assert.deepEqual(config.problems, []);

  // Pre-populate ledger with one tool-type call
  writeFileSync(d.ledger, JSON.stringify({ decision: "allowed", billed: true, model: "org/model", agent: "test-engineer", work_type: "tool" }) + "\n");

  const { requests, fetchImpl } = scripted(answer("refused"));
  const as = (task) => run(config, d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // Second tool-type call exceeds tool budget
  assert.equal(await as({ ...goodTask, work_type: "tool" }), 3);
  assert.equal(requests.length, 0, "a tool-budget refusal sent a request anyway");
  const lastLine = d.lines().at(-1);
  assert.equal(lastLine.decision, "refused:tool-budget");
  assert.equal(lastLine.used, 1);
  assert.equal(lastLine.tool_max, 1);

  d.remove();
});

test("work-type-specific budgets do not block other work types: exhausting build does not block tool", async () => {
  // The failure: a build budget refusal blocked tool calls, contradicting the design
  // that build and tool budgets meter independently. Daily/monthly budgets still apply
  // to all types; work-type-specific budgets apply only to their type.
  const d = desk();
  const config = configure(
    {
      ALGORIK_WORKER_PROVIDER: "huggingface",
      ALGORIK_WORKER_MODEL: "org/model",
      HF_TOKEN_FILE: "/f",
      ALGORIK_WORKER_MAX_CALLS: "100",
      ALGORIK_WORKER_DAILY_CALLS: "1000",
      ALGORIK_WORKER_MONTHLY_CALLS: "10000",
      ALGORIK_WORKER_BUILD_CALLS: "1",
      ALGORIK_WORKER_TOOL_CALLS: "1",
    },
    () => "k",
  );
  assert.deepEqual(config.problems, []);

  // Pre-populate: one build call and one tool call, each budget at its limit
  writeFileSync(
    d.ledger,
    [
      JSON.stringify({ decision: "allowed", billed: true, model: "org/model", agent: "test-engineer", work_type: "build" }),
      JSON.stringify({ decision: "allowed", billed: true, model: "org/model", agent: "test-engineer", work_type: "tool" }),
    ].join("\n") + "\n",
  );

  const { requests, fetchImpl } = scripted(answer("ok"));
  const as = (task) => run(config, d.task(task), { agent: "test-engineer", fetchImpl, ledger: d.ledger, approved: TEST_APPROVED });

  // A second build call is refused, but a model call (no type-specific budget) should succeed
  assert.equal(await as({ ...goodTask, work_type: "build" }), 3);
  assert.equal(d.lines().at(-1).decision, "refused:build-budget");

  // Model call should be allowed: no build budget applies to it
  assert.equal(await as({ ...goodTask }), 0);
  assert.equal(requests.length, 1, "a model call was refused by a build-specific budget");

  d.remove();
});

// R12-SEC-9078 (owner decision 13 of 2026-11-29): the committed list approves
// the vertex preset and no model id, so until a reviewed commit adds one the
// gateway sends nothing. Each case below makes no request at all; the premise
// asserts the list says what the test relies on, so an edit that adds a model
// is a visible change to this test and not a silent one.
import { APPROVED_MODELS, unapprovedPair } from "./model-gateway.mjs";

const sentNothing = () => {
  const requests = [];
  return { requests, fetchImpl: async (url) => { requests.push(url); return answer("x"); } };
};

test("the committed approved list holds the vertex preset and no model id", () => {
  assert.ok(APPROVED_MODELS, "the committed list could not be read");
  assert.deepEqual(Object.keys(APPROVED_MODELS.providers), ["vertex"]);
  assert.deepEqual(APPROVED_MODELS.providers.vertex.models, []);
});

test("against the committed list no pair is sent: not a vertex model, not a keyed provider, not a custom base URL", async () => {
  const vertex = configure({ ALGORIK_WORKER_PROVIDER: "vertex", ALGORIK_WORKER_VERTEX_PROJECT: "some-project-1", ALGORIK_WORKER_MODEL: "google/gemini-2.5-flash-lite", ...budget }, () => "");
  const hf = keyed(5);
  const custom = configure({ ALGORIK_WORKER_BASE_URL: "https://example.invalid", ALGORIK_WORKER_MODEL: "m", ALGORIK_WORKER_API_KEY_FILE: "/f", ...budget }, () => "k");
  assert.deepEqual(vertex.problems, [], "premise: the vertex configuration is otherwise valid");
  assert.deepEqual(custom.problems, [], "premise: the custom configuration is otherwise valid");
  assert.equal(custom.provider, "custom", "premise: no provider means custom");
  for (const config of [vertex, hf, custom]) {
    const world = sentNothing();
    await assert.rejects(chatCompletion(config, [{ role: "user", content: "hi" }], { fetchImpl: world.fetchImpl }), /not approved|not an approved preset|not on the approved list/);
    assert.deepEqual(world.requests, [], `${config.provider} sent a request`);
  }
});

test("a custom base URL is refused even when its model is on a list, and a listed pair is sent", async () => {
  const listed = { schema: 1, providers: { vertex: { models: ["m"] }, custom: { models: ["m"] } } };
  const custom = configure({ ALGORIK_WORKER_BASE_URL: "https://example.invalid", ALGORIK_WORKER_MODEL: "m", ALGORIK_WORKER_API_KEY_FILE: "/f", ...budget }, () => "k");
  assert.match(unapprovedPair(custom, listed) ?? "", /custom base URL is refused/);
  const vertex = configure({ ALGORIK_WORKER_PROVIDER: "vertex", ALGORIK_WORKER_VERTEX_PROJECT: "some-project-1", ALGORIK_WORKER_MODEL: "m", ...budget }, () => "");
  assert.equal(unapprovedPair(vertex, listed), null, "premise: a listed pair is admitted");
  assert.match(unapprovedPair({ ...vertex, model: "other" }, listed) ?? "", /model 'other' is not approved/);
  assert.match(unapprovedPair(vertex, null) ?? "", /cannot be read, so nothing is sent/);
  assert.match(unapprovedPair({ ...vertex, provider: "constructor" }, listed) ?? "", /not an approved preset/);
});

// Against the committed list (no `approved` override) a refused pair is not a
// billed call. Before the screen in run(), chatCompletion's throw was audited
// as failed:transport with billed:true, so two refused tasks spent a two-call
// budget with no request sent. Mutation: delete the unapprovedPair screen in
// run(); the second run then reports exit 5 and the ledger holds billed lines.
test("a pair the committed list refuses sends nothing, is audited unbilled, and leaves the budget unspent", async () => {
  const d = desk();
  const world = sentNothing();
  const vertex = configure({ ALGORIK_WORKER_PROVIDER: "vertex", ALGORIK_WORKER_VERTEX_PROJECT: "some-project-1", ALGORIK_WORKER_MODEL: "m", ...budget, ALGORIK_WORKER_MAX_CALLS: "2" }, () => "");
  assert.deepEqual(vertex.problems, [], "premise: the configuration is otherwise valid");
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const code = await run(vertex, d.task(goodTask), { agent: "test-engineer", fetchImpl: world.fetchImpl, ledger: d.ledger });
    assert.equal(code, 78, `attempt ${attempt}`);
  }
  assert.deepEqual(world.requests, [], "a request was sent");
  const lines = d.lines();
  assert.equal(lines.length, 3, "premise: each refusal left one audit line");
  assert.ok(lines.every((l) => l.billed === false && l.decision === "refused:unapproved-pair"), JSON.stringify(lines));
  assert.equal(spent(d.ledger), 0, "refused attempts spent the call budget");
});

// ---- R12-SEC-9078: the gateway as the one service that can reach a model -----------

const SVC_APPROVED = { schema: 1, providers: { vertex: { models: ["google/gemini-2.5-flash-lite"] } } };
const SVC_BODY = (over = {}) =>
  JSON.stringify({ model: "google/gemini-2.5-flash-lite", messages: [{ role: "user", content: "hi" }], max_tokens: 100, ...over });
const reply = (status, body) => ({ ok: status < 300, status, json: async () => body, text: async () => JSON.stringify(body) });

function service(options = {}) {
  const calls = [];
  const audits = [];
  const handle = createGatewayHandler({
    project: "algorik-platform-dev",
    approved: SVC_APPROVED,
    audit: (record) => audits.push(record),
    fetchImpl: async (url, init = {}) => {
      calls.push({ url, init });
      if (String(url).startsWith("http://metadata.google.internal/")) return reply(200, { access_token: "tok" });
      return reply(200, { choices: [{ message: { content: "ok" } }] });
    },
    ...options,
  });
  return { handle, calls, audits };
}

test("the gateway service forwards an approved pair to the fixed Vertex endpoint and audits it without its content", async () => {
  const { handle, calls, audits } = service();
  const out = await handle("POST", "/v1/chat", SVC_BODY());
  assert.equal(out.status, 200);
  const vertex = calls.filter((c) => !String(c.url).startsWith("http://metadata.google.internal/"));
  assert.equal(vertex.length, 1, "premise: the approved pair is forwarded once");
  assert.equal(
    vertex[0].url,
    "https://aiplatform.googleapis.com/v1/projects/algorik-platform-dev/locations/global/endpoints/openapi/chat/completions",
  );
  assert.equal(audits.length, 1);
  assert.equal(audits[0].decision, "forwarded");
  assert.equal(audits[0].upstream_status, 200);
  assert.equal(audits[0].model, "google/gemini-2.5-flash-lite");
  assert.ok(!JSON.stringify(audits[0]).includes("hi\""), "the audit record carries no message content");
});

test("the gateway service refuses an unlisted model, a custom base URL and any stray field before a token is fetched or a byte leaves", async () => {
  const cases = [
    ["an unlisted model", SVC_BODY({ model: "google/gemini-3.1-pro-preview" }), 403, "refused_pair", /not approved/],
    ["a base_url", SVC_BODY({ base_url: "https://attacker.example" }), 400, "refused_shape", /base_url/],
    ["a baseUrl", SVC_BODY({ baseUrl: "https://attacker.example" }), 400, "refused_shape", /baseUrl/],
    ["a provider", SVC_BODY({ provider: "custom" }), 400, "refused_shape", /provider/],
    ["an extra body", SVC_BODY({ chat_template_kwargs: {} }), 400, "refused_shape", /chat_template_kwargs/],
    ["max_tokens above the ceiling", SVC_BODY({ max_tokens: 4001 }), 400, "refused_shape", /not clamped/],
    ["a message of the wrong shape", SVC_BODY({ messages: [{ role: "tool", content: "x" }] }), 400, "refused_shape", /role/],
    ["a body that is not JSON", "{", 400, "refused_shape", /not JSON/],
  ];
  for (const [why, body, status, decision, message] of cases) {
    const { handle, calls, audits } = service();
    const out = await handle("POST", "/v1/chat", body);
    assert.equal(out.status, status, why);
    assert.match(JSON.parse(out.body).error, message, why);
    assert.equal(calls.length, 0, `${why}: nothing was fetched or sent`);
    assert.equal(audits.length, 1, `${why}: a refusal is audited too`);
    assert.equal(audits[0].decision, decision, why);
  }
  // An empty approved list approves nothing, so the committed state refuses every model.
  const empty = service({ approved: { schema: 1, providers: { vertex: { models: [] } } } });
  assert.equal((await empty.handle("POST", "/v1/chat", SVC_BODY())).status, 403);
  assert.equal(empty.calls.length, 0);
  // Any other route or method, and an oversized body, are refused and audited.
  const other = service();
  assert.equal((await other.handle("GET", "/v1/chat", "")).status, 404);
  assert.equal((await other.handle("POST", "/v1/other", SVC_BODY())).status, 404);
  assert.equal((await other.handle("POST", "/v1/chat", "x".repeat(MAX_BODY_BYTES + 1))).status, 413);
  assert.equal(other.calls.length, 0);
  assert.equal(other.audits.length, 3);
});

test("the gateway service will not start on a project that is not a project id, and an upstream failure is a 502 on the record", async () => {
  assert.throws(() => createGatewayHandler({ project: "x/../y", approved: SVC_APPROVED }), /not a Google Cloud project id/);
  const { handle, audits } = service({
    fetchImpl: async () => {
      throw new Error("socket hang up");
    },
  });
  const out = await handle("POST", "/v1/chat", SVC_BODY());
  assert.equal(out.status, 502);
  assert.equal(audits[0].decision, "upstream_failed");
  assert.equal(screenRequest(SVC_BODY(), { maxTokensCeiling: 4000 }).ok, true);
});

test("a worker reaches the gateway only at a run.app address, with an identity token for that audience, and a refused pair never asks for a token", async () => {
  const URL_OK = "https://fleet-gateway-abc123-uk.a.run.app";
  assert.ok(GATEWAY_URL.test(URL_OK));
  for (const bad of ["http://fleet-gateway-abc123-uk.a.run.app", "https://attacker.example", "https://x.run.app.attacker.example", "https://run.app", ""]) {
    assert.ok(!GATEWAY_URL.test(bad), `${bad} is not a gateway address`);
  }
  const config = { provider: "vertex", model: "google/gemini-2.5-flash-lite", maxTokens: 50 };
  const seen = [];
  const fetchImpl = async (url, init = {}) => {
    seen.push({ url: String(url), init });
    return String(url).startsWith("http://metadata.google.internal/") ? { ok: true, status: 200, text: async () => "id-token\n" } : reply(200, {});
  };
  await gatewayCompletion(URL_OK, config, [{ role: "user", content: "hi" }], { fetchImpl, approved: SVC_APPROVED, timeoutMs: 1000 });
  assert.match(seen[0].url, /identity\?audience=https%3A%2F%2Ffleet-gateway-abc123-uk\.a\.run\.app$/);
  assert.equal(seen[1].url, `${URL_OK}/v1/chat`);
  assert.equal(seen[1].init.headers.authorization, "Bearer id-token");
  assert.deepEqual(Object.keys(JSON.parse(seen[1].init.body)).sort(), ["max_tokens", "messages", "model"]);

  seen.length = 0;
  await assert.rejects(gatewayCompletion("https://attacker.example", config, [], { fetchImpl, approved: SVC_APPROVED }), /not an https/);
  await assert.rejects(gatewayCompletion(URL_OK, { ...config, model: "other" }, [], { fetchImpl, approved: SVC_APPROVED }), /not approved/);
  await assert.rejects(gatewayCompletion(URL_OK, { ...config, provider: "custom" }, [], { fetchImpl, approved: SVC_APPROVED }), /custom base URL/);
  assert.equal(seen.length, 0, "a refusal asked for no token and sent nothing");
});

test("a forwarded request is audited as one parseable JSON line on stdout by default, and through the sink when one is given", async () => {
  const upstream = async (url) =>
    String(url).startsWith("http://metadata.google.internal/")
      ? reply(200, { access_token: "tok" })
      : reply(200, { choices: [{ message: { content: "ok" } }] });

  // The default sink: capture what reaches process.stdout.
  const written = [];
  const realWrite = process.stdout.write.bind(process.stdout);
  process.stdout.write = (chunk, ...rest) => {
    written.push(String(chunk));
    return typeof rest.at(-1) === "function" ? rest.at(-1)() : true;
  };
  try {
    const handle = createGatewayHandler({ project: "algorik-platform-dev", approved: SVC_APPROVED, fetchImpl: upstream });
    assert.equal((await handle("POST", "/v1/chat", SVC_BODY())).status, 200);
  } finally {
    process.stdout.write = realWrite;
  }
  const lines = written.join("").split("\n").filter((l) => l.includes("model_gateway_request"));
  assert.equal(lines.length, 1, "one audit line on stdout");
  const record = JSON.parse(lines[0]);
  assert.equal(record.event, "model_gateway_request");
  assert.equal(record.decision, "forwarded");
  assert.equal(record.upstream_status, 200);
  assert.equal(record.model, "google/gemini-2.5-flash-lite");
  assert.equal(typeof record.id, "string");

  // A given sink receives the same record shape, and the default is not also written.
  const sink = [];
  written.length = 0;
  process.stdout.write = (chunk) => {
    written.push(String(chunk));
    return true;
  };
  try {
    const handle = createGatewayHandler({ project: "algorik-platform-dev", approved: SVC_APPROVED, fetchImpl: upstream, audit: (r) => sink.push(JSON.parse(JSON.stringify(r))) });
    await handle("POST", "/v1/chat", SVC_BODY());
  } finally {
    process.stdout.write = realWrite;
  }
  assert.equal(sink.length, 1);
  assert.deepEqual([sink[0].event, sink[0].decision, sink[0].upstream_status], ["model_gateway_request", "forwarded", 200]);
  assert.ok(!written.join("").includes("model_gateway_request"), "a given sink replaces the default");
});
