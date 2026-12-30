"use client";

import { Chip, Freshness } from "@/components/data/Bits";
import { Kpi, KpiRow } from "@/components/data/Kpi";
import { Panel, PanelBody, PanelHead, TableWell } from "@/components/data/Panel";
import { ResourceView, UnavailableBlock } from "@/components/data/States";
import { platform } from "@/lib/api/client";
import type { Portfolio, ProfitAndLoss } from "@/lib/api/types";
import { formatCount, formatDecimal } from "@/lib/format";
import { useResource } from "@/lib/hooks/useResource";

/** `systematic_alpha` as a person would write it. */
function centreName(centre: string): string {
  const words = centre.replace(/_/g, " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * What the paper book earned.
 *
 * Every figure is the platform's own decimal string: this page adds nothing,
 * rounds nothing and draws no curve. The platform refuses to serve a figure at
 * all when its event log and its live book disagree, and that refusal renders
 * here in its words. What is not measured (six profit centres, attribution) is
 * listed as not measured, because an omitted line would read as a zero.
 */
export default function PnlPage() {
  const portfolio = useResource<Portfolio>(platform.portfolio, {
    key: "pnl-portfolio",
    label: "GET /portfolio",
    intervalMs: 15_000,
  });
  const pnl = useResource<ProfitAndLoss>(platform.pnl, {
    key: "pnl",
    label: "GET /pnl",
    intervalMs: 30_000,
  });

  return (
    <div className="flex flex-col gap-3 p-3">
      <Panel>
        <PanelHead
          title="The book the question is about"
          meta={<Freshness resource={portfolio} name="portfolio" />}
          actions={<Chip>GET /api/v1/portfolio</Chip>}
        />
        <PanelBody>
          <ResourceView resource={portfolio} loadingRows={2}>
            {(data) => (
              <KpiRow>
                <Kpi label="Proposals" value={formatCount(data.proposals)} note="staged by the loop" />
                <Kpi label="Orders" value={formatCount(data.orders)} note="all states" />
                <Kpi label="Fills" value={formatCount(data.fills)} note="recorded by this process" />
                <Kpi
                  label="Execution posture"
                  value={data.paper_only ? "PAPER TRADING" : "LIVE FILLS PRESENT"}
                  tone={data.paper_only ? "ok" : "bad"}
                  note="whether any fill came from a real venue"
                />
              </KpiRow>
            )}
          </ResourceView>
        </PanelBody>
      </Panel>

      <Panel>
        <PanelHead
          title="Simulated profit and loss"
          meta={<Freshness resource={pnl} name="P&L" />}
          actions={<Chip>GET /api/v1/pnl</Chip>}
        />
        <PanelBody>
          <ResourceView resource={pnl} loadingRows={3}>
            {(data) => (
              <div className="flex flex-col gap-3" data-testid="pnl-result">
                <p className="text-[12px] leading-relaxed text-[color:var(--color-ink-dim)]">
                  <span className="chip mr-2" data-tone="ok">
                    {data.posture}
                  </span>
                  {data.basis}.
                </p>
                <KpiRow>
                  <Kpi
                    label="Net profit, all time"
                    value={formatDecimal(data.total_net_profit)}
                    note={`${formatDecimal(data.total_realised)} realised, less ${formatDecimal(data.total_fees)} in fees and ${formatDecimal(data.total_compute)} in compute`}
                  />
                  <Kpi
                    label={`Net profit, ${data.day}`}
                    value={formatDecimal(data.day_net_profit)}
                    note={`UTC day; ${formatCount(data.day_fills)} fill(s), ${formatDecimal(data.day_costs)} in costs`}
                  />
                  <Kpi label="Fills booked" value={formatCount(data.fills)} note="every one simulated" />
                </KpiRow>
                <TableWell maxHeight="none" label="Profit by window and centre">
                  <table className="dt">
                    <thead>
                      <tr>
                        <th scope="col">Window</th>
                        <th scope="col">Centre</th>
                        <th scope="col" className="n">
                          Net profit
                        </th>
                        <th scope="col" className="n">
                          Drawdown
                        </th>
                        <th scope="col" className="n">
                          Peak capital
                        </th>
                        <th scope="col" className="n">
                          Hit rate
                        </th>
                        <th scope="col" className="n">
                          Cost ratio
                        </th>
                      </tr>
                    </thead>
                    <tbody>
                      {data.windows.flatMap((window) =>
                        window.rows.map((row) => (
                          <tr key={`${window.days}-${row.centre}`}>
                            <td>{window.days === 1 ? "1 day" : `${window.days} days`}</td>
                            <td>{centreName(row.centre)}</td>
                            <td className="n">{formatDecimal(row.net_profit)}</td>
                            <td className="n">{formatDecimal(row.drawdown)}</td>
                            <td className="n">{formatDecimal(row.peak_capital)}</td>
                            <td className="n">{formatDecimal(row.hit_rate)}</td>
                            <td className="n">{formatDecimal(row.cost_ratio)}</td>
                          </tr>
                        )),
                      )}
                    </tbody>
                  </table>
                </TableWell>
                <p
                  className="text-[12px] leading-relaxed text-[color:var(--color-ink-dim)]"
                  data-testid="pnl-unmeasured"
                >
                  Not measured here, which is not zero: {data.unmeasured_centres.map(centreName).join(", ")}.
                </p>
                <UnavailableBlock
                  subject={data.attribution.subject}
                  reason={data.attribution.reason}
                />
              </div>
            )}
          </ResourceView>
        </PanelBody>
      </Panel>
    </div>
  );
}
