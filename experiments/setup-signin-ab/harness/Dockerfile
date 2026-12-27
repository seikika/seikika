FROM node:24-trixie@sha256:d1ad65ef0c4244223de9fb5fb5752cf756231585484fd1de67e1d66e156ca4c5
COPY ca.crt /usr/local/share/ca-certificates/egress.crt
ENV NODE_EXTRA_CA_CERTS=/usr/local/share/ca-certificates/egress.crt
COPY jq /usr/local/bin/jq
COPY whl/ /usr/lib/python3/dist-packages/
RUN update-ca-certificates && python3 -c 'import yaml'
RUN cd /tmp && echo portal | npx --yes @backstage/create-app@0.9.5 --path portal && rm -rf /tmp/portal
