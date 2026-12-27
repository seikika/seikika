# Run a portal on a Linux host

One portal as a systemd service, with Postgres on the same host and [Caddy](https://caddyserver.com/)
in front for HTTPS. Use it when you have a virtual machine and no container platform. The portal is
away for about a second when you upgrade or restart it. To avoid that, [run several
instances](../high-availability/README.md).

| File | Holds |
| --- | --- |
| [`seikika.service`](seikika.service) | The service: a user of its own, a read-only file system, and a restart after a crash |
| [`Caddyfile`](Caddyfile) | HTTPS with a certificate that Caddy renews, and no `/metrics` for outsiders |

You need root on a host with systemd, a DNS name that points to it, Postgres 15 or later, Caddy, and
a portal directory that passes `seikika validate`.

## Install it

1. [Install the CLI](https://seikika.com/start/install/), and copy it to where every user can run it.

   ```sh
   sudo install -m 0755 "$(command -v seikika)" /usr/local/bin/seikika
   ```

2. Create a user for the service, and copy the portal to a directory that this user can only read.

   ```sh
   sudo useradd --system --home-dir /var/lib/seikika --shell /usr/sbin/nologin seikika
   sudo install -d /etc/seikika
   sudo cp -r portal /etc/seikika/portal
   ```

3. Create the database and the file with the credentials.

   ```sh
   password=$(openssl rand -hex 16)
   token=tbx_$(openssl rand -hex 24)
   sudo -u postgres psql -c "create role seikika login password '$password'" \
     -c 'create database seikika owner seikika'
   sudo install -m 0600 /dev/stdin /etc/seikika/portal.env <<END
   DATABASE_URL=postgres://seikika:$password@127.0.0.1:5432/seikika
   SEIKIKA_AUTH_MODE=token
   SEIKIKA_PATS=operator=$token
   END
   ```

   Add the connectors' credentials to the same file. Keep the token for the last step.

4. Fetch the connectors and OpenFGA for this portal.

   ```sh
   sudo SEIKIKA_CACHE_DIR=/var/lib/seikika/cache seikika install /etc/seikika/portal
   sudo SEIKIKA_CACHE_DIR=/var/lib/seikika/cache seikika doctor /etc/seikika/portal
   ```

5. Start the service.

   ```sh
   sudo cp seikika.service /etc/systemd/system/
   sudo systemctl daemon-reload
   sudo systemctl enable --now seikika
   curl -fsS http://127.0.0.1:8080/readyz
   ```

   If `curl` reports an error, read the log with `journalctl -u seikika`.

6. Put your DNS name in `Caddyfile`, copy it to `/etc/caddy/Caddyfile`, and run
   `sudo systemctl reload caddy`. Then read an entity you know through HTTPS.

   ```sh
   curl -fsS -H "Authorization: Bearer $token" \
     https://portal.example.com/v1/entities/component:payments
   ```

## Keep it running

| Task | What to do |
| --- | --- |
| Upgrade Seikika | [Back up the database](https://seikika.com/next/operators/recover/). Repeat steps 1 and 4 with the new version, then `sudo systemctl restart seikika` |
| Change the portal | Copy the new files, and [approve the policy](https://seikika.com/operators/access/#roll-out-a-shared-policy-on-postgres) by adding `SEIKIKA_REPLACES_POLICY` to `portal.env`. Restart, then remove the line |
| Read metrics | Scrape `http://127.0.0.1:8080/metrics` on the host |
| Remove it | `sudo systemctl disable --now seikika`, then delete the unit, `/etc/seikika`, `/var/lib/seikika` and the database |

If the database starts after the portal, the service tries again every two seconds.

[`host.sh`](../../experiments/deployment/host.sh) repeats the installation on a host in a container, and then
crashes, restarts and upgrades it. [Results](../../experiments/deployment/RESULTS.md)
