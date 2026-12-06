"""Seed an isolated GitLab harness, then compare its Rust and Python connector results."""

from datetime import date, timedelta
import json
import os
from pathlib import Path
import sys
from urllib.parse import urlsplit
from urllib.request import Request, urlopen

from check import AREA, clean_env, line, messages, run, success


def main():
    harness = dict(
        row.split("=", 1) for row in Path(sys.argv[1]).read_text().splitlines()
    )
    url = harness["GITLAB_URL"]
    if urlsplit(url).hostname != "127.0.0.1" or urlsplit(url).scheme != "http":
        raise ValueError("expected the disposable loopback GitLab harness")
    root = harness["GITLAB_ROOT_TOKEN"]
    bin_dir = Path(sys.argv[2]).resolve()

    def create(endpoint, **body):
        request = Request(
            url + "/api/v4" + endpoint,
            data=json.dumps(body).encode(),
            method="POST",
            headers={"PRIVATE-TOKEN": root, "Content-Type": "application/json"},
        )
        with urlopen(request, timeout=60) as reply:
            return json.load(reply)

    name = f"sdk-inventory-{os.getpid()}"
    group = create("/groups", name=name, path=name, visibility="private")
    team = create(
        "/groups",
        name="Platform",
        path="platform",
        parent_id=group["id"],
        visibility="private",
    )
    runtime = create(
        "/groups",
        name="Runtime",
        path="runtime",
        parent_id=team["id"],
        visibility="private",
    )
    project = create(
        "/projects",
        name="Runner",
        path="runner",
        namespace_id=runtime["id"],
        visibility="private",
        initialize_with_readme=True,
    )

    def user(suffix):
        username = f"{name}-{suffix}"
        return create(
            "/users",
            name=suffix,
            username=username,
            email=username + "@example.test",
            password=os.urandom(24).hex(),
            skip_confirmation=True,
        )

    reader, guest = user("reader"), user("guest")
    create(f"/groups/{group['id']}/members", user_id=reader["id"], access_level=30)
    create(f"/groups/{team['id']}/members", user_id=guest["id"], access_level=10)
    token = create(
        f"/users/{reader['id']}/personal_access_tokens",
        name="local-reader",
        scopes=["read_api"],
        expires_at=(date.today() + timedelta(days=2)).isoformat(),
    )["token"]
    config = {"group": name, "url": url}
    env = {
        **clean_env(),
        "GITLAB_TOKEN": token,
        "SEIKIKA_CONNECTOR_CONFIG": json.dumps(config),
    }
    cli = bin_dir / "seikika"
    portal = AREA.parents[1] / "examples/federated-actions/gitlab-org"
    actual = {}
    for impl, program in {
        "Rust": [bin_dir / "seikika-connector-gitlab"],
        "Python": [sys.executable, AREA / "python/gitlab.py"],
    }.items():
        kit = success(
            run(
                [
                    cli,
                    "connector",
                    "test",
                    "--name",
                    "gitlab",
                    "--portal",
                    portal,
                    "--config",
                    json.dumps(config),
                    "--",
                    *program,
                ],
                env=env,
            )
        )
        records = messages(
            success(
                run(
                    [
                        cli,
                        "connector",
                        "drive",
                        "--kinds",
                        "group,project",
                        "--",
                        *program,
                    ],
                    env=env,
                )
            )
        )
        by_id = {r["externalId"]: r for r in records}
        top_id = f"gitlab:group/{name}"
        team_id = f"{top_id}/platform"
        project_id = f"gitlab:project/{project['id']}"
        assert len(records) == len(by_id) == 4
        groups = by_id[top_id]["data"]
        assert (
            groups["access"][reader["username"]] == 30
            and reader["username"] in groups["members"]
        )
        subgroup = by_id[team_id]["data"]
        assert subgroup["parent"] == name and subgroup["slug"] == name + "/platform"
        assert (
            subgroup["name"] == "Platform"
            and subgroup["access"][guest["username"]] == 10
        )
        assert guest["username"] not in subgroup["members"]
        assert by_id[team_id + "/runtime"]["data"]["parent"] == name + "/platform"
        assert by_id[project_id]["data"]["id"] == project["id"]
        assert by_id[project_id]["data"]["path"] == name + "/platform/runtime/runner"
        assert by_id[project_id]["data"]["namespace"] == name + "/platform/runtime"
        for kind, existing, missing in [
            ("group", team_id, "gitlab:group/missing"),
            ("project", project_id, "gitlab:project/99999999"),
        ]:
            request = {
                "type": "command",
                "command_id": "cmd_scoped",
                "command": "refresh",
                "kind": kind,
                "external_ids": [existing, missing],
                "priority": "interactive",
                "deadline": "2099-01-01T00:00:00Z",
            }
            reg, ack, record, miss, end = messages(
                success(run(program, input=line(request), env=env))
            )
            assert reg["type"] == "register" and ack == {
                "type": "ack",
                "command_id": "cmd_scoped",
            }
            assert record == {
                **by_id[existing],
                "type": "record",
                "command_id": "cmd_scoped",
            }
            assert miss == {
                "type": "not_found",
                "kind": kind,
                "externalId": missing,
                "command_id": "cmd_scoped",
            }
            assert end["status"] == "succeeded" and end["counts"] == {
                "records": 1,
                "not_found": 1,
            }
        actual[impl] = by_id
        print(
            f"{impl} GitLab: {kit.decode().splitlines()[-1]}; 3 groups, 1 project, both scoped refreshes passed",
            flush=True,
        )
    assert actual["Python"] == actual["Rust"]
    print(
        "GitLab CE: every Python record ID, kind and data field matched the Rust connector",
        flush=True,
    )


if __name__ == "__main__":
    main()
