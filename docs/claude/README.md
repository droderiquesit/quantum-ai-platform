# Working rules and agent workflow

- [Six-level system](SIX_LEVEL_SYSTEM.md) — how the rules, skills, agents and
  commands in `.claude/` fit together.
- [Autonomous delivery workflow](AUTONOMOUS_DELIVERY_WORKFLOW.md) — how a
  lane runs from brief to verified result.
- [Managed policy recommendations](managed-policy-recommendations.md) — policy
  recommendations kept with the workflow.
- [Cloud sessions](CLOUD_SESSIONS.md) — what a cloud session loads from this
  repository, how models and agents are limited, the tools that were
  evaluated, and the measurements.
- [Repository map](REPO_MAP.md) — the stack and the layout, with the command
  that recounts each figure.

The rules an agent must follow are in `.claude/rules/`. Architecture rules are
in `.claude/rules/architecture/`; domain constraints are in
`.claude/rules/domains/`.
