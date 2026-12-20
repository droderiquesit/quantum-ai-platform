/**
 * The commerce-receipt check's tests. Registered by `harness.test.mjs`.
 * Each test names the mutation of `ledger-receipt-check.mjs` that should fail it.
 */
import { test } from "node:test";
import assert from "node:assert/strict";
import { check, main, parsePostings, scaled } from "./ledger-receipt-check.mjs";

const closed = { USD: "0", "unit-widget": "0.000" };
const receipt = "7 debit 100 unit-widget\n";

// Mutation: fail (return held false and kind other than unmeasured) when no postings exist and the first test breaks.
test("before any receipt the check is UNMEASURED and exits 0", () => {
  assert.equal(check(closed, "no postings found").kind, "unmeasured");
  assert.equal(check(closed, "").kind, "unmeasured");
  assert.equal(check({}, "no postings found").kind, "unmeasured", "an unreadable books is not asked before a receipt");
  const files = { t: JSON.stringify(closed), p: "no postings found" };
  assert.equal(main(["--trial-balance", "t", "--postings", "p"], (f) => files[f]), 0);
});

// Mutation: count credits as receipts and the credit-only arm holds.
test("a debit into the inventory account with closed books holds", () => {
  const record = check(closed, receipt);
  assert.equal(record.held, true);
  assert.equal(record.receipts, 1);
  assert.equal(check(closed, "7 credit 100 unit-widget").kind, "unmeasured");
  assert.equal(check(closed, "7 debit 0 unit-widget").kind, "unmeasured", "a zero debit is not a receipt");
});

// Mutation: skip the per-unit zero test in check() and an open unit passes.
test("books that do not close in any unit fail, naming the unit", () => {
  const record = check({ USD: "0", "unit-widget": "5" }, receipt);
  assert.equal(record.kind, "books-open");
  assert.equal(record.held, false);
  assert.match(record.problems[0], /unit-widget does not close: 5/);
  const files = { t: JSON.stringify({ USD: "1" }), p: receipt };
  assert.equal(main(["--trial-balance", "t", "--postings", "p"], (f) => files[f]), 1);
});

// Mutation: treat an unreadable trial balance as closed.
test("a receipt with an unreadable or empty trial balance fails rather than passing", () => {
  assert.equal(check(null, receipt).kind, "malformed");
  assert.equal(check({}, receipt).kind, "malformed");
  const files = { p: receipt };
  const read = (f) => {
    if (!(f in files)) throw new Error("no such file");
    return files[f];
  };
  assert.equal(main(["--trial-balance", "missing", "--postings", "p"], read), 1);
});

// Mutation: skip the line pattern and a garbled line is read as no postings.
test("a posting line that is not a posting fails", () => {
  assert.equal(parsePostings("7 debit abc unit").error !== undefined, true);
  assert.equal(check(closed, "garbage").kind, "malformed");
  assert.equal(scaled("1e3"), null);
});
