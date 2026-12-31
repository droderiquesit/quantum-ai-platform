# 57. Investor discovery

> [Blueprint v4](README.md). Built today: nothing. Authority: research and drafts; no solicitation.

## The legal line comes first

Selling a share of a deal to passive investors is normally a securities offering. Whether the owner may advertise it, whom they may accept, and what must be filed depend on the exemption used. A securities lawyer chooses it **before** the first message goes out, because a wrong first message can remove the option.

Three consequences for the design:

1. The platform ranks and drafts. It never sends.
2. Drafts carry a legal status: not reviewed, reviewed, or approved for named recipients. Export is blocked below the last.
3. Anyone offered a success fee for finding investors is flagged for licence review (S7).

## Who might invest

| Type | What they look for | Fit for a first deal |
|---|---|---|
| People who know the owner | Trust | The realistic answer |
| Search fund investors | A full-time operator, recurring revenue, $1 million or more of earnings | Possible if the owner becomes the operator |
| Independent sponsors | Deal access; they bring investors | A partner rather than a source |
| Angel investors | Growth stories, usually not cash-flow purchases | Weak |
| Family offices, private equity firms, strategic investors, acquisition-focused investment groups | Size and a record | After the first success |
| Venture capital firms | Very large outcomes | No fit with small company purchases |

A federal proposal of September 2026 would widen who counts as an accredited investor. It is not final (S17). The registry stores the rule with a check date.

## What investors take

Published 2026 surveys report common independent sponsor terms near a 2% closing fee, a yearly fee of about 5% of the company's EBITDA, and a share of profit around 20%, usually rising in steps (S21). The model runs the owner's result after investors under low, base and high cases. In the [worked example](55-Acquisition-Financing.md), bringing in 45% investor equity raises cover from 1.50 to 2.73, and gives up most of the ownership to do it. The trade is safety against control.

**SBA interaction the brief misses:** non-controlling investors count toward at most half of the required equity together with standby notes (S2), and every owner must meet the citizenship rule. A structure valid for a conventional loan can be invalid for an SBA one.

## Drafts

Acquisition financing proposals, investment memorandums, investor presentations, and a question list for the investor. Each memorandum opens with how the investor could lose the money.

## Matching and registry

The same registry as [document 56](56-Lender-Discovery.md), with evidence of past deals required. An investor with no verifiable deal in the last three years is not shown. Personal facts about private individuals are not collected beyond what they publish for this purpose.

```mermaid
flowchart LR
  G[Funding gap from the model] --> LAW{Lawyer picks<br/>the exemption}
  LAW --> R[Rank registry]
  R --> DR[Draft memorandum]
  DR --> REV[Legal review]
  REV --> OWN[Owner sends to named people]
```
