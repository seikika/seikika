# Check an SQL release on Cloudflare

This staging pair runs a Linux release against the public Acme example. Both
Workers use the same immutable image. Each has its own Durable Object namespace,
one fixed object name, one bearer secret and one visibility policy. The full
reader sees all 21 entities and five scored repositories. The restricted reader
sees only Checkout and Payments. The restriction is a fixture allowlist. Use
the [rollout procedure](../../../docs/design/sql-readiness.md) to test actual
portal authorization, provider access and deployment limits.

## Scope and limits

- Use a separate Cloudflare staging account or unused staging names in an
  authorized account. Check Workers, container applications and the registry
  before creating either Worker. These commands publish to workers.dev and
  can incur charges. They create no database and need no customer data.
- The [Worker](worker.mjs) authenticates before starting a container. It drops
  caller headers and only accepts three fixed GET routes. The [server](server.mjs)
  runs a fixed six-query batch with zero network reads. The check route also
  migrates and replays SQLite evidence. It accepts no query text, command,
  credential or destination from the caller.
- One basic instance per Worker has a 1 GiB memory limit. The container runs
  as an unprivileged user with outbound Internet disabled. Each process gets
  a 10-second SQL budget and a 15-second outer deadline. A third simultaneous
  request gets 503. The container can sleep after 120 seconds of inactivity.
- The [test](test.mjs) requires the first check under 45 seconds. For 100
  warm checks by two callers, require zero errors, median under 2 seconds,
  95th percentile under 5 seconds and a measured cgroup peak below 768 MiB.
  Use nearest ranks 50 and 95. Include client transport time. Hold promotion
  if memory data is missing. These are staging limits for these small fixtures.
  Set production targets separately before measuring them.

## Deploy the pair

Start in a trusted checkout on Linux x86-64 with Docker, Node 24, npm,
OpenSSL, jq and the Rust build prerequisites. Supply a scoped Cloudflare API
token and account ID through the environment. Keep secrets in a private
directory outside the build context. Turn off shell tracing and avoid
recording authenticated requests.

```sh
set -eu
umask 077
root=$PWD
trial=$(mktemp -d)
mkdir "$trial/image"
cp examples/cloudflare-containers/package*.json "$trial/"
npm ci --ignore-scripts --prefix "$trial"
wr="$trial/node_modules/.bin/wrangler"
cargo build --locked --profile dist -p seikika-cli --bin seikika
cp target/dist/seikika "$trial/image/"
cp examples/cloudflare-containers/sql-staging/{Dockerfile,worker.mjs,server.mjs,wrangler.toml} "$trial/image/"
cp -R examples/reference-portal "$trial/image/portal"
cp crates/seikika-cli/tests/fixtures/sqlite-v1.json "$trial/image/"
for role in staging reader; do
  openssl rand -hex 32 > "$trial/$role-token"
  jq -Rn '{SQL_STAGE_TOKEN:input}' < "$trial/$role-token" > "$trial/$role-secret.json"
done
cd "$trial/image"
"$wr" deploy --dry-run
"$wr" deploy --secrets-file "$trial/staging-secret.json"
```

Save the Worker version and the image digest from the successful push. Set
`IMAGE_DIGEST` to the printed `sha256:…` value. Use the same image for the
second Worker. The repository below follows the default names in
[wrangler.toml](wrangler.toml). Check the registry path against the push log.

```sh
image="registry.cloudflare.com/$CLOUDFLARE_ACCOUNT_ID/seikika-sql-staging-sqlstaging-base@$IMAGE_DIGEST"
sed -e 's/seikika-sql-staging/seikika-sql-staging-reader/' \
    -e 's/SCOPE = "all"/SCOPE = "reader"/' \
    -e "s|^dockerfile = .*|image = \"$image\"|" wrangler.toml > reader.toml
"$wr" deploy --config reader.toml --secrets-file "$trial/reader-secret.json"
cd "$root"
```

## Verify and rotate

Set `STAGE_URL` and `READER_URL` to the two trusted HTTPS origins printed by
Wrangler. Verify the account and names before sending any token. Run the
reader checks first. The full check launches the local CLI against both
children, replays a private capture offline and requires a wrong grant to
return 401 without producing a partial result.

```sh
export STAGE_URL READER_URL
export SEIKIKA_BIN="$trial/image/seikika"
export EXPECTED_SHA256=$(sha256sum "$SEIKIKA_BIN" | cut -d' ' -f1)
export SQL_READER_TOKEN=$(cat "$trial/reader-token")
testfile=examples/cloudflare-containers/sql-staging/test.mjs
SCOPE=reader STAGE_URL="$READER_URL" SQL_STAGE_TOKEN="$SQL_READER_TOKEN" \
  node --test "$testfile"
SCOPE=all SQL_STAGE_TOKEN=$(cat "$trial/staging-token") LOAD=1 FEDERATE=1 \
  node --test "$testfile"
unset SQL_READER_TOKEN
```

Use a fresh token for each replacement deployment. Verify that the former
credential returns 401 on its own origin and rerun the positive checks.
Store current credentials in the staging secret manager. Keep tokens,
Wrangler logs, Docker login state and captures out of source control.

Monitor Worker errors, container starts, memory and `sql.stage` status and
duration. Inspect the redacted `seikika.sql.v1` event in the check response.
On a discrepancy, stop the trial. Redeploy the previous verified image by
digest with the intended scope and current secret, then verify both readers
and the CLI again. To retire the trial, remove only these two staging
Workers and their container applications, revoke their credentials and
apply the registry retention policy to unused image versions. Confirm
that neither endpoint serves data.
