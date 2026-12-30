# 65. Roll-up strategies

> [Blueprint v4](README.md). Built today: nothing. Authority: deferred; research only.

## The attraction and the trap

Small companies sell for lower multiples than large ones. In the third quarter of 2026 the averages were 2.30 times seller earnings below $1 million and 3.73 above (S3). Buying several at the first multiple and being valued at the second looks like free money.

Roll-up arithmetic for four equal companies earning $200,000 each:

| Line | USD |
|---|---:|
| Paid, 4 x 200,000 x 2.30 | 1,840,000 |
| Value of 800,000 at 3.73 | 2,984,000 |
| Apparent gain | 1,144,000 |
| Less a manager for each company that lost its owner, 4 x 100,000 a year, valued at 3.73 | -1,492,000 |
| Result | -348,000 |

The seller's earnings include the owner's own work. Once that work is paid for, the gain disappears unless overhead is truly shared. Many small roll-ups fail on this line. The figure for the manager is an assumption, and changing it to $50,000 turns the result positive. So the question to settle is a practical one: **can one manager run two of these?**

## Conditions before starting one

1. One company owned for at least 12 months with cover above 1.75.
2. A manager who has run two sites.
3. The same trade, the same software, less than two hours apart.
4. A written integration playbook that has worked once.
5. A lender who has agreed in writing to finance add-ons. Expansion purchases in the same six-digit industry code have a lower SBA cover test, 1.15 (S1). That makes them easier to finance and does not make them safer. This blueprint keeps its own 1.50.

## Debt stacking

Each purchase adds its own fixed payment, while bad quarters tend to arrive together, since the companies share a trade. The model therefore tests the group with every company down 15% in the same year. Independence is never assumed.

```mermaid
flowchart TB
  P[Platform company<br/>12 stable months] --> A1[Add-on 1]
  A1 --> H{Six months:<br/>books on time,<br/>cover holds?}
  H -->|yes| A2[Add-on 2]
  H -->|no| STOP[Stop and repair]
```

## Verdict

Deferred. The brief is right that repeated add-ons can create value. For a first-time buyer it is a phase 24 activity ([document 107](107-Implementation-Roadmap.md)), and building software for it now would be waste. The one thing kept warm is the add-on list in [document 64](64-Mergers-and-Acquisitions.md).
