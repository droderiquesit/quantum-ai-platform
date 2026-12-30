/**
 * `/portfolio/pnl`: what the paper book earned, in the platform's own figures.
 *
 * The failures these tests prevent:
 *
 * * a profit read as real money: the paper label and the basis sentence must
 *   stand beside the figures;
 * * a figure this page altered: the platform's decimal strings are asserted,
 *   grouping aside, including a loss keeping its sign;
 * * an unmeasured centre read as a zero: each is named as not measured;
 * * a refused report shown as a flat book: the platform's sentence appears and
 *   no figure does.
 *
 * The body is the shape `profit_and_loss` in `qip-api/src/routes.rs` returns,
 * asserted field by field in `qip-acceptance`'s `paper_workflow.rs`.
 */
import { expect, test } from "@playwright/test";
import { healthy, servePlatform } from "./support/platform";

const BASIS =
  "simulated fills, realised only, net of venue fees and of compute and model use at the cost router's tariff; open positions are not marked, and data licences are not charged; the live book confirms the profit and the fees, not the compute";

const row = (centre: string, net: string) => ({
  centre,
  net_profit: net,
  hit_rate: "0.5",
  cost_ratio: "0.25",
  peak_capital: "102900",
  drawdown: "41.5",
});

const PNL = {
  available: true,
  settlement: "simulated",
  posture: "PAPER TRADING",
  basis: BASIS,
  day: "2026-12-30",
  fills: 2,
  day_fills: 1,
  day_net_profit: "-41.5",
  day_costs: "12.25",
  total_realised: "2400",
  total_fees: "33.75",
  total_compute: "0.25",
  total_net_profit: "2366.00",
  windows: [
    { days: 1, rows: [row("firm", "-41.5"), row("systematic_alpha", "-41.5")] },
    { days: 7, rows: [row("firm", "2366.00"), row("systematic_alpha", "2366.00")] },
  ],
  unmeasured_centres: ["market_making", "commerce"],
  reconciled_with_book: true,
  ledger_digest: "a".repeat(64),
  attribution: { subject: "attribution", available: false, reason: "attribution is not exposed" },
} as const;

test("the simulated result is shown as served, labelled paper, with its basis and what it leaves out", async ({
  page,
}) => {
  await servePlatform(page, { ...healthy(), "/pnl": PNL });
  await page.goto("/portfolio/pnl");

  const result = page.getByTestId("pnl-result");
  await expect(result).toContainText("PAPER TRADING");
  await expect(result).toContainText(BASIS);
  await expect(result).toContainText("2,366.00");
  await expect(result).toContainText("33.75 in fees and 0.25 in compute");
  await expect(result).toContainText("-41.5");
  await expect(result.locator("tbody tr")).toHaveCount(4);
  await expect(result.locator("tbody tr").nth(2)).toContainText("7 days");
  await expect(page.getByTestId("pnl-unmeasured")).toContainText("Market making, Commerce");
  await expect(result).toContainText("attribution is not exposed");
});

test("a report the platform refused shows its reason and no figure", async ({ page }) => {
  const reason =
    "the daily report was refused, so no figure is shown: the event log gives 5 realised and the live book holds 6";
  await servePlatform(page, {
    ...healthy(),
    "/pnl": { subject: "pnl", available: false, reason },
  });
  await page.goto("/portfolio/pnl");

  await expect(page.getByText(reason)).toBeVisible();
  await expect(page.getByTestId("pnl-result")).toHaveCount(0);
});
