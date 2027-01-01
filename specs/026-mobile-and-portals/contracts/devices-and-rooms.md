# Contract: register, confirm, publish

Descriptive. The code written later is the authority on exact types. Names follow the blueprint.

| Operation | Input | Output | Refuses |
|---|---|---|---|
| `register_device` | person, key, security key | device | a device that cannot prove itself, for confirming |
| `end_device` | device | ended within a minute | nothing |
| `send_waiting` | actions | result for each, once | approvals, loosening, an ended device |
| `stop` | device, reason | confirmed or *not confirmed* | a release |
| `open_room` | audience, matter, end | address | investors; no end date |
| `publish_extract` | records, room | copy with its date | a record outside the matter |
