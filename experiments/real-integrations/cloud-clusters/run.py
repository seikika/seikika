#!/usr/bin/env python3
"""Read a real Kubernetes API server with the sign-ins of EKS, AKS and GKE.

Docker runs k3s (its API server alone) and Keycloak. The API server checks an EKS token with
aws-iam-authenticator, as EKS does, and an Entra token by OpenID Connect. The connector runs with
its default addresses, which /etc/hosts of its own mount namespace leads here (see clouds.py).
Needs root, docker, openssl and the Python packages in requirements.txt.
Usage: run.py CONNECTOR_BINARY AWS_IAM_AUTHENTICATOR_BINARY
"""

import json
import os
from pathlib import Path
import shlex
import ssl
import subprocess
import sys
import tempfile
import time
from urllib.error import URLError

import yaml

sys.path.insert(0, str(Path(__file__).resolve().parent))
import clouds as stand

ROOT = Path(__file__).resolve().parents[3]
K3S = "rancher/k3s:v1.34.1-k3s1"
KEYCLOAK = "keycloak/keycloak:26.4"
TENANT = "11111111-2222-3333-4444-555555555555"
CLIENT = "66666666-7777-8888-9999-000000000000"
AKS_SERVER = "6dae42f8-4368-4678-94ff-3960e28e3630"
SUBJECT = "system:serviceaccount:portal:seikika"
ISSUER = "https://kubernetes.acme.example:6443"
ENTRA_ISSUER = f"https://{stand.ENTRA}/realms/{TENANT}"
HOSTS = f"127.0.0.1 localhost {stand.STS} {stand.ENTRA} kubernetes.acme.example metadata.google.internal\n"


def sh(*args, text=None):
    done = subprocess.run(args, input=text, capture_output=True, text=True, check=False)
    assert done.returncode == 0, f"{args}: {done.stderr}"
    return done.stdout


def wait(condition, message, seconds=90):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        try:
            found = condition()
        except (AssertionError, URLError, OSError):
            found = None
        if found:
            return found
        time.sleep(0.5)
    raise AssertionError(message)


def certificate(work):
    def run(*args):
        subprocess.run(["openssl", *args], check=True, cwd=work, capture_output=True)

    run(
        "req",
        "-x509",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        "ca.key",
        "-out",
        "ca.pem",
        "-days",
        "2",
        "-subj",
        "/CN=run authority",
    )
    run(
        "req",
        "-newkey",
        "rsa:2048",
        "-nodes",
        "-keyout",
        "tls.key",
        "-out",
        "tls.csr",
        "-subj",
        "/CN=clouds",
    )
    (work / "san").write_text(
        f"subjectAltName=DNS:{stand.STS},DNS:{stand.ENTRA}\nextendedKeyUsage=serverAuth\n"
    )
    run(
        "x509",
        "-req",
        "-in",
        "tls.csr",
        "-CA",
        "ca.pem",
        "-CAkey",
        "ca.key",
        "-CAcreateserial",
        "-days",
        "2",
        "-extfile",
        "san",
        "-out",
        "tls.pem",
    )


def own_hosts(work, *command):
    """The command, with HOSTS as its /etc/hosts and no proxy."""
    script = (
        f"mount --bind {work}/hosts /etc/hosts && exec {shlex.join(map(str, command))}"
    )
    env = {
        key: value for key, value in os.environ.items() if "proxy" not in key.lower()
    }
    return ["unshare", "-m", "sh", "-c", script], {
        **env,
        "SSL_CERT_FILE": f"{work}/ca.pem",
    }


def start_cluster(name, work):
    arguments = [
        "server",
        "--disable-agent",
        "--disable=traefik,servicelb,metrics-server,local-storage,coredns",
        "--tls-san=kubernetes.acme.example",
        "--kube-apiserver-arg=anonymous-auth=true",
        f"--kube-apiserver-arg=service-account-issuer={ISSUER}",
        "--kube-apiserver-arg=authentication-token-webhook-config-file=/run-files/webhook.yaml",
        "--kube-apiserver-arg=authentication-token-webhook-cache-ttl=0s",
        f"--kube-apiserver-arg=oidc-issuer-url={ENTRA_ISSUER}",
        f"--kube-apiserver-arg=oidc-client-id={AKS_SERVER}",
        "--kube-apiserver-arg=oidc-ca-file=/run-files/ca.pem",
        "--kube-apiserver-arg=oidc-groups-claim=groups",
        "--kube-apiserver-arg=oidc-username-claim=sub",
    ]
    sh(
        "docker",
        "run",
        "-d",
        "--name",
        name,
        "--privileged",
        "--network",
        "host",
        "--add-host",
        f"{stand.ENTRA}:127.0.0.1",
        "-e",
        "HTTPS_PROXY=",
        "-e",
        "HTTP_PROXY=",
        "-v",
        f"{work}:/run-files:ro",
        K3S,
        *arguments,
    )


def start_keycloak(name, work):
    """A realm in Entra's place: it trusts one service account of the cluster, and gives it the AKS
    application as audience and a group."""
    client = {
        "clientId": CLIENT,
        "enabled": True,
        "serviceAccountsEnabled": True,
        "standardFlowEnabled": False,
        "clientAuthenticatorType": "federated-jwt",
        "attributes": {
            "jwt.credential.issuer": "cluster",
            "jwt.credential.sub": SUBJECT,
        },
        "defaultClientScopes": ["basic"],
        "optionalClientScopes": [f"{AKS_SERVER}/.default"],
    }
    scope = {
        "name": f"{AKS_SERVER}/.default",
        "protocol": "openid-connect",
        "protocolMappers": [
            {
                "name": "audience",
                "protocol": "openid-connect",
                "protocolMapper": "oidc-audience-mapper",
                "config": {
                    "included.custom.audience": AKS_SERVER,
                    "access.token.claim": "true",
                },
            },
            {
                "name": "groups",
                "protocol": "openid-connect",
                "protocolMapper": "oidc-hardcoded-claim-mapper",
                "config": {
                    "claim.name": "groups",
                    "claim.value": '["portal-readers"]',
                    "jsonType.label": "JSON",
                    "access.token.claim": "true",
                },
            },
        ],
    }
    basic = {
        "name": "basic",
        "protocol": "openid-connect",
        "protocolMappers": [
            {
                "name": "sub",
                "protocol": "openid-connect",
                "protocolMapper": "oidc-sub-mapper",
                "config": {"access.token.claim": "true"},
            }
        ],
    }
    realm = {
        "realm": TENANT,
        "enabled": True,
        "clients": [client],
        "clientScopes": [basic, scope],
        "identityProviders": [
            {
                "alias": "cluster",
                "providerId": "oidc",
                "enabled": True,
                "config": {
                    "issuer": ISSUER,
                    "jwksUrl": f"{ISSUER}/openid/v1/jwks",
                    "useJwksUrl": "true",
                    "validateSignature": "true",
                    "clientId": "unused",
                    "tokenUrl": ISSUER,
                    "authorizationUrl": ISSUER,
                    # A pod shows the same token until it is replaced, and Entra takes it each time.
                    "supportsClientAssertions": "true",
                    "supportsClientAssertionReuse": "true",
                },
            }
        ],
    }
    imports = work / "import"
    imports.mkdir()
    (imports / "realm.json").write_text(json.dumps(realm))
    sh(
        "docker",
        "run",
        "-d",
        "--name",
        name,
        "--network",
        "host",
        "--add-host",
        "kubernetes.acme.example:127.0.0.1",
        "-e",
        "HTTPS_PROXY=",
        "-e",
        "HTTP_PROXY=",
        "-e",
        f"KC_HOSTNAME=https://{stand.ENTRA}",
        "-e",
        "KC_PROXY_HEADERS=xforwarded",
        "-e",
        "KC_HTTP_HOST=127.0.0.1",
        "-e",
        "KC_HTTP_PORT=18080",
        "-e",
        "KC_TRUSTSTORE_PATHS=/run-files/cluster-ca.pem",
        "-e",
        "KC_FEATURES=client-auth-federated",
        "-v",
        f"{work}:/run-files:ro",
        "-v",
        f"{imports}:/opt/keycloak/data/import:ro",
        KEYCLOAK,
        "start-dev",
        "--import-realm",
    )


def main(connector, authenticator):
    run = f"seikika-clouds-{os.getpid()}"
    cluster, keycloak = f"{run}-k3s", f"{run}-keycloak"
    processes = []
    with tempfile.TemporaryDirectory(prefix=run) as directory:
        work = Path(directory)
        work.chmod(0o755)
        try:
            check(work, cluster, keycloak, processes, connector, authenticator)
        except BaseException:
            for name in (cluster, keycloak):
                subprocess.run(
                    f"docker logs {name} 2>&1 | grep -iE 'authenticat|error|warn|assertion|token' | tail -n 25",
                    shell=True,
                    check=False,
                )
            log = work / "authenticator.log"
            print(log.read_text()[-3000:] if log.exists() else "", file=sys.stderr)
            raise
        finally:
            for process in processes:
                process.kill()
            subprocess.run(
                ["docker", "rm", "-f", cluster, keycloak],
                capture_output=True,
                check=False,
            )


def check(work, cluster, keycloak, processes, connector, authenticator):
    certificate(work)
    (work / "hosts").write_text(HOSTS)
    config = {
        "clusterID": "prod",
        "server": {
            "mapRoles": [
                {
                    "roleARN": stand.ROLE,
                    "username": "portal-on-eks",
                    "groups": ["portal-readers"],
                }
            ]
        },
    }
    (work / "authenticator.yaml").write_text(yaml.safe_dump(config))
    subprocess.run(
        [authenticator, "init", "-i", "prod"], cwd=work, check=True, capture_output=True
    )
    kubeconfig = next(work.glob("*.kubeconfig"))
    webhook = yaml.safe_load(kubeconfig.read_text())
    (work / "webhook.yaml").write_text(yaml.safe_dump(webhook))
    command, env = own_hosts(
        work,
        authenticator,
        "server",
        "-c",
        work / "authenticator.yaml",
        "--region",
        "eu-west-1",
        "--state-dir",
        work,
        "--generate-kubeconfig",
        work / "unused.yaml",
    )
    with (work / "authenticator.log").open("w") as log:
        processes.append(subprocess.Popen(command, env=env, stdout=log, stderr=log))
    start_cluster(cluster, work)

    def kubectl(*args, text=None):
        return sh(
            "docker",
            "exec",
            *(["-i"] if text else []),
            cluster,
            "kubectl",
            *args,
            text=text,
        )

    wait(
        lambda: kubectl("get", "namespace", "kube-system"), "the cluster did not start"
    )
    kubeconfig = yaml.safe_load(
        sh("docker", "exec", cluster, "cat", "/etc/rancher/k3s/k3s.yaml")
    )
    (work / "cluster-ca.pem").write_text(
        sh(
            "docker",
            "exec",
            cluster,
            "cat",
            "/var/lib/rancher/k3s/server/tls/server-ca.crt",
        )
    )
    assert kubeconfig["clusters"], kubeconfig
    start_keycloak(keycloak, work)
    for name in ("read-only.yaml", "workloads.yaml"):
        kubectl(
            "apply",
            "-f",
            "-",
            text=(ROOT / "examples/kubernetes/cluster" / name).read_text(),
        )
    kubectl("create", "namespace", "portal")
    kubectl("create", "serviceaccount", "seikika", "-n", "portal")
    kubectl("create", "serviceaccount", "other", "-n", "portal")
    kubectl(
        "create",
        "clusterrolebinding",
        "portal-readers",
        "--clusterrole=seikika-workload-reader",
        "--group=portal-readers",
    )
    # Entra and AWS read the cluster's public keys without an account, as they do from EKS and AKS.
    kubectl(
        "create",
        "clusterrolebinding",
        "keys",
        "--clusterrole=system:service-account-issuer-discovery",
        "--group=system:unauthenticated",
    )

    tls = ssl.create_default_context(cafile=str(work / "cluster-ca.pem"))
    keys = {"url": "https://127.0.0.1:6443/openid/v1/jwks", "tls": tls}
    services = stand.Clouds(keys, SUBJECT, "http://127.0.0.1:18080", TENANT, CLIENT)
    stand.serve(services, 443, (work / "tls.pem", work / "tls.key"))
    stand.serve(services, 80)
    wait(
        lambda: services.forward(f"http://127.0.0.1:18080/realms/{TENANT}")[0] == 200,
        "Keycloak did not start",
    )

    def pod_token(account, audience):
        path = work / f"{account}-token"
        path.write_text(
            kubectl("create", "token", account, "-n", "portal", "--audience", audience)
        )
        return str(path)

    def read(sign_in, url="https://127.0.0.1:6443"):
        settings = {
            "cluster": "prod",
            "url": url,
            "ca": (work / "cluster-ca.pem").read_text(),
            "signIn": sign_in,
        }
        command, env = own_hosts(work, connector)
        done = subprocess.run(
            command,
            env={**env, "SEIKIKA_CONNECTOR_CONFIG": json.dumps(settings)},
            text=True,
            input='{"type":"command","command":"resync","command_id":"1","kinds":["kubernetes-workload"]}\n',
            capture_output=True,
            timeout=60,
            check=False,
        )
        messages = [json.loads(line) for line in done.stdout.splitlines()]
        assert messages[-1]["type"] == "complete", (messages, done.stderr)
        return messages[-1], sorted(
            m["externalId"] for m in messages if m["type"] == "record"
        )

    # An access list the cluster keeps: this proves which identity it saw, not only that it answered.
    def eks(account, name="prod"):
        return {
            "eks": {
                "clusterName": name,
                "region": "eu-west-1",
                "roleArn": stand.ROLE,
                "tokenFile": pod_token(account, "sts.amazonaws.com"),
            }
        }

    def aks(account):
        return {
            "aks": {
                "tenantId": TENANT,
                "clientId": CLIENT,
                "tokenFile": pod_token(account, ENTRA_ISSUER),
            }
        }

    def refused(sign_in, reason):
        done, records = read(sign_in)
        assert done["status"] == "failed" and not records, (done, records)
        assert reason in done["errors"][0]["message"], done

    print("1. EKS: a role for a service account, checked by aws-iam-authenticator")
    done, records = read(eks("seikika"))
    assert done["status"] == "succeeded" and len(records) >= 4, (done, records)
    refused(eks("other"), "AWS STS returned HTTP 403")
    refused(eks("seikika", "another-cluster"), "401")

    print("2. AKS: a federated token, checked by the API server's OpenID Connect")
    # The API server fetches Keycloak's keys at its next try, up to ten seconds after it started.
    deadline = time.monotonic() + 40
    while (found := read(aks("seikika")))[0][
        "status"
    ] != "succeeded" and time.monotonic() < deadline:
        time.sleep(2)
    assert found == (done, records), found
    refused(aks("other"), "Microsoft Entra ID returned HTTP 40")

    print("3. GKE: the request that Google's own library makes")
    services.asked.clear()
    refused({"gke": {}}, "401")  # this cluster does not know Google's tokens
    [ours] = [
        (method, target, headers["metadata-flavor"])
        for method, host, target, headers in services.asked
        if host == "metadata.google.internal"
    ]
    services.asked.clear()
    os.environ["GCE_METADATA_HOST"] = "127.0.0.1:80"
    from google.auth import compute_engine
    import google.auth.transport.requests as transport

    session = transport.Request()
    session.session.trust_env = False
    compute_engine.Credentials(
        scopes=[
            "https://www.googleapis.com/auth/cloud-platform",
            "https://www.googleapis.com/auth/userinfo.email",
        ]
    ).refresh(session)
    theirs = [
        (method, target, headers["metadata-flavor"])
        for method, _, target, headers in services.asked
        if "/token" in target
    ]
    assert theirs == [ours], (theirs, ours)
    print("cloud sign-in against a real API server: PASS")


if __name__ == "__main__":
    main(*(str(Path(argument).resolve()) for argument in sys.argv[1:3]))
