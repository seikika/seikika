# The demo in one container: the released Seikika server image, Node for the front door and the
# stand-in, and this example. Build it from the repository root:
#   docker build -f examples/demo-company/hosting/Dockerfile .
FROM node:24-bookworm-slim@sha256:57701ab7c5e907b8a28c043c4ae5dad66156fc2016bc05602f07d688cf2c0202 AS node
FROM ghcr.io/seikika/seikika:0.21.0@sha256:31b0926225b720dcb937e86a754e9593fe80ef9e840fbc54133725f4f253f2be
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY packages/ /demo/packages/
COPY examples/create-service/template/ /demo/examples/create-service/template/
COPY examples/demo-company/ /demo/examples/demo-company/
WORKDIR /demo
ENV DEMO_HOST=0.0.0.0 SEIKIKA_BIN_DIR=/usr/local/bin
RUN ["node", "--test", "examples/demo-company/demo.test.mjs"]
ENTRYPOINT ["node"]
CMD ["examples/demo-company/serve.mjs"]
