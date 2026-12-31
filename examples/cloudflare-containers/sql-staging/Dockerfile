FROM node:24-trixie-slim@sha256:fc3d17e5f2086c620cceb5410af6a7b1e44e6e3079865fbd991101784c896fe6
WORKDIR /probe
COPY --chmod=0555 seikika /usr/local/bin/seikika
COPY --chmod=0444 server.mjs sqlite-v1.json ./
COPY --chmod=u=rwX,go=rX portal/ ./portal/
USER node
EXPOSE 8080
ENTRYPOINT ["node","server.mjs"]
