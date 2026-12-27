#!/usr/bin/env python3
"""Install the Seikika chart as a company would, change it under traffic, break it, and remove it.

    ./cluster.sh up && ./cluster.sh load IMAGE IMAGE_2
    python3 rehearse.py --image IMAGE --next-image IMAGE_2 [--out results.json] [CHECK…]

README.md has the bars. The database is a Postgres outside the cluster that accepts only TLS, with a
certificate from a private authority. Every read goes through the cluster's ingress over HTTPS.
"""

import argparse
import base64
import concurrent.futures
import http.client
import json
import os
from pathlib import Path
import secrets
import shutil
import ssl
import subprocess
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
CHART = ROOT / "charts/seikika"
PORTAL = ROOT / "examples/high-availability/portal"
WORK = Path(os.environ.get("DEPLOYMENT_WORK", "/var/tmp/seikika-deployment"))
NET = "seikika-deployment"
DB = f"{NET}-postgres"
NAMESPACE = "portal"
HOST = "portal.example.test"
ENTITY = "/v1/entities/component:payments"
ENV = {**os.environ, "KUBECONFIG": str(WORK / "kubeconfig")}


def run(*command, check=True, text=None, timeout=300):
    done = subprocess.run(
        [str(part) for part in command],
        input=text,
        capture_output=True,
        text=True,
        env=ENV,
        timeout=timeout,
        check=False,
    )
    if check and done.returncode:
        raise RuntimeError(
            f"{' '.join(map(str, command[:4]))}…: {done.stderr or done.stdout}"
        )
    return done


def kubectl(*arguments, **options):
    return run("kubectl", "-n", NAMESPACE, *arguments, **options)


def get(*arguments):
    return json.loads(kubectl("get", *arguments, "-o", "json").stdout)


def until(condition, seconds, every=0.3):
    """The seconds until `condition` held, or None."""
    start = time.monotonic()
    while time.monotonic() - start < seconds:
        if condition():
            return round(time.monotonic() - start, 1)
        time.sleep(every)
    return None


# --- What the company has before it installs: certificates, a database and a namespace ----------


def certificates():
    """A private authority, with a certificate for the database and one for the portal's host."""
    pki = WORK / "pki"
    shutil.rmtree(pki, ignore_errors=True)
    pki.mkdir(parents=True)
    run("openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "30",
        "-subj", "/CN=Practice authority", "-addext", "keyUsage=critical,keyCertSign", "-keyout", pki / "ca.key", "-out", pki / "ca.crt")  # fmt: skip
    for name, host in (("postgres", f"postgres.{NAMESPACE}.svc"), ("portal", HOST)):
        run("openssl", "req", "-newkey", "rsa:2048", "-nodes", "-subj", f"/CN={host}",
            "-keyout", pki / f"{name}.key", "-out", pki / f"{name}.csr")  # fmt: skip
        (pki / "san").write_text(f"subjectAltName=DNS:{host}\n")
        run("openssl", "x509", "-req", "-days", "30", "-in", pki / f"{name}.csr",
            "-CA", pki / "ca.crt", "-CAkey", pki / "ca.key", "-CAcreateserial",
            "-extfile", pki / "san", "-out", pki / f"{name}.crt")  # fmt: skip
    return pki


def database(pki, password):
    """Postgres outside the cluster, which refuses a connection without TLS."""
    run("docker", "rm", "--force", "--volumes", DB, check=False)
    run("docker", "create", "--name", DB, "--network", NET,
        "--env", f"POSTGRES_PASSWORD={password}", "--env", "POSTGRES_USER=seikika",
        "postgres:16", "sh", "-c",
        "install -o postgres -m 600 /pki/postgres.key /pki/postgres.crt /var/lib/postgresql/ && "
        "echo 'local all all trust\nhostssl all all all scram-sha-256' >/pki/hba && "
        "exec docker-entrypoint.sh postgres -c ssl=on -c hba_file=/pki/hba "
        "-c ssl_cert_file=/var/lib/postgresql/postgres.crt "
        "-c ssl_key_file=/var/lib/postgresql/postgres.key")  # fmt: skip
    run("docker", "cp", f"{pki}/.", f"{DB}:/pki")
    run("docker", "start", DB)
    if until(lambda: sql("select 1", check=False).returncode == 0, 30) is None:
        raise RuntimeError(run("docker", "logs", DB).stderr[-2000:])
    network = json.loads(run("docker", "inspect", DB).stdout)[0]["NetworkSettings"][
        "Networks"
    ]
    return network[NET]["IPAddress"]


def sql(query, check=True):
    # Over TCP, which only the server proper listens on, not the one that sets up the database.
    return run(
        "docker", "exec", DB, "psql", "-U", "seikika", "-Atc", query, check=check
    )


def namespace(pki, address, password, token):
    """A namespace that admits only restricted pods, with the secrets and the database's address."""
    run(
        "kubectl", "delete", "namespace", NAMESPACE, "--ignore-not-found", "--wait=true"
    )
    run("kubectl", "create", "namespace", NAMESPACE)
    for mode in ("enforce", "warn"):
        run("kubectl", "label", "namespace", NAMESPACE, f"pod-security.kubernetes.io/{mode}=restricted")  # fmt: skip
    objects = [
        {
            "apiVersion": "v1",
            "kind": "Service",
            "metadata": {"name": "postgres"},
            "spec": {"ports": [{"port": 5432}]},
        },
        {
            "apiVersion": "discovery.k8s.io/v1",
            "kind": "EndpointSlice",
            "metadata": {
                "name": "postgres",
                "labels": {"kubernetes.io/service-name": "postgres"},
            },
            "addressType": "IPv4",
            "ports": [{"port": 5432}],
            "endpoints": [{"addresses": [address]}],
        },
    ]
    for item in objects:
        kubectl("apply", "-f", "-", text=json.dumps(item))
    url = (
        f"postgres://seikika:{password}@postgres.{NAMESPACE}.svc:5432/seikika"
        "?sslmode=verify-full&sslrootcert=/etc/postgres-ca/ca.crt"
    )
    kubectl("create", "secret", "generic", "portal-secrets",
            f"--from-literal=DATABASE_URL={url}", f"--from-literal=SEIKIKA_PATS=operator={token}")  # fmt: skip
    kubectl("create", "configmap", "postgres-ca", f"--from-file=ca.crt={pki}/ca.crt")
    kubectl("create", "secret", "tls", "portal-tls", f"--cert={pki}/portal.crt", f"--key={pki}/portal.key")  # fmt: skip


def values(image, files, **portal):
    repository, tag = image.rsplit(":", 1)
    return {
        "image": {"repository": repository, "tag": tag},
        "existingSecret": "portal-secrets",
        "portal": {"files": files, **portal},
        "ingress": {"enabled": True, "host": HOST, "tlsSecret": "portal-tls"},
        # Only the ingress controller, and the chart's own test.
        "networkPolicy": {
            "enabled": True,
            "from": [
                {
                    "namespaceSelector": {
                        "matchLabels": {"kubernetes.io/metadata.name": "kube-system"}
                    }
                },
                {
                    "podSelector": {
                        "matchLabels": {"app.kubernetes.io/component": "test"}
                    }
                },
            ],
        },
        "extraVolumes": [{"name": "postgres-ca", "configMap": {"name": "postgres-ca"}}],
        "extraVolumeMounts": [
            {"name": "postgres-ca", "mountPath": "/etc/postgres-ca", "readOnly": True}
        ],
        "resources": {
            "requests": {"cpu": "50m", "memory": "128Mi"},
            "limits": {"memory": "1Gi"},
        },
    }


def helm(verb, chart_values, *extra, wait=True, check=True):
    path = WORK / "values.json"
    path.write_text(json.dumps(chart_values))
    waiting = ["--wait", "--timeout", "180s"] if wait else []
    return run("helm", "-n", NAMESPACE, verb, "seikika", CHART, "-f", path, *waiting, *extra, check=check)  # fmt: skip


# --- What a reader sees --------------------------------------------------------------------------


class Reader:
    """Clients that read one entity through the ingress until they are told to stop."""

    def __init__(self, token, pki, threads=6, timeout=5):
        self.token, self.timeout, self.threads = token, timeout, threads
        self.context = ssl.create_default_context(cafile=str(pki / "ca.crt"))
        self.reads = []

    def request(self, path=ENTITY, token=None, method="GET"):
        """The status of one request on a connection of its own, and the body."""
        connection = Https(self.context, self.timeout)
        try:
            headers = {"Host": HOST}
            if token != "":
                headers["Authorization"] = f"Bearer {token or self.token}"
            connection.request(method, path, headers=headers)
            answer = connection.getresponse()
            return answer.status, answer.read()
        finally:
            connection.close()

    def __enter__(self):
        self.stop = threading.Event()
        self.pool = concurrent.futures.ThreadPoolExecutor(self.threads)
        self.running = [self.pool.submit(self.loop) for _ in range(self.threads)]
        return self

    def loop(self):
        while not self.stop.is_set():
            start = time.monotonic()
            try:
                status = self.request()[0]
            except Exception as error:  # each kind of failure is counted
                status = type(error).__name__
            self.reads.append((start, time.monotonic() - start, status))
            time.sleep(0.03)

    def __exit__(self, *_):
        self.stop.set()
        for thread in self.running:
            thread.result()
        self.pool.shutdown()

    def summary(self):
        failed = [read for read in self.reads if read[2] != 200]
        kinds = {}
        for _, _, status in failed:
            kinds[str(status)] = kinds.get(str(status), 0) + 1
        out = {"reads": len(self.reads), "failed": len(failed), "kinds": kinds}
        out["slowest_s"] = round(max(read[1] for read in self.reads), 2)
        if failed:
            out["failing_for_s"] = round(
                failed[-1][0] + failed[-1][1] - failed[0][0], 1
            )
        return out


class Https(http.client.HTTPSConnection):
    """Connects to the cluster on this machine and asks for the portal's host name."""

    def __init__(self, context, timeout):
        super().__init__(HOST, 443, context=context, timeout=timeout)

    def connect(self):
        self.host, self.port = "127.0.0.1", 8443
        http.client.HTTPConnection.connect(self)
        self.sock = self._context.wrap_socket(self.sock, server_hostname=HOST)


# --- The checks: each returns what it saw, with `met` -------------------------------------------


class Rehearsal:
    def __init__(self, image, next_image):
        self.image, self.next_image = image, next_image
        self.password, self.token = (
            secrets.token_hex(16),
            f"tbx_{secrets.token_hex(24)}",
        )
        self.files = {
            str(path.relative_to(PORTAL)): path.read_text()
            for path in sorted(PORTAL.rglob("*"))
            if path.is_file()
        }
        self.pki = certificates()
        namespace(
            self.pki, database(self.pki, self.password), self.password, self.token
        )
        self.reader()

    def reader(self, **options):
        self.last = Reader(self.token, self.pki, **options)
        return self.last

    def pods(self):
        selector = "app.kubernetes.io/name=seikika,app.kubernetes.io/instance=seikika"
        found = get("pods", "-l", selector)["items"]
        # A pod that was asked to stop stays listed until it has.
        return [pod for pod in found if "deletionTimestamp" not in pod["metadata"]]

    def leader(self):
        """The process that runs the connectors, as POD/PROCESS."""
        status, body = Reader(self.token, self.pki).request("/v1/connectors")
        return json.loads(body)["control"].get("leader") or "" if status == 200 else ""

    def under_traffic(self, change, settle=3, **options):
        with self.reader(**options) as reader:
            time.sleep(2)
            start = time.monotonic()
            extra = change() or {}
            took = round(time.monotonic() - start, 1)
            time.sleep(settle)
        return {"change_s": took, **reader.summary(), **extra}

    def install(self):
        """A first installation with nothing but values and one Secret."""
        start = time.monotonic()
        done = helm("install", values(self.image, self.files))
        took = round(time.monotonic() - start, 1)
        test = run("helm", "-n", NAMESPACE, "test", "seikika", check=False)
        serving = until(lambda: self.reader().request()[0] == 200, 20)
        return {
            "installed_s": took,
            "helm_test": test.returncode == 0,
            "serving_through_ingress": serving is not None,
            "warnings": [line for line in done.stderr.splitlines() if "arning" in line],
            "met": took <= 120
            and test.returncode == 0
            and serving is not None
            and "arning" not in done.stderr,  # fmt: skip
        }

    def restricted(self):
        """The namespace admits only restricted pods. The root file system is read-only too."""
        pods = self.pods()
        write = kubectl("exec", pods[0]["metadata"]["name"], "--", "sh", "-c", "touch /usr/x", check=False)  # fmt: skip
        nodes = {pod["spec"]["nodeName"] for pod in pods}
        account = kubectl("exec", pods[0]["metadata"]["name"], "--", "ls", "/var/run/secrets", check=False)  # fmt: skip
        out = {
            "pods": len(pods),
            "nodes": len(nodes),
            "root_read_only": write.returncode != 0,
            "cluster_token_in_pod": account.returncode == 0,
        }
        return {**out, "met": len(pods) == 2 == len(nodes) and out["root_read_only"] and not out["cluster_token_in_pod"]}  # fmt: skip

    def access(self):
        """HTTPS with a certificate that a client can check, and nothing for a stranger."""
        reader = self.reader()
        out = {
            "with_token": reader.request()[0],
            "without_token": reader.request(token="")[0],
            "wrong_token": reader.request(token="tbx_" + "0" * 48)[0],
        }
        # A pod of another team in the same cluster, against the NetworkPolicy.
        run("kubectl", "delete", "pod", "stranger", "--ignore-not-found")
        address = self.pods()[0]["status"]["podIP"]
        stranger = run("kubectl", "run", "stranger", "--rm", "--attach", "--restart=Never", "--quiet",
                       f"--image={self.image}", "--image-pull-policy=Never", "--command", "--",
                       "curl", "-sm", "4", "-o", "/dev/null", "-w", "%{http_code}",
                       f"http://{address}:8080/healthz", check=False)  # fmt: skip
        out["other_team_pod"] = stranger.stdout.strip()[:3]
        out["met"] = list(out.values()) == [200, 401, 401, "000"]
        return out

    def secrets(self):
        """No credential in anything but the Secret: the release, the pods, the logs."""
        places = {
            "pods": json.dumps(self.pods()),
            "configmaps": json.dumps(get("configmaps")),
            "deployment": json.dumps(get("deployments")),
            "events": json.dumps(get("events")),
            "values": run("helm", "-n", NAMESPACE, "get", "all", "seikika").stdout,
            "logs": "".join(
                kubectl("logs", pod["metadata"]["name"], "--tail=-1").stdout
                for pod in self.pods()
            ),
            # Any user on the node can read a process's arguments.
            "arguments": "".join(
                kubectl(
                    "exec",
                    pod["metadata"]["name"],
                    "--",
                    "sh",
                    "-c",
                    "cat /proc/[0-9]*/cmdline | tr '\\0' ' '",
                ).stdout  # fmt: skip
                for pod in self.pods()
            ),
        }
        found = [
            place
            for place, text in places.items()
            if any(
                form in text
                for value in (self.password, self.token)
                for form in (value, base64.b64encode(value.encode()).decode())
            )
        ]
        return {"looked_in": len(places), "found_in": found, "met": not found}

    def upgrade(self):
        """A new image under traffic."""
        out = self.under_traffic(
            lambda: helm("upgrade", values(self.next_image, self.files)) and {}
        )
        images = {pod["spec"]["containers"][0]["image"] for pod in self.pods()}
        return {**out, "met": out["failed"] == 0 and images == {self.next_image}}

    def rollback(self):
        """Back to the release before, under traffic."""
        out = self.under_traffic(
            lambda: run("helm", "-n", NAMESPACE, "rollback", "seikika", "--wait") and {}
        )
        images = {pod["spec"]["containers"][0]["image"] for pod in self.pods()}
        return {**out, "met": out["failed"] == 0 and images == {self.image}}

    def changed_portal(self):
        """A changed manifest, first without and then with the approval of the policy it replaces."""
        files = dict(self.files)
        files["seikika.yaml"] = files["seikika.yaml"].replace(
            "portal: {name: high-availability,",
            "portal: {name: high-availability, title: Changed,",
        )
        assert files != self.files
        active = json.loads(self.reader().request("/v1/snapshot")[1])["manifest_hash"]

        def unapproved():
            helm("upgrade", values(self.image, files), wait=False)
            time.sleep(25)

        waiting = self.under_traffic(unapproved)
        log = kubectl(
            "logs", "-l", "app.kubernetes.io/instance=seikika", "--tail=200", "--prefix"
        )
        says = [
            line
            for line in log.stdout.splitlines()
            if "SEIKIKA_REPLACES_POLICY" in line
        ]
        approved = self.under_traffic(
            lambda: helm("upgrade", values(self.image, files, replacesPolicy=active))
            and {}
        )
        now = json.loads(self.reader().request("/v1/snapshot")[1])["manifest_hash"]
        self.files = files
        # The next change must not name a policy that is no longer the active one.
        cleared = self.under_traffic(
            lambda: helm("upgrade", values(self.image, files)) and {}
        )
        return {
            "unapproved": waiting,
            "log_names_the_setting": bool(says),
            "approved": approved,
            "setting_removed": cleared,
            "met": waiting["failed"] == approved["failed"] == cleared["failed"] == 0
            and bool(says) and now != active,
        }  # fmt: skip

    def pod_lost(self):
        """The instance that runs the connectors crashes, without time to hand over."""
        pods = {pod["metadata"]["name"]: pod for pod in self.pods()}
        # After a rollout, an instance that is leaving can still be named.
        until(lambda: self.leader().split("/")[0] in pods, 30)
        leader = self.leader()
        pod = pods[leader.split("/")[0]]
        node = f"{NET}-{pod['spec']['nodeName']}"
        container = pod["status"]["containerStatuses"][0]["containerID"].removeprefix("containerd://")  # fmt: skip
        inspected = run("docker", "exec", node, "crictl", "inspect", container).stdout

        def kill():
            run(
                "docker",
                "exec",
                node,
                "kill",
                "-9",
                json.loads(inspected)["info"]["pid"],
            )
            moved = until(lambda: self.leader() not in ("", leader), 40)
            kubectl("rollout", "status", "deployment/seikika", "--timeout=120s")
            return {"connectors_moved_s": moved}

        out = self.under_traffic(kill)
        moved = out["connectors_moved_s"]
        return {**out, "met": moved is not None and moved <= 15 and out.get("failing_for_s", 0) <= 2}  # fmt: skip

    def node_drained(self):
        """An administrator empties a node for maintenance."""
        node = next(
            p["spec"]["nodeName"]
            for p in self.pods()
            if p["spec"]["nodeName"] != "server"
        )

        def drain():
            run("kubectl", "drain", node, "--ignore-daemonsets", "--delete-emptydir-data",
                "--pod-selector=app.kubernetes.io/name=seikika", "--timeout=120s")  # fmt: skip
            kubectl("rollout", "status", "deployment/seikika", "--timeout=120s")

        out = self.under_traffic(drain)
        run("kubectl", "uncordon", node)
        return {**out, "met": out["failed"] == 0}

    def node_lost(self):
        """A node with an instance loses power and stays away."""
        # cluster.sh keeps the ingress controller on the server, which stays.
        node = next(
            p["spec"]["nodeName"]
            for p in self.pods()
            if p["spec"]["nodeName"] != "server"
        )

        def lose():
            run(HERE / "cluster.sh", "kill", node)
            calm = until(self.calm, 120, every=0.5)
            return {"all_reads_answered_after_s": calm}

        out = self.under_traffic(lose, timeout=5)
        run(HERE / "cluster.sh", "start", node)
        run("kubectl", "wait", "--for=condition=Ready", f"node/{node}", "--timeout=90s")
        calm = out["all_reads_answered_after_s"]
        return {**out, "node": node, "met": calm is not None and calm <= 60}

    def calm(self):
        recent = [r for r in self.last_traffic() if r[0] > time.monotonic() - 8]
        return len(recent) > 20 and all(read[2] == 200 for read in recent)

    def last_traffic(self):
        return self.last.reads

    def database_lost(self):
        """The database restarts. No pod may be restarted for it."""
        before = self.starts()

        def restart():
            run("docker", "stop", DB)
            time.sleep(35)
            run("docker", "start", DB)
            return {
                "reads_back_after_s": until(lambda: self.reader_status() == 200, 60)
            }

        out = self.under_traffic(restart)
        after = self.starts()
        back = out["reads_back_after_s"]
        return {**out, "starts": [before, after], "met": before == after and back is not None and back <= 10}  # fmt: skip

    def starts(self):
        """How often each instance's container has started."""
        return {
            pod["metadata"]["name"]: pod["status"]["containerStatuses"][0][
                "restartCount"
            ]
            for pod in self.pods()
        }

    def settled(self):
        """Every instance is ready and answers, so that a check does not see the one before."""
        kubectl("rollout", "status", "deployment/seikika", "--timeout=120s")
        kubectl("wait", "--for=condition=Ready", "pod", "-l", "app.kubernetes.io/name=seikika", "--timeout=120s", check=False)  # fmt: skip

    def reader_status(self):
        try:
            return Reader(self.token, self.pki).request()[0]
        except OSError:
            return None

    def own_account(self):
        """A second portal shows what the first one runs, with its pod's own account."""
        other = "seikika"
        run("kubectl", "delete", "namespace", other, "--ignore-not-found")
        run(
            "kubectl",
            "apply",
            "-f",
            ROOT / "examples/kubernetes/cluster/read-only.yaml",
        )
        run(
            "kubectl",
            "label",
            "namespace",
            other,
            "pod-security.kubernetes.io/enforce=restricted",
        )
        run("kubectl", "-n", other, "create", "secret", "generic", "portal-secrets", f"--from-literal=SEIKIKA_PATS=operator={self.token}")  # fmt: skip
        manifest = (ROOT / "examples/kubernetes/seikika.yaml").read_text()
        account = "/var/run/secrets/kubernetes.io/serviceaccount"
        for old, new in (
            ("url: ${env:KUBERNETES_URL}", "url: https://kubernetes.default.svc"),
            ("token: ${secret:kubernetes-token}", f"tokenFile: {account}/token"),
            ("ca: ${env:KUBERNETES_CA}", f"caFile: {account}/ca.crt"),
        ):
            assert old in manifest
            manifest = manifest.replace(old, new)
        component = {
            "apiVersion": "backstage.io/v1alpha1",
            "kind": "Component",
            "metadata": {
                "name": "portal",
                "title": "Portal",
                "annotations": {
                    "backstage.io/kubernetes-label-selector": "app.kubernetes.io/name=seikika",
                    "backstage.io/kubernetes-namespace": NAMESPACE,
                },
            },
            "spec": {"type": "service", "lifecycle": "production", "owner": "platform"},
        }
        repository, tag = self.image.rsplit(":", 1)
        path = WORK / "own-account.json"
        path.write_text(json.dumps({
            "image": {"repository": repository, "tag": tag},
            "existingSecret": "portal-secrets",
            "replicas": 1,  # it has no database
            "env": {"SEIKIKA_AUTH_MODE": "token", "SEIKIKA_ALLOW_UNRESTRICTED": "1"},
            "portal": {"files": {
                "seikika.yaml": manifest,
                "catalog/portal/catalog-info.yaml": json.dumps(component),
            }},
            "serviceAccount": {"create": False, "name": "seikika-reader", "automountToken": True},
            "resources": {"requests": {"cpu": "50m", "memory": "128Mi"}},
        }))  # fmt: skip
        run("helm", "-n", other, "install", "reader", CHART, "-f", path, "--wait", "--timeout", "90s")  # fmt: skip

        def ask(url):
            return run("kubectl", "-n", other, "exec", "deployment/reader-seikika", "--", "curl", "-s",
                       "-H", f"Authorization: Bearer {self.token}", f"http://127.0.0.1:8080{url}").stdout  # fmt: skip

        seen = until(
            lambda: '"seikika"' in ask("/v1/entities/component:portal/workloads"), 60, 2
        )
        failed = json.loads(ask("/v1/connectors")).get("failed_reads")
        answer = ask("/v1/entities/component:portal/workloads")
        run("helm", "-n", other, "uninstall", "reader", "--wait")
        run(
            "kubectl",
            "delete",
            "-f",
            ROOT / "examples/kubernetes/cluster/read-only.yaml",
        )
        return {"seen_after_s": seen, "failed_reads": failed, "answer": answer[:300], "met": seen is not None}  # fmt: skip

    def removal(self):
        """Uninstall leaves the database and the Secret alone. The same values install it again."""
        run("helm", "-n", NAMESPACE, "uninstall", "seikika", "--wait")
        kubectl("wait", "--for=delete", "pod", "-l", "app.kubernetes.io/instance=seikika", "--timeout=90s")  # fmt: skip
        mine = "app.kubernetes.io/instance=seikika"
        kinds = "all,configmaps,secrets,serviceaccounts,ingresses,networkpolicies,poddisruptionbudgets"
        left = [
            f"{i['kind']}/{i['metadata']['name']}"
            for i in get(kinds, "-l", mine)["items"]
        ]
        connections = sql("select count(*) from pg_stat_activity where usename='seikika' and pid<>pg_backend_pid() and client_addr is not null").stdout.strip()  # fmt: skip
        kept = kubectl("get", "secret", "portal-secrets", check=False).returncode == 0
        helm("install", values(self.image, self.files))
        serving = until(lambda: self.reader_status() == 200, 20)
        return {
            "left_behind": left,
            "database_connections": int(connections),
            "secret_kept": kept,
            "serving_again": serving is not None,
            "met": not left and connections == "0" and kept and serving is not None,
        }


CHECKS = [
    "install", "restricted", "access", "secrets", "upgrade", "rollback", "changed_portal",
    "pod_lost", "node_drained", "node_lost", "database_lost", "own_account", "removal",
]  # fmt: skip


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--image", required=True)
    parser.add_argument("--next-image", required=True)
    parser.add_argument("--out", type=Path)
    parser.add_argument("checks", nargs="*", metavar="CHECK", help=", ".join(CHECKS))
    options = parser.parse_args()
    unknown = set(options.checks) - set(CHECKS)
    if unknown:
        parser.error(f"no such check: {', '.join(sorted(unknown))}")
    rehearsal = Rehearsal(options.image, options.next_image)
    results = {}
    for name in CHECKS:
        # Every check needs the installation.
        if options.checks and name not in options.checks and name != "install":
            continue
        try:
            if name != "install":
                rehearsal.settled()
            results[name] = getattr(rehearsal, name)()
        except Exception as error:  # one broken check must not hide the others
            results[name] = {
                "error": f"{type(error).__name__}: {error}"[-1500:],
                "met": False,
            }
        print(f"{'met   ' if results[name]['met'] else 'MISSED'} {name}: {json.dumps(results[name])}", flush=True)  # fmt: skip
    if options.out:
        options.out.write_text(json.dumps(results, indent=2) + "\n")
    sys.exit(0 if all(result["met"] for result in results.values()) else 1)


if __name__ == "__main__":
    main()
