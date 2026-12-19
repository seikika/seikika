"""Run the Azure and Google storage SDK pagers on original synthetic API pages."""

import json
import io
import runpy
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit
import time

from azure.core.credentials import AccessToken
from azure.mgmt.storage import StorageManagementClient
from google.auth.credentials import AnonymousCredentials
from google.cloud.storage import Client
import requests

from fixtures import ROOT

R = runpy.run_path(str(ROOT / "integrations/cloud/refresh.py"))
SUB = "00000000-0000-0000-0000-000000000001"
PROJECT = "123456789012"
BASE = f"/subscriptions/{SUB}/resourceGroups/rg/providers/Microsoft.Storage/storageAccounts/"
check = R["check"]


class Local:
    def get_token(self, *args, **kwargs):
        return AccessToken("synthetic", int(time.time()) + 3600)


def response(req, body, code=200):
    res = requests.Response()
    res.request = req
    res.status_code = code
    res.url = req.url
    res.headers["Content-Type"] = "application/json"
    res._content = json.dumps(body).encode()
    res._content_consumed = True
    res.raw = io.BytesIO(res._content)
    return res


def read(provider, inject_error):
    calls = []

    def send(session, req, **kwargs):
        url = urlsplit(req.url)
        query = parse_qs(url.query)
        check(req.method == "GET", "unexpected SDK method")
        calls.append(url.hostname)
        check(len(calls) <= 2, "unexpected additional page")
        if len(calls) == 2 and inject_error:
            return response(
                req, dict(error=dict(code="Forbidden", message="test")), 403
            )
        if provider == "azure":
            check(
                url.hostname == "management.azure.com" and SUB in url.path,
                "wrong Azure request",
            )
            second = "next" in query
            name = "checkoutdemo" + str(int(second))
            body = dict(
                value=[
                    dict(
                        id=BASE + name,
                        name=name,
                        location="westus",
                        type="Microsoft.Storage/storageAccounts",
                    )
                ]
            )
            if not second:
                body["nextLink"] = "https://management.azure.com" + url.path + "?next=2"
        else:
            check(
                url.hostname == "storage.googleapis.com"
                and query["project"] == [PROJECT],
                "wrong GCS request",
            )
            second = "pageToken" in query
            name = "storage-demo-" + str(int(second))
            body = dict(
                items=[
                    dict(
                        kind="storage#bucket",
                        id=name,
                        name=name,
                        projectNumber=PROJECT,
                        location="US",
                    )
                ]
            )
            if not second:
                body["nextPageToken"] = "next"
        return response(req, body)

    with (
        patch.object(requests.Session, "send", send),
        patch("socket.socket.connect", side_effect=RuntimeError("unexpected network")),
    ):
        if provider == "azure":
            with StorageManagementClient(Local(), SUB, retry_total=0) as client:
                data = [
                    dict(id=a.id, name=a.name, location=a.location)
                    for a in client.storage_accounts.list()
                ]
        else:
            client = Client(project=PROJECT, credentials=AnonymousCredentials())
            try:
                data = [
                    dict(
                        name=b.name,
                        projectNumber=str(b.project_number),
                        location=b.location,
                    )
                    for b in client.list_buckets(retry=None)
                ]
            finally:
                client.close()
    check(len(calls) == len(data) == 2, "incomplete SDK fixture")
    return data


def exercise():
    from azure.core.exceptions import HttpResponseError
    from google.api_core.exceptions import Forbidden

    plans = {}
    snapshots = {}
    for provider, scope, kind in (
        ("azure", SUB, "accounts"),
        ("gcp", PROJECT, "buckets"),
    ):
        try:
            read(provider, True)
        except (HttpResponseError, Forbidden) as error:
            check(
                getattr(error, "status_code", getattr(error, "code", None)) == 403,
                "unexpected failure",
            )
        else:
            raise ValueError("SDK accepted denied second page")
        rows = read(provider, False)
        raw = R["adapter"](provider)["fetch"](lambda *args: rows, scope)
        plans[provider] = dict(
            provider=provider, scopes={scope: dict(minimum={kind: 2})}
        )
        snapshots[provider] = dict(
            provider=provider, observed=time.time(), scopes={scope: raw}
        )
    report = R["evaluate"](plans, snapshots)["report"]
    actual = set(report["scores"]["cloud-resource"])
    expected = {
        f"cloud-resource:azure/{SUB}/storage-account/{BASE.lower()}checkoutdemo{i}"
        for i in range(2)
    }
    expected.update(
        f"cloud-resource:gcp/{PROJECT}/bucket/storage-demo-{i}" for i in range(2)
    )
    check(actual == expected, "SDK identities differ")
    return dict(matched=len(actual), pagesPerProvider=2, deniedSecondPages=2)


if __name__ == "__main__":
    print(json.dumps(exercise(), indent=2))
