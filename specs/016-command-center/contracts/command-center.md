# Contract: home, request, brake, notices

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `GET /home` | person | home state, each part with its age | no person |
| `POST /requests` | `command_id`, words | interpretation, kind, cost | an effect without a draft |
| `POST /requests/{id}/confirm` | `command_id` | result or draft | changed interpretation; nothing happens twice |
| `GET /search` | words | records the person may read | hidden records are not counted either |
| `POST /halt` | level, reason | confirmations by part | release, which has no route here |
| `GET /notices` | person | ranked notices | content |
