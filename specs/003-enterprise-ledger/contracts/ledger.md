# Contract: post, query, reserve, compare

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Call | Input | Output | Refuses |
|---|---|---|---|
| `post` | source event, rule version, expected period | entry | unbalanced, unknown rule, closed period, second use of the event |
| `reverse` | `entry_id`, reason, person's assertion if soft-closed | reversing entry | an entry already reversed |
| `balances` | entity, instant known, instant effective | amounts by account with the last entry's digest | an unreadable or broken chain, as *not verified* |
| `availability` | bucket or all | restricted, committed, available, unverified | nothing; an unreadable ledger answers zero available |
| `reserve` | bucket, amount, purpose, expiry | reservation | with the bucket and the shortfall |
| `import_statement` | file digest, account | lines, matches, breaks | a file already imported, an unknown account |
| `close` | entity, month, owner's assertion | signed period | with each open break |
| `ownership` | holder, entity, date | economic and voting share with the path | a loop, or an interest without a document |
