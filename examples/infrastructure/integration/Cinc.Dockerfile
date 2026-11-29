FROM cincproject/cinc:19.4.46@sha256:08972bbffe80f466cd6880c19a0a6545fd1c61c7801d20c5ada2b60c77955d54 AS cinc
FROM ubuntu:24.04@sha256:562111b88caa79c71391c0c4d3c2114a7d5c35915c20561fd893cb1e07929e6b
COPY --from=cinc /opt/cinc /opt/cinc
