"""Local API-only fixture. Keep all credentials, etcd data and kubeconfig in a tempdir."""

from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from unittest.mock import patch


def run(*args, data=None):
    return subprocess.check_output(args, input=data, text=True, timeout=45)


def credentials():
    def openssl(*args):
        subprocess.run(
            ["openssl", *args], stderr=subprocess.PIPE, check=True, timeout=30
        )

    openssl(
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-x509",
        "-days",
        "1",
        "-keyout",
        "ca.key",
        "-out",
        "ca.crt",
        "-subj",
        "/CN=demo",
    )
    for name in ("admin", "server"):
        openssl(
            "req",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-keyout",
            name + ".key",
            "-out",
            name + ".req",
            "-subj",
            f"/CN={name}" + ("/O=system:masters" if name == "admin" else ""),
        )
        Path("ext").write_text(
            "subjectAltName=IP:127.0.0.1,IP:10.10.0.1,DNS:localhost\n"
        )
        openssl(
            "x509",
            "-req",
            "-in",
            name + ".req",
            "-CA",
            "ca.crt",
            "-CAkey",
            "ca.key",
            "-CAcreateserial",
            "-days",
            "1",
            "-out",
            name + ".crt",
            "-extfile",
            "ext",
        )
    openssl("genrsa", "-out", "sa.key", "2048")
    run(
        "kubectl",
        "config",
        "set-cluster",
        "demo",
        "--server=https://127.0.0.1:16443",
        "--certificate-authority=ca.crt",
    )
    run(
        "kubectl",
        "config",
        "set-credentials",
        "demo",
        "--client-certificate=admin.crt",
        "--client-key=admin.key",
    )
    run("kubectl", "config", "set-context", "demo", "--user=demo", "--cluster=demo")
    run("kubectl", "config", "use-context", "demo")


def bootstrap():
    # Without a controller manager the API's own seeded RBAC subjects have no accounts.
    bindings = json.loads(
        run("kubectl", "get", "rolebinding,clusterrolebinding", "-A", "-o", "json")
    )["items"]
    accounts = {
        (s.get("namespace") or row["metadata"]["namespace"], s["name"])
        for row in bindings
        for s in row.get("subjects", [])
        if s["kind"] == "ServiceAccount"
    }
    if accounts:
        items = [
            dict(
                apiVersion="v1",
                kind="ServiceAccount",
                metadata=dict(namespace=ns, name=name),
            )
            for ns, name in sorted(accounts)
        ]
        run(
            "kubectl",
            "create",
            "-f",
            "-",
            data=json.dumps(dict(apiVersion="v1", kind="List", items=items)),
        )


@contextmanager
def process(*args):
    with (
        open(args[0] + ".log", "w") as log,
        subprocess.Popen(args, stdout=log, stderr=log) as child,
    ):
        try:
            yield child
        finally:
            child.terminate()
            try:
                child.wait(timeout=10)
            except subprocess.TimeoutExpired:
                child.kill()


@contextmanager
def demo():
    with ExitStack() as stack:
        root = Path(stack.enter_context(tempfile.TemporaryDirectory()))
        stack.enter_context(patch.dict(os.environ, KUBECONFIG=str(root / "kubeconfig")))
        stack.callback(os.chdir, Path.cwd())
        os.chdir(root)
        credentials()
        endpoint = "http://127.0.0.1:22379"
        db = stack.enter_context(
            process(
                "etcd",
                "--data-dir=db",
                "--listen-client-urls=" + endpoint,
                "--advertise-client-urls=" + endpoint,
                "--listen-peer-urls=http://127.0.0.1:22380",
            )
        )
        for _ in range(100):
            if db.poll() is not None:
                raise RuntimeError("local etcd startup failed")
            if "ready to serve client requests" in Path("etcd.log").read_text():
                break
            time.sleep(0.1)
        else:
            raise TimeoutError("etcd not ready")
        api = stack.enter_context(
            process(
                "kube-apiserver",
                "--bind-address=127.0.0.1",
                "--advertise-address=192.0.2.1",
                "--secure-port=16443",
                "--etcd-servers=" + endpoint,
                "--service-cluster-ip-range=10.10.0.0/24",
                "--tls-cert-file=server.crt",
                "--tls-private-key-file=server.key",
                "--client-ca-file=ca.crt",
                "--authorization-mode=RBAC",
                "--anonymous-auth=false",
                "--service-account-key-file=sa.key",
                "--service-account-signing-key-file=sa.key",
                "--service-account-issuer=https://localhost:16443",
                "--disable-admission-plugins=ServiceAccount",
            )
        )
        for _ in range(120):
            if api.poll() is not None or db.poll() is not None:
                raise RuntimeError("local control plane startup failed")
            if (
                subprocess.run(
                    ["kubectl", "--request-timeout=1s", "get", "--raw=/readyz"],
                    capture_output=True,
                ).returncode
                == 0
            ):
                bootstrap()
                yield
                return
            time.sleep(0.25)
        raise TimeoutError("control plane not ready")
