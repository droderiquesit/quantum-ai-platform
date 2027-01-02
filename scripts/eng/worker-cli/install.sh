#!/usr/bin/env bash
# Put the worker's Claude Code, and the node that starts it, where only root
# can write. Candidate code runs as the same user as the worker, and a program
# it could replace would be handed the next key.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
to=/usr/lib/algorik

npm ci --prefix "${here}" --no-audit --no-fund
sudo mkdir -p "${to}/bin"
sudo cp -R "${here}/node_modules" "${to}/"
sudo cp "$(command -v node)" "${to}/bin/node"
sudo ln -sf ../node_modules/.bin/claude "${to}/bin/claude"
sudo chown -R root:root "${to}"
sudo chmod -R go-w "${to}"
# A runner image opens some of root's folders to everybody.
sudo chmod go-w /usr /usr/bin /usr/lib
"${to}/bin/claude" --version
