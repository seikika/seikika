# Run it locally

You need Java 21 and Docker.

```sh
git clone git@github.acme.example:acme/event-pipeline.git
cd event-pipeline
docker compose up --detach
sbt run
```

The tests run with `make test`. Open a pull request when they pass, and somebody in #data will review it.
