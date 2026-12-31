# Run it locally

You need Java 21 and Docker.

```sh
git clone git@github.acme.example:acme/order-placement.git
cd order-placement
docker compose up --detach
./gradlew run
```

The tests run with `make test`. Open a pull request when they pass, and somebody in #checkout will review it.
