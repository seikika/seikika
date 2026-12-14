# Seikika server image

[Deploy a portal with the Seikika server image](https://seikika.com/operators/deploy/).

Start with the [published image](https://github.com/seikika/seikika/pkgs/container/seikika).
Pin a release tag or digest, copy your portal into `/portal` and verify the service with a catalog read.
The image includes the CLI, connectors and OpenFGA. The [Dockerfile](Dockerfile) defines the runtime.
