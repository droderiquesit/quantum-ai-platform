# Quickstart: proving Competing Models and Collective Judgment

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-learning-engine -p qip-world-model` passes.
2. `cargo test -p qip-acceptance --test tournament_journeys` settles 200 questions with five copies, one early reader and one weak corrector.
Expected: the copies share one weight, the early reader is named, the corrector keeps its weight.
