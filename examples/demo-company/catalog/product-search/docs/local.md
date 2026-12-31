# Run it locally

You need Python 3.13 and Docker.

```sh
git clone git@github.acme.example:acme/product-search.git
cd product-search
docker compose up --detach
uv run serve
```

The tests run with `make test`. Open a pull request when they pass, and somebody in #storefront will review it.
