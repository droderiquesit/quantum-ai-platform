# 30. Advanced AI

> [Blueprint v4](README.md). Built today: statistical models and a boosted-stump learner; one hosted language model adapter, off by default. Authority: research and advice.

## Rule

Every method is compared with the dullest thing that could work. It is adopted if it wins on later data by more than its extra cost. The table is a judgement made on 2026-12-30 for **this** platform's tasks.

| Technology | Simpler rival | Use here | Verdict |
|---|---|---|---|
| Foundation models | Reading by a person | Read files, draft text | Adopt, through one gateway |
| Transformers, mixture-of-experts | n/a | Inside rented models; not a choice we make | n/a |
| Small language models | Fixed parser | Sorting mail, first extraction | Adopt |
| Open-source models, self-hosted models | Rented small model | Files that may not leave the house | Trial when a deal needs it |
| Multimodal AI | Typing by hand | Scans of tax returns and statements | Adopt, figures read twice |
| Financial language models, specialized domain models | General model with good examples | No measured gain found | Hold |
| Statistical forecasting | Last value | Sales and cash forecasts | Adopt; exists in the tree |
| Bayesian inference, probabilistic programming | Averages with ranges | Small samples, such as rates of customer loss | Trial, offline |
| Conformal prediction | Fixed margin | Honest ranges around forecasts | Adopt; simple arithmetic |
| Mathematical optimization | Enumerating options | Structure search, schedules | Adopt where options exceed a thousand |
| Causal AI | Before and after | [Document 09](09-Causal-Intelligence.md) | Trial |
| Graph neural networks | Joins | No large graph | Hold |
| World models | Scenario table | [Document 11](11-World-Models.md) | Watch |
| Neuro-symbolic AI | Rules plus a model | This design is a plain form of it: model reads, code decides | Adopt in that sense |
| Reinforcement learning, offline reinforcement learning, hierarchical reinforcement learning, multi-agent reinforcement learning | Fixed rules | Too few outcomes, costly mistakes | Reject for money; research only |
| Meta-learning, continual learning | Retrain on schedule | Little data | Hold |
| Active learning | Random sampling | Which documents a person should check | Adopt; one line of code |
| Evolutionary computation, genetic programming | Grid search | Strategy ideas; multiplies false finds | Research, every trial counted |
| Automated machine learning | One sensible model | Same risk | Hold |
| Formal software verification | Tests | The few functions that move money or grant authority | Trial, small |

## What language models may do here

| May | May not |
|---|---|
| Read a page and point to the figure | Compute the total |
| Draft a memo from claims | Add a claim without a source |
| Suggest an objection | Close one |
| Propose a rule | Change one |

Use deterministic calculations for authoritative financial balances, accounting, transactions and risk controls. A vendor benchmark reported four of six leading models inventing figures when a document was incomplete (S9). The design assumes this will happen and catches it: a figure without a matching place on the page is refused.

```mermaid
flowchart LR
  P[Page image and text] --> A[Model A: value + position]
  P --> B[Reading B]
  A & B --> C{Equal, and text at<br/>that position matches?}
  C -->|yes| K[Claim]
  C -->|no| H[Person]
  K --> T{Totals add up?}
  T -->|no| H
```

## Platforms and tools

| Tool | Verdict |
|---|---|
| Hugging Face | Hold as a source of open models; adapter exists |
| PyTorch, JAX | Offline research only; no training need today |
| vLLM, SGLang | Hold until a GPU is justified |
| Ollama, llama.cpp | Trial for confidential files on a small host |
| Ray, DeepSpeed | Reject; nothing to distribute |
| MLflow | Hold; trial registry covers it |
| LiteLLM | Assess as gateway; the in-tree one with hard budgets is preferred, since it sees every key and prompt |
| LangGraph, AutoGen, CrewAI | [Document 28](28-Agent-Orchestration.md) |
| Langfuse, Arize Phoenix | Assess in Version B. In A, every call is an event in our own log |
