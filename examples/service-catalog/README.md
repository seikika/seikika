# Service catalog integration kit

During an 80/20 rollout, can you trace the demo service from its GitHub repository to the versions receiving traffic? Try it locally with the real demo inventory, GitHub and Cloudflare API emulators and Grafana LGTM in Docker.

The test checks the connector protocol, a failed Cloudflare read, the rollout and the GitHub repository match. It also checks Grafana responses for a finite value, zero and no data. Chromium then opens the signed-out catalog, the Service page and its deep link. [Service catalog design](../../docs/design/service-catalog.md)

From the repository root, build the UI and binaries and install Chromium for the existing report Playwright dependency.

```sh
pnpm install --frozen-lockfile
pnpm build
cargo build --locked --workspace
pnpm --filter @seikika/astro-report exec playwright install chromium
scripts/ci-tools.sh target/debug openfga
SEIKIKA_OPENFGA_BIN="$PWD/target/debug/openfga" scripts/service-catalog-acceptance.sh
```

The kit needs Docker, Python 3, Node, curl and jq. Set `SEIKIKA_BIN_DIR` to use another build and `PLAYWRIGHT_CHROMIUM_EXECUTABLE` to use an installed Chromium executable. It uses an isolated temporary state directory, dynamic loopback ports, and synthetic telemetry. It removes the emulators and Grafana container on exit. No platform credentials are needed.

## Replay the service page

From the Seikika checkout, run `seikika report examples/service-catalog --fixtures -o html --out service-report.html` and open the file. Under Service, choose Seikika demo. The fixture preserves the kit’s Worker deployment IDs, traffic split, half-hourly Cron Trigger and illustrative metric observations. The service page checks the observation timestamp against the reader’s clock. The [connector walkthroughs](../../npm/site/src/content/docs/connectors/index.mdx) show the same report at fixture time.
