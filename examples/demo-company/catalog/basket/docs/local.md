# Run it locally

You need Go 1.25 and Docker.

```sh
git clone git@github.acme.example:acme/basket.git
cd basket
docker compose up --detach
go run .
```

The tests run with `make test`. Open a pull request when they pass, and somebody in #checkout will review it.
