# 22. Value of information

> [Blueprint v4](README.md). Built today: a heuristic score in the curriculum code. Authority: gate for spending.

## The nine questions

| Question | How it is answered |
|---|---|
| What decision will improve? | Name it, with a date. No name, no purchase |
| What uncertainty will decrease? | The range before, and the range expected after |
| What information already exists? | Search claims first |
| How valuable is the additional knowledge? | Formula below |
| What does acquisition cost? | Money and owner hours |
| What does maintenance cost? | Repairs, reading, storage per month |
| How long will the information remain useful? | Days until it must be bought again |
| Is the information independently verifiable? | A second source, or marked as single |
| What is the expected incremental economic benefit? | The result of the formula, less costs |

## The arithmetic

Information has value only if it can change the choice.

```
value = chance the finding changes the decision
        x money saved or gained when it does
        - cost of getting it - cost of waiting
```

**Example.** Before paying $15,000 for a full earnings report, a $300 records check has, say, a 10% chance of killing the deal. Value = 0.10 x 15,000 - 300 = $1,200. Do it first. The 10% is an assumption, replaced by our own rate after 20 deals.

This is the reason for the order in [document 50](50-Financial-Due-Diligence.md): **cheap checks that kill come first.** The sorting rule is chance of killing divided by cost.

```mermaid
flowchart LR
  Q[Open question] --> C{Could any answer<br/>change the choice?}
  C -->|no| X[Do not ask]
  C -->|yes| V[Value less cost]
  V -->|negative| X
  V -->|positive| R[Rank by kill chance / cost]
  R --> G[Get it] --> U[Update, stop when<br/>choice is settled]
```

## Methods compared

| Method | Use here |
|---|---|
| Expected value of information | Main method. Simple form above |
| Bayesian experimental design | Same idea for experiments: choose the test that best separates two explanations |
| Information theory, entropy reduction, mutual information | Rank questions when no money value is known. A research tool, because less entropy does not mean more profit |
| Feature importance | A hint about which input a model uses. Not proof of value |
| Incremental predictive performance | For feeds: forecast score with and without the source on later data |

## Data sources

Every active source has a monthly line: cost, decisions served, score difference. Avoid acquiring unlimited amounts of low-value data: storage is cheap, but attention, repair and false patterns are not.

## Failure

Overconfident inputs. The estimated kill chance is itself a forecast and is scored ([08](08-Metacognition.md)).
