/**
 * The deployed-ledger lineage check's tests. Registered by `harness.test.mjs`.
 * Each test names the mutation of `ledger-lineage-check.mjs` that should fail it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { check, judgeEvent, scaled } from "./ledger-lineage-check.mjs";

const digest = "a".repeat(64);
const event = (over = {}) => ({
  source: { cell: "london-1", session: 1, journal_sequence: 7, journal_digest: digest, order_id: "london-1-1", ...over.source },
  postings: over.postings ?? [
    { account: "trading:paper", direction: "debit", unit: "USD", amount: "1050.00" },
    { account: "position:XNYS:AAA", direction: "credit", unit: "USD", amount: "1050.00" },
  ],
  settlement_state: over.settlement_state,
});

test("a healthy export holds, and counts its events and orders", () => {
  const record = check([event(), event({ source: { order_id: "london-1-2", journal_sequence: 9 } })]);
  assert.equal(record.held, true);
  assert.equal(record.events, 2);
  assert.equal(record.orders, 2);
  assert.equal(record.walk, "ledger-only");
});

// Mutation: delete the empty-array branch in check() and a ledger that booked nothing passes.
test("an empty export fails rather than passing over zero events", () => {
  assert.equal(check([]).held, false);
});

// Mutation: drop the order_id test in judgeEvent and the blank order id passes.
test("an event with no order id fails at the first hop", () => {
  const problems = judgeEvent(event({ source: { order_id: "" } }), 0);
  assert.ok(problems.some((p) => p.includes("order_id")), problems.join("; "));
});

// Mutation: skip the digest pattern and a truncated digest passes.
test("a journal digest that is not a sha-256 fails", () => {
  assert.ok(judgeEvent(event({ source: { journal_digest: "abc" } }), 0).some((p) => p.includes("journal_digest")));
});

// Mutation: skip the balance loop and an unbalanced event passes.
test("postings that do not balance in a unit fail", () => {
  const problems = judgeEvent(event({ postings: [
    { account: "trading:paper", direction: "debit", unit: "USD", amount: "10" },
    { account: "position:XNYS:AAA", direction: "credit", unit: "USD", amount: "9.99" },
  ] }), 0);
  assert.ok(problems.some((p) => p.includes("do not balance")), problems.join("; "));
});

test("an unknown settlement state fails and a known one passes", () => {
  assert.ok(judgeEvent(event({ settlement_state: "lost" }), 0).some((p) => p.includes("settlement_state")));
  assert.deepEqual(judgeEvent(event({ settlement_state: "in_settlement" }), 0), []);
});

test("decimals compare exactly, with no float", () => {
  assert.equal(scaled("0.1") + scaled("0.2"), scaled("0.3"));
  assert.equal(scaled("1e3"), null);
});
