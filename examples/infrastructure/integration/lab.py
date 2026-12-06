"""Disposable local cloud APIs. Requires envtest, kubectl, Docker and moto[server]."""

import base64
import contextlib
import os
import secrets
import socket
import subprocess
import time
from uuid import uuid4

import requests


def execute(*args, cwd=None, env=None, input=None):
    result = subprocess.run(
        args,
        cwd=cwd,
        env=env,
        input=input,
        text=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
    )
    if result.returncode:
        raise RuntimeError(
            f"{args[0]} exited {result.returncode}\n{result.stdout[-4000:]}"
        )
    return result.stdout


def port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def wait_ready(probe, name):
    for _ in range(120):
        try:
            if probe():
                return
        except (OSError, requests.RequestException, RuntimeError):
            pass
        time.sleep(0.5)
    raise RuntimeError(f"{name} did not become ready")


def service(stack, root, name, *args):
    log = stack.enter_context((root / f"{name}.log").open("w"))
    process = subprocess.Popen(args, stdout=log, stderr=subprocess.STDOUT)

    def stop():
        process.terminate()
        try:
            process.wait(timeout=8)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()

    stack.callback(stop)


@contextlib.contextmanager
def local_cloud(root):
    root = root.resolve()
    with contextlib.ExitStack() as stack:
        aws = f"http://127.0.0.1:{port()}"
        service(
            stack,
            root,
            "moto",
            "moto_server",
            "-H",
            "127.0.0.1",
            "-p",
            aws.rsplit(":", 1)[1],
        )
        wait_ready(lambda: requests.get(aws, timeout=1).ok, "Moto")
        azure_port = port()
        container = f"iac-azurite-{uuid4().hex[:10]}"
        key = base64.b64encode(secrets.token_bytes(32)).decode()
        execute(
            "docker",
            "run",
            "-d",
            "--rm",
            "--name",
            container,
            "-e",
            f"AZURITE_ACCOUNTS=fixture:{key}",
            "-p",
            f"127.0.0.1:{azure_port}:10000",
            "mcr.microsoft.com/azure-storage/azurite:3.35.0",
        )
        stack.callback(
            subprocess.run,
            ["docker", "stop", "-t", "1", container],
            stdout=subprocess.DEVNULL,
        )
        azure = f"http://127.0.0.1:{azure_port}/fixture"
        wait_ready(lambda: requests.get(azure, timeout=1).status_code < 500, "Azurite")
        etcd = f"http://127.0.0.1:{port()}"
        peer = f"http://127.0.0.1:{port()}"
        service(
            stack,
            root,
            "etcd",
            "etcd",
            "--data-dir",
            str(root / "etcd"),
            "--listen-client-urls",
            etcd,
            "--advertise-client-urls",
            etcd,
            "--listen-peer-urls",
            peer,
            "--initial-advertise-peer-urls",
            peer,
            "--initial-cluster",
            f"default={peer}",
        )
        wait_ready(lambda: requests.get(etcd + "/health", timeout=1).ok, "etcd")
        cert, secret = str(root / "lab.crt"), str(root / "lab.key")
        execute(
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "rsa:2048",
            "-nodes",
            "-days",
            "1",
            "-keyout",
            secret,
            "-out",
            cert,
            "-subj",
            "/CN=fixture-admin/O=system:masters",
            "-addext",
            "subjectAltName=IP:127.0.0.1",
        )
        secure = str(port())
        service(
            stack,
            root,
            "kube",
            "kube-apiserver",
            "--etcd-servers",
            etcd,
            "--bind-address=127.0.0.1",
            "--advertise-address=127.0.0.1",
            "--secure-port",
            secure,
            "--service-cluster-ip-range=10.0.0.0/24",
            "--authorization-mode=RBAC",
            "--service-account-issuer=https://kubernetes.default.svc",
            "--service-account-key-file",
            cert,
            "--service-account-signing-key-file",
            secret,
            "--client-ca-file",
            cert,
            "--tls-cert-file",
            cert,
            "--tls-private-key-file",
            secret,
            "--cert-dir",
            str(root / "pki"),
        )
        env = dict(
            os.environ,
            KUBECONFIG=str(root / "kubeconfig"),
            AWS_EC2_METADATA_DISABLED="true",
            AWS_ACCESS_KEY_ID="testing",
            AWS_SECRET_ACCESS_KEY="testing",
            AWS_DEFAULT_REGION="us-east-1",
            PULUMI_CONFIG_PASSPHRASE=secrets.token_hex(16),
            PULUMI_SKIP_UPDATE_CHECK="true",
            ANSIBLE_LOCAL_TEMP=str(root / "ansible-local"),
            ANSIBLE_REMOTE_TEMP=str(root / "ansible-remote"),
            CHECKPOINT_DISABLE="1",
            TF_IN_AUTOMATION="1",
            JSII_RUNTIME_PACKAGE_CACHE_ROOT=str(root / "jsii"),
        )
        for args in [
            [
                "set-cluster",
                "lab",
                "--server=https://127.0.0.1:" + secure,
                "--certificate-authority=" + cert,
            ],
            [
                "set-credentials",
                "tester",
                "--client-certificate=" + cert,
                "--client-key=" + secret,
            ],
            ["set-context", "lab", "--cluster=lab", "--user=tester"],
            ["use-context", "lab"],
        ]:
            execute("kubectl", "config", *args, env=env)
        wait_ready(
            lambda: execute("kubectl", "get", "--raw=/readyz", env=env).strip() == "ok",
            "Kubernetes",
        )
        yield (
            env,
            aws,
            f"DefaultEndpointsProtocol=http;AccountName=fixture;AccountKey={key};BlobEndpoint={azure};",
        )
