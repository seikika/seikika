# Acme portal image: seikika, its in-image connectors, the SCIM connector, OpenFGA, and this portal.
# Binaries are copied in by the harness (cargo already built them). The base matches the glibc
# those host-built binaries need. OpenFGA's digest matches image/Dockerfile.
FROM ubuntu:24.04@sha256:9c7f200c07e3d4a03e7249d2c16bf66a51120fb876aa2242cf31451412543289
ARG OPENFGA_VERSION=1.23.1
ARG OPENFGA_SHA256_amd64=57a3d933d4b1545279b5a5503acc72a45de90a68f915745b8a4e27d4f7f97545
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/*
RUN curl -fsSL -o /tmp/openfga.tgz "https://github.com/openfga/openfga/releases/download/v${OPENFGA_VERSION}/openfga_${OPENFGA_VERSION}_linux_amd64.tar.gz" \
 && echo "${OPENFGA_SHA256_amd64}  /tmp/openfga.tgz" | sha256sum -c - \
 && tar -xzf /tmp/openfga.tgz -C /usr/local/bin openfga \
 && rm /tmp/openfga.tgz
COPY bin/ /usr/local/bin/
COPY portal/ /portal/
COPY entrypoint.sh /entrypoint.sh
COPY scim_seed.sh /usr/local/bin/scim_seed.sh
RUN chmod 755 /entrypoint.sh /usr/local/bin/scim_seed.sh /usr/local/bin/seikika /usr/local/bin/seikika-connector-github /usr/local/bin/seikika-connector-git-files /usr/local/bin/seikika-connector-scim
ENV SEIKIKA_OPENFGA_BIN=/usr/local/bin/openfga
ENV PORT=8080
USER 65532:65532
EXPOSE 8080 9100
ENTRYPOINT ["/entrypoint.sh"]
