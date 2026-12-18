# The model gateway service's image (R12-SEC-9078, owner decision 33.270): the
# service, the library it calls, and the approved-model list. Three files and a
# Node runtime. Built like the worker's (../worker/Dockerfile), from scripts/:
#
#   podman build -f infrastructure/fleet/gateway/Dockerfile -t fleet-gateway scripts/
#
# The base is the same digest the worker pins, for the same reason: a tag is a
# name its owner can move after the review that approved it. npm, corepack and
# yarn are deleted rather than excused, and the build fails if the delete did
# nothing.
FROM docker.io/library/node:22-slim@sha256:43ac6c60b8f89723f746e8a92ce91abd5017e627ce1ddfe4238355d3a30b772c

RUN set -eu; \
    rm -rf /usr/local/lib/node_modules /opt/yarn-* \
           /usr/local/bin/npm /usr/local/bin/npx /usr/local/bin/corepack \
           /usr/local/bin/yarn /usr/local/bin/yarnpkg; \
    test ! -e /usr/local/lib/node_modules; \
    test ! -e /usr/local/bin/npm; \
    test ! -e /usr/local/bin/yarn; \
    node --version

# The repository's relative layout: the service imports `./model-gateway.mjs`,
# which reads `./fleet/approved-models.json` beside itself. Root-owned and not
# writable by the user below, so the service cannot rewrite its own approved
# list.
WORKDIR /app/scripts
COPY model-gateway.mjs model-gateway-service.mjs ./
COPY fleet/approved-models.json ./fleet/

USER node

ENTRYPOINT ["node", "/app/scripts/model-gateway-service.mjs"]
