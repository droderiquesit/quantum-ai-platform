# Quickstart: proving Inquiry

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-calculation -p qip-frontier-ai -p qip-agents -p qip-expansion` passes.
2. `cargo test -p qip-acceptance --test inquiry_journeys` runs, with a stand-in provider: a question admitted and answered within budget, a document that gives orders and changes nothing, a planted secret stopped, and a run cut off and resumed.
3. `cargo test -p qip-acceptance --test model_gateway_boundary` shows no other way to a model.
Expected: no connection leaves the machine and no money is spent.
