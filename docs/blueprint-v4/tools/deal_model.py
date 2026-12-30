#!/usr/bin/env python3
"""Reference acquisition model for Blueprint v4 (documents 49, 55, 58, 72).

Every figure those documents print is copied from this script's output, so a
reader can rerun it instead of trusting the prose. The target company is
INVENTED. The market inputs are named beside their source in document 112.

Money is Decimal. Nothing here reads the network or the environment.

    python3 -I docs/blueprint-v4/tools/deal_model.py
"""
from decimal import Decimal as D, ROUND_HALF_UP, getcontext

getcontext().prec = 28
CENT = D("0.01")


def usd(x):
    return f"{x.quantize(D(1), ROUND_HALF_UP):,}"


def payment(principal, annual_rate, years):
    """Level monthly payment on an amortising loan."""
    if principal < 0 or annual_rate < 0 or years <= 0:
        raise ValueError("principal and rate must be >= 0, and years > 0")
    n = years * 12
    if annual_rate == 0:
        return principal / n
    r = annual_rate / 12
    return principal * r / (1 - (1 + r) ** (-n))


def principal_for(annual_service, annual_rate, years):
    """The loan a given annual debt service can carry."""
    return annual_service / (payment(D(1), annual_rate, years) * 12)


# --- the invented target ----------------------------------------------------
REVENUE = D(2_400_000)
SDE_REPORTED = D(640_000)        # what the listing says
ADDBACKS_REJECTED = D(60_000)    # seller adjustments with no evidence
MANAGER_COST = D(150_000)        # market pay for the owner's job, loaded
CAPEX = D(30_000)                # maintenance capital spending
CONTRIBUTION = D("0.45")         # share of lost revenue that hits cash flow
TOP_CUSTOMER = D("0.18")         # largest customer's share of revenue
FIXED_COSTS = D(900_000)

# --- market inputs (document 112 gives the sources) --------------------------
ASK_MULTIPLE = D("3.73")         # average SDE multiple, sales over $1m, Q3 2026
RATE = D("0.1025")               # 7(a) variable cap over $350k at prime 7.25%
YEARS = 10
DSCR_LENDER = D("1.25")          # SOP 50 10 8.1 floor for most acquisitions
DSCR_POLICY = D("1.50")          # this blueprint's own floor, base case
CLOSING = D(75_000)              # diligence, legal, lender costs: an estimate
GUARANTEED = D("0.75")           # share of a 7(a) loan over $150k that is guaranteed
WORKING_CAPITAL = D(150_000)

EBITDA = SDE_REPORTED - ADDBACKS_REJECTED - MANAGER_COST
CFADS = EBITDA - CAPEX           # before the owner's income tax


def stress_cases():
    """Annual cash flow available for debt service, by scenario."""
    lost = REVENUE * TOP_CUSTOMER * CONTRIBUTION
    return [
        ("Base, verified", CFADS, D(0)),
        ("Revenue down 10%", CFADS - REVENUE * D("0.10") * CONTRIBUTION, D(0)),
        ("Revenue down 20%", CFADS - REVENUE * D("0.20") * CONTRIBUTION, D(0)),
        ("Largest customer leaves", CFADS - lost, D(0)),
        ("Rates up 3 points", CFADS, D("0.03")),
        ("Fixed costs up 8%", CFADS - FIXED_COSTS * D("0.08"), D(0)),
        ("Revenue down 10% and rates up 2 points",
         CFADS - REVENUE * D("0.10") * CONTRIBUTION, D("0.02")),
    ]


def guaranty_fee(loan):
    """FY2027 upfront 7(a) fee, for terms over 12 months. It is charged on the
    guaranteed part, and buyers forget it."""
    part = loan * GUARANTEED
    if loan <= D(150_000):
        return part * D("0.02")
    if loan <= D(700_000):
        return part * D("0.03")
    million = D(1_000_000)
    return min(part, million) * D("0.035") + max(part - million, D(0)) * D("0.0375")


def total_need(price, bank_share):
    """Price, costs and the fee on a loan that itself helps pay the fee."""
    base = price + CLOSING + WORKING_CAPITAL
    need = base
    for _ in range(60):
        need = base + guaranty_fee(need * bank_share)
    return need


def structures(price):
    """Sources of money at one price. Each: total need, name, debt tranches
    (principal, rate, years, floating), standby note, buyer cash, investors.
    The first tranche of a bank structure is a 7(a) loan and pays the fee."""
    plans = [
        ("Conventional, 10% buyer cash", "0.90", [], "0", "0.10", "0"),
        ("5% buyer cash, 5% seller note on full standby", "0.90", [], "0.05", "0.05", "0"),
        ("Bank 65%, seller note 25%, cash 10%", "0.65", [("0.25", "0.07", 7)], "0", "0.10", "0"),
        ("Seller-financed 60%, cash 40%", "0", [("0.60", "0.07", 7)], "0", "0.40", "0"),
        ("Investor-backed: bank 50%, investors 45%, buyer 5%", "0.50", [], "0", "0.05", "0.45"),
        ("All equity", "0", [], "0", "1", "0"),
    ]
    out = []
    for name, bank, notes, standby, cash, investors in plans:
        need = total_need(price, D(bank))
        tranches = [(need * D(bank), RATE, YEARS, True)] if D(bank) else []
        tranches += [(need * D(s), D(r), y, False) for s, r, y in notes]
        out.append((need, name, tranches, need * D(standby), need * D(cash),
                    need * D(investors)))
    return out


def service(tranches, bump=D(0)):
    return sum((payment(p, r + (bump if floating else D(0)), y) * 12
                for p, r, y, floating in tranches), D(0))


def ratio(cash, debt):
    return "n/a" if debt == 0 else f"{(cash / debt).quantize(CENT, ROUND_HALF_UP)}"


def max_price(cash, floor, debt_share=D("0.90")):
    """Highest price whose bank debt meets `floor`, when the bank funds
    `debt_share` of price, closing costs and working capital."""
    debt = principal_for(cash / floor, RATE, YEARS)
    return debt / debt_share - guaranty_fee(debt) - CLOSING - WORKING_CAPITAL


def main():
    ask = SDE_REPORTED * ASK_MULTIPLE
    print("## Earnings\n")
    print("| Line | USD |\n|---|---:|")
    for name, value in [
        ("Seller's discretionary earnings, as listed", SDE_REPORTED),
        ("Less add-backs with no evidence", -ADDBACKS_REJECTED),
        ("Less a manager to replace the owner", -MANAGER_COST),
        ("Verified EBITDA", EBITDA),
        ("Less maintenance capital spending", -CAPEX),
        ("Cash flow available for debt service", CFADS),
    ]:
        print(f"| {name} | {usd(value)} |")

    print("\n## Price\n")
    print("| Test | Price, USD | Times verified EBITDA |\n|---|---:|---:|")
    prices = [
        (f"Listing at {ASK_MULTIPLE}x reported earnings", ask),
        ("Most the bank test allows (1.25 cover)", max_price(CFADS, DSCR_LENDER)),
        ("Most this blueprint allows (1.50 cover)", max_price(CFADS, DSCR_POLICY)),
    ]
    worst_name, worst_cash, _ = min(stress_cases(), key=lambda c: c[1])
    prices.append((f"Still 1.00 cover after \"{worst_name.lower()}\"",
                   max_price(worst_cash, D(1))))
    for name, price in prices:
        print(f"| {name} | {usd(price)} | {(price / EBITDA).quantize(CENT)}x |")

    policy = max_price(CFADS, DSCR_POLICY)
    for label, price in [("At the asking price", ask),
                         ("At the 1.50-cover price", policy)]:
        print(f"\n## {label}: {usd(price)}\n")
        print("| Structure | Total need | Debt | Buyer cash | Investor equity | Monthly debt "
              "service | Cover | Cash after debt, year | Worst stressed cover |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for need, name, tranches, standby, cash, investors in structures(price):
            debt = sum((t[0] for t in tranches), D(0)) + standby
            due = service(tranches)
            worst = min(((c / service(tranches, b)) for _, c, b in stress_cases()),
                        default=D(0)) if tranches else None
            print(f"| {name} | {usd(need)} | {usd(debt)} | {usd(cash)} | {usd(investors)} | "
                  f"{usd(due / 12)} | {ratio(CFADS, due)} | {usd(CFADS - due)} | "
                  f"{'n/a' if worst is None else worst.quantize(CENT)} |")

    print("\n## Stress on the conventional structure\n")
    print("| Scenario | Cash flow | Cover at the ask | Cover at the 1.50 price | "
          "Months the $150,000 reserve lasts at the ask |")
    print("|---|---:|---:|---:|---:|")
    ask_debt = structures(ask)[0][2]
    pol_debt = structures(policy)[0][2]
    for name, cash, bump in stress_cases():
        a, p = service(ask_debt, bump), service(pol_debt, bump)
        gap = a - cash
        months = "no shortfall" if gap <= 0 else str(
            (WORKING_CAPITAL / (gap / 12)).quantize(D("0.1")))
        print(f"| {name} | {usd(cash)} | {ratio(cash, a)} | {ratio(cash, p)} | {months} |")

    print("\n## Debt that one dollar of cash flow carries\n")
    print("| Rate | At 1.25 cover | At 1.50 cover |\n|---|---:|---:|")
    for r in ("0.0825", "0.1025", "0.1325"):
        print(f"| {D(r) * 100:.2f}% | {principal_for(1 / DSCR_LENDER, D(r), 10).quantize(CENT)} "
              f"| {principal_for(1 / DSCR_POLICY, D(r), 10).quantize(CENT)} |")


def self_test():
    # Published amortisation check: $100,000 at 6% over 30 years is $599.55.
    assert payment(D(100_000), D("0.06"), 30).quantize(CENT) == D("599.55")
    assert payment(D(1200), D(0), 1) == D(100)
    back = principal_for(payment(D(500_000), RATE, 10) * 12, RATE, 10)
    assert abs(back - D(500_000)) < CENT
    # The price solver and the cover ratio must agree with each other.
    price = max_price(CFADS, DSCR_LENDER)
    due = service(structures(price)[0][2])
    assert abs(CFADS / due - DSCR_LENDER) < D("0.0001")
    for need, name, tranches, standby, cash, investors in structures(D(1_000_000)):
        total = sum((t[0] for t in tranches), D(0)) + standby + cash + investors
        assert abs(total - need) < CENT, f"{name}: sources do not equal uses"
        bank = sum((t[0] for t in tranches if t[3]), D(0))
        uses = D(1_000_000) + CLOSING + WORKING_CAPITAL + (guaranty_fee(bank) if bank else 0)
        assert abs(uses - need) < CENT, f"{name}: the fee is not covered"
    # The published example: a $700,000 loan pays $15,750, and $700,001 pays $18,375.
    assert guaranty_fee(D(700_000)) == D(15_750)
    assert guaranty_fee(D(700_001)).quantize(D(1)) == D(18_375)


if __name__ == "__main__":
    self_test()
    main()
