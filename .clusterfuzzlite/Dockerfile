# ClusterFuzzLite build image for the cargo-fuzz targets in fuzz/ (.github/workflows/fuzz.yml).
FROM gcr.io/oss-fuzz-base/base-builder-rust@sha256:3428d0a90b1e7efbe2ba947bd1d0c9a70594986b4b6553804547f1fb24cfc92f

# The base image's nightly (nightly-2025-09-05) is older than the workspace's rust-version (1.97).
# cargo fuzz needs a nightly; this one is the toolchain the targets were last run on locally.
ENV RUSTUP_TOOLCHAIN=nightly-2026-12-07
RUN rustup toolchain install "$RUSTUP_TOOLCHAIN" --profile minimal

COPY . $SRC/seikika
WORKDIR $SRC/seikika
COPY .clusterfuzzlite/build.sh $SRC/
