"""The clouds' sign-in services under their own names, on this machine.

- AWS STS: moto answers AssumeRoleWithWebIdentity after this file checked the pod's token against the
  cluster's keys. GetCallerIdentity is answered only if botocore, AWS's own signer, makes the same
  signature from the secret that moto handed out.
- Microsoft Entra ID: Keycloak, which trusts the cluster's service accounts as Entra's federated
  credentials do. The path is rewritten, and client_id is checked here (see `entra`).
- Google's metadata server: it records the request, so that it can be compared with google-auth's.
"""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import ssl
import sys
import threading
from urllib.error import HTTPError
from urllib.parse import parse_qs, parse_qsl, urlencode, urlsplit
from urllib.request import Request, urlopen
import xml.etree.ElementTree as ElementTree

from botocore.auth import SigV4QueryAuth
from botocore.awsrequest import AWSRequest
from botocore.credentials import Credentials
import jwt
from moto.server import ThreadedMotoServer

ACCOUNT = "123456789012"
ROLE = f"arn:aws:iam::{ACCOUNT}:role/seikika"
STS = "sts.eu-west-1.amazonaws.com"
ENTRA = "login.microsoftonline.com"
GOOGLE_TOKEN = "ya29.stand-in"


class Clouds:
    def __init__(self, keys, subject, keycloak, tenant, client):
        self.keys, self.subject, self.keycloak = keys, subject, keycloak
        self.tenant, self.client = tenant, client
        self.issued = {}
        self.asked = []
        self.moto = ThreadedMotoServer(ip_address="127.0.0.1", port=0, verbose=False)
        self.moto.start()
        self.moto_port = self.moto.get_host_and_port()[1]

    def assume_role(self, body):
        form = dict(parse_qsl(body.decode()))
        key = jwt.PyJWKClient(
            self.keys["url"], ssl_context=self.keys["tls"]
        ).get_signing_key_from_jwt(form["WebIdentityToken"])
        claims = jwt.decode(
            form["WebIdentityToken"],
            key.key,
            algorithms=["RS256"],
            audience="sts.amazonaws.com",
        )
        if claims["sub"] != self.subject or form["RoleArn"] != ROLE:
            return (
                403,
                "text/xml",
                (
                    b"<ErrorResponse><Error><Code>AccessDenied</Code><Message>Not authorized to "
                    b"perform sts:AssumeRoleWithWebIdentity</Message></Error></ErrorResponse>"
                ),
            )
        with urlopen(
            Request(
                f"http://127.0.0.1:{self.moto_port}/",
                data=body,
                headers={
                    "Host": STS,
                    "Content-Type": "application/x-www-form-urlencoded",
                },
            ),
            timeout=20,
        ) as answer:
            text = answer.read()
        found = {
            node.tag.split("}")[-1]: node.text
            for node in ElementTree.fromstring(text).iter()
        }
        self.issued[found["AccessKeyId"]] = Credentials(
            found["AccessKeyId"], found["SecretAccessKey"], found["SessionToken"]
        )
        return 200, "text/xml", text

    def caller_identity(self, target, headers):
        query = {
            name: values[0] for name, values in parse_qs(urlsplit(target).query).items()
        }
        credentials = self.issued.get(query["X-Amz-Credential"].split("/")[0])
        if (
            not credentials
            or signature(credentials, query, headers) != query["X-Amz-Signature"]
        ):
            refusal = {
                "Error": {"Code": "SignatureDoesNotMatch", "Type": "Sender"},
                "RequestId": "run",
            }
            return 403, "application/json", json.dumps(refusal).encode()
        answer = {
            "GetCallerIdentityResponse": {
                "GetCallerIdentityResult": {
                    "Account": ACCOUNT,
                    "UserId": "AROARUN:seikika-connector-kubernetes",
                    "Arn": f"arn:aws:sts::{ACCOUNT}:assumed-role/seikika/seikika-connector-kubernetes",
                },
                "ResponseMetadata": {"RequestId": "run"},
            }
        }
        return 200, "application/json", json.dumps(answer).encode()

    def entra(self, path, body):
        assert path == f"/{self.tenant}/oauth2/v2.0/token", path
        form = dict(parse_qsl(body.decode(), strict_parsing=True))
        # Entra needs the application's id. Keycloak finds the application by the token's subject,
        # and refuses a client_id that is not that subject.
        assert form.pop("client_id") == self.client, form
        target = f"{self.keycloak}/realms/{self.tenant}/protocol/openid-connect/token"
        return self.forward(target, urlencode(form).encode())

    def forward(self, target, body=None):
        headers = {
            "X-Forwarded-Proto": "https",
            "X-Forwarded-Host": ENTRA,
            "X-Forwarded-Port": "443",
        }
        try:
            with urlopen(
                Request(target, data=body, headers=headers), timeout=20
            ) as answer:
                return answer.status, answer.headers["content-type"], answer.read()
        except HTTPError as error:
            return error.code, error.headers["content-type"], error.read()

    def answer(self, method, target, headers, body):
        host = headers["host"].split(":")[0]
        self.asked.append((method, host, target, headers))
        if host == STS:
            return (
                self.assume_role(body)
                if method == "POST"
                else self.caller_identity(target, headers)
            )
        if host == ENTRA:
            return (
                self.entra(target, body)
                if method == "POST"
                else self.forward(self.keycloak + target)
            )
        token = {
            "access_token": GOOGLE_TOKEN,
            "expires_in": 3599,
            "token_type": "Bearer",
            "email": "portal@acme.example",
            "scopes": [],
        }  # what google-auth asks for first
        return 200, "application/json", json.dumps(token).encode()


def signature(credentials, query, headers):
    """botocore's signature of the same request, for the moment it was made instead of now."""
    signer = SigV4QueryAuth(
        credentials, "sts", "eu-west-1", expires=int(query["X-Amz-Expires"])
    )
    signed = [
        name for name in query["X-Amz-SignedHeaders"].split(";") if name != "host"
    ]
    request = AWSRequest(
        method="GET",
        headers={name: headers[name] for name in signed},
        url=f"https://{STS}/?Action={query['Action']}&Version={query['Version']}",
    )
    request.context["timestamp"] = query["X-Amz-Date"]
    signer._modify_request_before_signing(request)
    return signer.signature(
        signer.string_to_sign(request, signer.canonical_request(request)), request
    )


def serve(clouds, port, certificate=None):
    class Handler(BaseHTTPRequestHandler):
        def reply(self):
            body = self.rfile.read(int(self.headers.get("content-length") or 0))
            headers = {name.lower(): value for name, value in self.headers.items()}
            try:
                status, kind, text = clouds.answer(
                    self.command, self.path, headers, body
                )
            except (
                Exception
            ) as error:  # a refused token is an answer, and the run prints it
                print(f"{self.command} {headers['host']}: {error!r}", file=sys.stderr)
                status, kind, text = 403, "text/plain", repr(error).encode()
            self.send_response(status)
            self.send_header("content-type", kind or "text/plain")
            self.send_header("metadata-flavor", "Google")
            self.send_header("content-length", str(len(text)))
            self.end_headers()
            self.wfile.write(text)

        do_GET = do_POST = reply

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", port), Handler)
    if certificate:
        context = ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)
        context.minimum_version = ssl.TLSVersion.TLSv1_2
        context.load_cert_chain(*certificate)
        server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server.server_address[1]
