#!/usr/bin/env python3
"""Monthly running-cost scenarios for Blueprint v4 (document 93).

Unit prices are list prices or stated assumptions, dated in document 112. The
script refuses a scenario that spends more than its budget. No revenue is
assumed anywhere.

    python3 -I docs/blueprint-v4/tools/opex.py
"""
from decimal import Decimal as D, ROUND_HALF_UP

# USD per million tokens (input, output), list prices read 2026-12-30.
SMALL = (D("0.10"), D("0.50"))    # short prompts, under 100K tokens
MID = (D("2"), D("10"))
LARGE = (D("4"), D("20"))
BATCH = D("0.5")                  # batch discount on both directions


def tokens(price, m_in, m_out, batch=False):
    cost = price[0] * D(str(m_in)) + price[1] * D(str(m_out))
    return cost * BATCH if batch else cost


def page(price, pages, batch=True):
    """Cost of reading `pages` pages at 1,000 tokens in, 200 out, twice."""
    m = D(pages) * 2 / 1000
    return tokens(price, m, m * D("0.2"), batch)


# Each scenario: (budget, [(line, fixed?, amount)]).
def scenarios():
    server_small, server_mid = D(12), D(45)
    return [
        (100, [("One small server, address, backups", True, server_small),
               ("Off-site encrypted backup", True, D(3)),
               ("Domain and mail", True, D(5)),
               ("Small model: triage, 100M in, 10M out", False, tokens(SMALL, 100, 10)),
               ("Mid model: research, 10M in, 2M out, batch", False, tokens(MID, 10, 2, True))]),
        (250, [("Server, backups, domain", True, D(22)),
               ("Small model: 200M in, 20M out", False, tokens(SMALL, 200, 20)),
               ("Mid model: 40M in, 6M out, batch", False, tokens(MID, 40, 6, True)),
               ("Large model: 5M in, 1M out", False, tokens(LARGE, 5, 1)),
               ("Court and registry records", False, D(40))]),
        (500, [("Server, managed copy of the database, backups", True, D(60)),
               ("Models, all sizes", False, tokens(SMALL, 400, 40)
                + tokens(MID, 60, 10, True) + tokens(LARGE, 10, 2)),
               ("Documents: 20,000 pages read twice", False, page(MID, 20_000)),
               ("Court, registry and one small paid feed", True, D(70))]),
        (1000, [("Two servers and database", True, D(120)),
                ("Models", False, tokens(SMALL, 600, 60)
                 + tokens(MID, 80, 12, True) + tokens(LARGE, 15, 3)),
                ("Documents: 40,000 pages", False, page(MID, 40_000)),
                ("Data subscriptions", True, D(180)),
                ("Accountant retainer, bookkeeping", True, D(150))]),
        (2500, [("Cloud runtime, database, monitoring", True, D(450)),
                ("Models", False, tokens(SMALL, 1500, 150)
                 + tokens(MID, 200, 30, True) + tokens(LARGE, 40, 6)),
                ("Data subscriptions", True, D(600)),
                ("Professional retainers", True, D(500))]),
        (5000, [("Cloud runtime with standby", True, D(1200)),
                ("Models", False, tokens(SMALL, 3000, 300)
                 + tokens(MID, 400, 60, True) + tokens(LARGE, 80, 12)),
                ("Data subscriptions", True, D(1000)),
                ("Professional retainers", True, D(1000))]),
        (10000, [("Cloud runtime, two regions", True, D(2600)),
                 ("Models", False, tokens(SMALL, 6000, 600)
                  + tokens(MID, 800, 120, True) + tokens(LARGE, 150, 25)),
                 ("Data subscriptions", True, D(2200)),
                 ("Professional retainers", True, D(1500))]),
    ]


def usd(x):
    return f"{D(x).quantize(D(1), ROUND_HALF_UP):,}"


def main():
    rows = []
    for budget, lines in scenarios():
        total = sum(a for _, _, a in lines)
        if total > budget:
            raise SystemExit(f"scenario {budget} spends {total}, over its budget")
        fixed = sum((a for _, f, a in lines if f), D(0))
        rows.append((budget, lines, total, fixed))
    print("| Budget | Planned spend | Fixed | Variable | Held back | "
          "12 months at the plan | Runway of a $6,000 reserve, months |")
    print("|---:|---:|---:|---:|---:|---:|---:|")
    for budget, _, total, fixed in rows:
        print(f"| ${budget:,} | ${usd(total)} | ${usd(fixed)} | ${usd(total - fixed)} | "
              f"${usd(budget - total)} | ${usd(total * 12)} | "
              f"{(D(6000) / total).quantize(D('0.1'))} |")
    print("\n| Budget | Line | Kind | USD a month |\n|---:|---|---|---:|")
    for budget, lines, _, _ in rows:
        for name, is_fixed, amount in lines:
            print(f"| ${budget:,} | {name} | {'fixed' if is_fixed else 'variable'} | {usd(amount)} |")
    print("\n| Break-even at 25% fixed-cost share | Net income needed a month |\n|---:|---:|")
    for budget, _, _, fixed in rows:
        print(f"| ${budget:,} | ${usd(fixed * 4)} |")
    print("\n| One unit of work | Tokens | Cost |\n|---|---|---:|")
    for name, cost in [
        ("Screen one listing (small model, 6K in, 1K out)", tokens(SMALL, "0.006", "0.001")),
        ("Desk memo on one company (mid model, 150K in, 15K out)", tokens(MID, "0.15", "0.015")),
        ("Read a 2,000-page data room twice (mid model, batch)", page(MID, 2000)),
        ("Challenge memo (large model, 200K in, 20K out)", tokens(LARGE, "0.2", "0.02")),
    ]:
        print(f"| {name} | as stated | ${cost.quantize(D('0.0001'))} |")


if __name__ == "__main__":
    main()
