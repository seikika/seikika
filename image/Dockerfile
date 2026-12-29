# The Seikika server image (charter G1, D90): the released Linux binaries of seikika and its builtin
# connectors, plus OpenFGA, which `seikika serve` supervises. Built by .github/workflows/image.yml
# from a release's own archives (nothing is compiled here). Operators build FROM it and add their
# portal:
#   FROM ghcr.io/<owner>/seikika:<version>
#   COPY --chown=65532:65532 portal/ /portal/
#   RUN seikika install /portal --frozen    (only for packages and connectors from elsewhere)
# Digest for debian:bookworm-slim (multi-arch index); OpenSSF Pinned-Dependencies.
FROM debian:bookworm-slim@sha256:734a72b3d6142a71993b4bc580ca01d8ca687f77a2c422d96a961d3376b179bc
LABEL org.opencontainers.image.source="https://github.com/seikika/seikika"
LABEL org.opencontainers.image.url="https://seikika.com/"
LABEL org.opencontainers.image.documentation="https://seikika.com/operators/deploy/"
ARG TARGETARCH
ARG OPENFGA_VERSION=1.22.1
ARG OPENFGA_SHA256_amd64=80d2d4b582762c02dc86b1246f7f6f54d6854259727b36e5b5c43ba90792814a
ARG OPENFGA_SHA256_arm64=57678dc8697a224cc867081993d3a3676e005ce19d787463c913c73aed75cf5c
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git xz-utils \
 && rm -rf /var/lib/apt/lists/*
# The server's user may run OpenFGA and not read it. Linux then lets no other process of that user
# read its memory or environment, on every host, with or without Landlock.
RUN set -eu; \
    case "$TARGETARCH" in amd64) sha="$OPENFGA_SHA256_amd64" ;; arm64) sha="$OPENFGA_SHA256_arm64" ;; *) exit 1 ;; esac; \
    curl -fsSL -o /tmp/openfga.tgz "https://github.com/openfga/openfga/releases/download/v${OPENFGA_VERSION}/openfga_${OPENFGA_VERSION}_linux_${TARGETARCH}.tar.gz"; \
    echo "$sha  /tmp/openfga.tgz" | sha256sum -c -; \
    tar -xzf /tmp/openfga.tgz -C /usr/local/bin openfga; \
    chown root:root /usr/local/bin/openfga; \
    chmod 0711 /usr/local/bin/openfga; \
    rm /tmp/openfga.tgz
COPY bin/${TARGETARCH}/ /usr/local/bin/
ENV SEIKIKA_OPENFGA_BIN=/usr/local/bin/openfga
# Cloud Run injects PORT and does not pass --listen. The default matches the image's
# published port; `docker run -e PORT=9090` overrides it. SEIKIKA_LISTEN still wins.
ENV PORT=8080
# Where `seikika install` puts what a portal's image adds. The server only reads it.
ENV SEIKIKA_CACHE_DIR=/var/cache/seikika
RUN install -d -o 65532 -g 65532 "$SEIKIKA_CACHE_DIR" /portal
# Without a database, the runs of actions are kept in files here, and go with the container.
ENV SEIKIKA_STATE_DIR=/tmp/seikika
# A connector's relative path, such as `root: ./catalog`, starts at the portal.
WORKDIR /portal
USER 65532:65532
RUN openfga version && test ! -r /usr/local/bin/openfga
EXPOSE 8080
ENTRYPOINT ["seikika"]
CMD ["serve", "/portal"]
