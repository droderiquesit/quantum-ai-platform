# 85. Independent challenge

> [Blueprint v4](README.md). Built today: review roles for code; no challenge of decisions. Authority: can block a memo; cannot approve one.

## Why it is separate

The author of a conclusion protects it, and so does a model that has just argued for it. So the challenger gets the evidence and the question first, writes its own view, and only then sees the author's.

```mermaid
sequenceDiagram
  participant E as Evidence store
  participant C as Challenger
  participant A as Author's memo
  participant O as Owner
  E->>C: claims, no conclusion
  C->>C: own verdict and doubts
  A->>C: memo
  C->>O: differences, strongest objection first
  O->>A: answers required
  A-->>O: evidence, not words
  O->>O: decides, objections kept on record
```

## What it looks for

| Fault | Test |
|---|---|
| Incorrect assumptions | Change each by its plausible worst; does the verdict flip? |
| Hidden financial risks | Guarantees, leases, taxes, balloon payments, one customer |
| Statistical errors | Trials counted? Range shown? Later data? |
| AI hallucinations | Ten figures picked at random, traced to the page |
| Unreliable data | Single source, stale, seller-only |
| False profitability | Costs doubled; owner's hours priced; benchmark after tax |
| Unsupported acquisition valuations | Compare with debt capacity and with closed deals |
| Unrealistic financing assumptions | Lender's own rule read again, with its date |
| Inflated business synergies | Same ledger line claimed twice? Haircut applied? |
| Engineering regressions | Money cases rerun |
| Inappropriate investments, unnecessary expenses | What if we do nothing? Who used it last? |
| Excessive complexity | What could be removed with no one noticing? |

It must also offer alternative explanations for good news. High margins may be skill, or unpaid repairs.

## Independence, in layers

1. Other instructions, other evidence order. Weak.
2. Another vendor's model. Better.
3. Arithmetic by a second program. Strong.
4. **A person with something to lose or a licence**: accountant, lawyer, lender. Strongest, and required before any purchase.

The brief hopes that agents can check agents. They help and they share blind spots. Layer 4 cannot be replaced.

## Protection

Its instructions, test cases and access rules sit in the protected path. The agents it judges cannot read or change them. It has no budget line that others can cut, and "not challenged" blocks approval.

## Is it any good?

Each quarter five faults are planted in memos without telling it. Below four found, its instructions are revised by the owner. Objections are scored later: raised and right, raised and wrong, missed. A challenger that objects to everything is as useless as a silent one.
