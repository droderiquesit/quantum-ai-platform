# 88. Network architecture

> [Blueprint v4](README.md). Built today: private network and single egress proxy designed, never applied. Authority: none.

## Version A

| Direction | Rule |
|---|---|
| In | One port, TLS, through the access proxy. No open administration port; maintenance through a private tunnel |
| Out | Only the outbound proxy, which holds a list of named hosts per process |
| Between processes | Local sockets. The mail reader cannot reach the books |
| To owned companies | None. Exports are collected by read-only accounts |

```mermaid
flowchart LR
  I((Internet)) -->|443| AP[Access proxy]
  AP --> W[Portal and API]
  W -->|socket| D[Deal desk]
  R[Mail reader] -->|socket, claims only| D
  D -->|socket| G[Model gateway]
  R --> E[Outbound proxy]
  G --> E
  E -->|named hosts only| I
  BK[Books] --- W
  R -. blocked .- BK
```

The outbound list is the strongest single control against stolen data and injected instructions: what cannot be reached cannot receive a file. It has about ten entries. Adding one is a level 4 change that names the reason.

## Kept from the existing design

One Envoy proxy as the only way out with TLS there; health checks on separate paths; no process with a public address of its own.

## Deferred

Seven regions, the peer mesh, private service connections and interregional traffic rules. The mesh has its own decision record and crates. It stays in the tree without further work, because no second place exists for it to talk to.

## Latency

Portal under one second on a phone network. Nothing else here depends on speed. Claims of microsecond execution in older documents describe software measured by itself, not a path to a market.

## Failure

Proxy down: all outside calls fail closed and the platform shows ageing data. Name lookup poisoned: certificates are still checked against the name. Attack traffic: the access proxy provider absorbs what it can, and the owner loses a dashboard, not money.

## Check

Monthly: from each process, try a host not on the list and confirm the refusal. A list nobody tests is a wish.
