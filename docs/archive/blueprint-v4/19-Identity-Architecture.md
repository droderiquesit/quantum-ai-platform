# 19. Identity architecture

> [Blueprint v4](README.md). Built today: portal sign-in through Identity Platform and an access proxy; the API uses fixed bearer tokens with roles. Authority: grants set by the owner only.

## Who exists

| Kind | Example | Proves itself with | Lives |
|---|---|---|---|
| Person | Owner, later an accountant | Passkey | Session of hours |
| Service | API, deal desk, fetcher | Workload identity, or a local socket in Version A | Minutes |
| Agent run | One reading job | Token made for that run | Until the job ends |
| Outside party | Lender, buyer of a report | Link that expires, own sign-in | Days |

An agent never holds a person's token. If it acts for the owner, both names are written in the log.

## Approval strength

A session lets the owner read. A level 5 approval ([86](86-Autonomy-Authorization.md)) needs a fresh passkey touch bound to the text shown: the hash of what was approved is stored. A stolen session cannot approve.

```mermaid
sequenceDiagram
  participant O as Owner
  participant P as Portal
  participant A as API
  participant L as Event log
  O->>P: open approval
  P->>A: fetch text and hash
  A-->>P: text, hash, expiry
  O->>P: passkey on this hash
  P->>A: signed approval
  A->>A: same hash, not expired, right role?
  A->>L: approval with who, what, when
  A-->>P: accepted, or refused with reason
```

## Changes to what exists

1. Replace fixed bearer tokens with short sessions. The roles stay.
2. Add step-up approval above.
3. Add an `entity` claim, so that a company's bookkeeper sees one company.
4. Keep the rule that no downloaded service key exists.

Decisions combine role (what kind of act) and attributes (which entity, which deal, amount, time). Roles alone cannot say "only company B".

## Products compared

| Product | Verdict |
|---|---|
| Existing Google sign-in | Keep. Free at this size |
| Keycloak | Hold. A server to run for one user |
| OpenID Connect and OAuth | Use, as the standard for sign-in and for access to outside services |
| Workload identity | Adopt when anything runs in a cloud |

## Access reviews

Monthly: scopes granted against scopes used, accounts without activity, people who left. Unused rights are removed by default and the owner may object. Break-glass access is a sealed paper code. Its use sends an alert that cannot be switched off from the same account.

## Failure

Sign-in provider down: reading and approving stop, the platform keeps observing, and no act needs doing that cannot wait. Lost phone: second passkey on paper-backed hardware. The owner is ill: [document 92](92-Disaster-Recovery.md).
