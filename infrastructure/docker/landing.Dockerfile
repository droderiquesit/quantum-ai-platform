# The landing on Cloud Run — the public front door.
#
# Build context is frontend/landing, which keeps its own dependency tree
# deliberately (ADR 0015/0016). Same standalone-output shape as the portal:
# the runtime stage is server.js plus traced node_modules only.
#
# Both stages are pinned by digest, for the reason portal.Dockerfile states at
# length: the runtime stage's bytes ship, and a tag is a name its owner can move
# after review. The same node:22-alpine index digest as the portal, so the two
# front-end images cannot drift onto different runtimes.

FROM node:22-alpine@sha256:c610fcdfb1d5b4740dd70c284ed3cb16bb857e0f7166196e36a5501df7a3aa32 AS build
# NEXT_PUBLIC_* values are inlined into the client bundles at build time,
# so the portal URL is a build argument, not a runtime setting — changing
# it means rebuilding, which is the honest cost of a static inline.
ARG PORTAL_URL=http://127.0.0.1:3400
ENV NEXT_PUBLIC_ALGORIK_PORTAL_URL=$PORTAL_URL
WORKDIR /src
COPY . .
RUN npm ci --no-audit --no-fund && npm run build

FROM node:22-alpine@sha256:c610fcdfb1d5b4740dd70c284ed3cb16bb857e0f7166196e36a5501df7a3aa32
# The runtime stage ships the same base image as the portal, so it carries the
# same operating-system and npm packages the scan gate reads. The landing is
# not in deploy.yml's scan matrix today, but this is the image a release
# serves, so the same hardening is applied here rather than left to the next
# scan to discover: delete npm and corepack, which nothing here runs, and
# upgrade by name every Alpine package with a published fix, asserting each
# moved. See portal.Dockerfile for the findings and the reasoning. Keeping
# both runtime stages identical also keeps landing from becoming the weaker
# front door.
#
# The npm tree is removed outright because the runtime resolves nothing at
# start; the apk upgrade is by name rather than `apk upgrade` so the diff
# between builds stays reviewable and reproducible. `/var/log/apk.log` is
# removed in the same layer because apk stamps it with the wall clock, which
# would make two builds of one commit differ.
USER root
RUN set -eu; \
    rm -rf /usr/local/lib/node_modules/npm \
           /usr/local/lib/node_modules/corepack \
           /usr/local/bin/npm /usr/local/bin/npx /usr/local/bin/corepack; \
    test ! -e /usr/local/lib/node_modules/npm; \
    test ! -e /usr/local/bin/npm; \
    node --version
RUN set -eu; \
    apk add --no-cache \
      "libcrypto3>=3.5.8-r0" "libssl3>=3.5.8-r0" \
      "musl>=1.2.6-r3" "musl-utils>=1.2.6-r3" \
      "zlib>=1.3.2-r1" "busybox>=1.37.0-r35"; \
    installed="$(apk info -v libcrypto3)"; \
    echo "libcrypto3 is now ${installed}"; \
    case "${installed}" in \
      libcrypto3-3.5.[0-7]-*|"") \
        echo "libcrypto3 reads '${installed}'; the upgrade did not take and the image would ship the finding" >&2; \
        exit 1 ;; \
    esac; \
    installed="$(apk info -v musl)"; \
    echo "musl is now ${installed}"; \
    case "${installed}" in \
      musl-1.2.6-r[012]|"") \
        echo "musl reads '${installed}'; the upgrade did not take and the image would ship CVE-2026-107891" >&2; \
        exit 1 ;; \
    esac; \
    installed="$(apk info -v musl-utils)"; \
    echo "musl-utils is now ${installed}"; \
    case "${installed}" in \
      musl-utils-1.2.6-r[012]|"") \
        echo "musl-utils reads '${installed}'; the upgrade did not take and the image would ship CVE-2026-107891" >&2; \
        exit 1 ;; \
    esac; \
    installed="$(apk info -v zlib)"; \
    echo "zlib is now ${installed}"; \
    case "${installed}" in \
      zlib-1.3.2-r0|"") \
        echo "zlib reads '${installed}'; the upgrade did not take and the image would ship CVE-2026-85091" >&2; \
        exit 1 ;; \
    esac; \
    installed="$(apk info -v busybox)"; \
    echo "busybox is now ${installed}"; \
    case "${installed}" in \
      busybox-1.37.0-r3[0-4]|"") \
        echo "busybox reads '${installed}'; the upgrade did not take and the image would ship CVE-2026-124747, CVE-2026-140044 and CVE-2026-38754" >&2; \
        exit 1 ;; \
    esac; \
    rm -f /var/log/apk.log; \
    test ! -e /var/log/apk.log
USER node
WORKDIR /app
ENV NODE_ENV=production PORT=8080 HOSTNAME=0.0.0.0
COPY --from=build --chown=node:node /src/.next/standalone ./
COPY --from=build --chown=node:node /src/.next/static ./.next/static
COPY --from=build --chown=node:node /src/public ./public
EXPOSE 8080
CMD ["node", "server.js"]
