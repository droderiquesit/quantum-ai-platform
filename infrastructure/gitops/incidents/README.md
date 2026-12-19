# Canary incident records

One file per reverted canary, written by `kargo/base/promotiontask.yaml`
(ADR 0763) and committed to the default branch with `[skip ci]`. A file here
means a promotion's canary was refused or could not be judged and traffic is
back on the stable revision; a person reads it, decides what to do with the
freight, and sets `state: closed` with a line saying why. `_template.yaml` is
the shape the task copies.
