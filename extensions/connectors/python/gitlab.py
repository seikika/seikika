"""Read GitLab groups, direct memberships and projects for the federated org portal."""

from http.client import HTTPConnection, HTTPSConnection
import json
import os
from urllib.parse import quote, urlsplit

from seikika_connector import ConnectorError, RecordKind, serve


PAGE_SIZE = 100
MAX_PAGES = 1000


class GitLab:
    def __init__(self, config):
        self.group = quote(config["group"], safe="")
        base = config.get("url", "https://gitlab.com").rstrip("/")
        self.api = urlsplit(config.get("apiUrl", base + "/api/v4"))
        if (
            not self.group
            or self.api.scheme not in ("http", "https")
            or not self.api.hostname
            or self.api.username is not None
            or self.api.query
            or self.api.fragment
        ):
            raise ValueError("expected a GitLab group and HTTP(S) base URL")
        token = config.get("token") or os.environ.get("GITLAB_TOKEN")
        self.headers = {"PRIVATE-TOKEN": token} if token else {}
        self.min_access = config.get("minAccess", 30)

    def get(self, path):
        client = HTTPSConnection if self.api.scheme == "https" else HTTPConnection
        connection = client(self.api.hostname, self.api.port, timeout=10)
        try:
            connection.request(
                "GET", self.api.path.rstrip("/") + path, headers=self.headers
            )
            reply = connection.getresponse()
            if reply.status == 404:
                return None
            if reply.status != 200:
                raise ConnectorError("upstream", f"GitLab returned HTTP {reply.status}")
            return json.load(reply)
        finally:
            connection.close()

    def pages(self, path):
        separator = "&" if "?" in path else "?"
        for page in range(1, MAX_PAGES + 1):
            rows = self.get(f"{path}{separator}per_page={PAGE_SIZE}&page={page}")
            if not isinstance(rows, list):
                raise ConnectorError("upstream", "missing GitLab list response")
            yield from rows
            if len(rows) < PAGE_SIZE:
                return
        raise ConnectorError("limit", "GitLab scan exceeded page limit")

    def group_data(self, group):
        path = group["full_path"]
        members = self.pages("/groups/" + quote(path, safe="") + "/members")
        access = {
            m["username"]: m["access_level"]
            for m in members
            if isinstance(m.get("username"), str)
            and type(m.get("access_level")) is int
            and m.get("state", "active") == "active"
        }
        data = {
            "slug": path,
            "name": group["name"],
            "access": access,
            "members": sorted(
                user for user, level in access.items() if level >= self.min_access
            ),
        }
        if "/" in path:
            data["parent"] = path.rsplit("/", 1)[0]
        return data

    def groups(self):
        root = self.get("/groups/" + self.group)
        if root is None:
            raise ConnectorError("upstream", "configured GitLab group was not found")
        yield "gitlab:group/" + root["full_path"], self.group_data(root)
        for group in self.pages("/groups/" + self.group + "/descendant_groups"):
            yield "gitlab:group/" + group["full_path"], self.group_data(group)

    def group_by_id(self, external):
        prefix = "gitlab:group/"
        if not external.startswith(prefix):
            return None
        group = self.get("/groups/" + quote(external[len(prefix) :], safe=""))
        return self.group_data(group) if group is not None else None

    @staticmethod
    def project_data(project):
        return {
            "id": project["id"],
            "path": project["path_with_namespace"],
            "namespace": project["path_with_namespace"].rpartition("/")[0] or None,
            "name": project["name"],
            "default_branch": project.get("default_branch"),
            "archived": project.get("archived", False),
            "web_url": project["web_url"],
        }

    def projects(self):
        for project in self.pages(
            "/groups/" + self.group + "/projects?include_subgroups=true&archived=false"
        ):
            yield f"gitlab:project/{project['id']}", self.project_data(project)

    def project_by_id(self, external):
        prefix = "gitlab:project/"
        if not external.startswith(prefix):
            return None
        project = self.get("/projects/" + quote(external[len(prefix) :], safe=""))
        return self.project_data(project) if project is not None else None


if __name__ == "__main__":
    source = GitLab(json.loads(os.environ["SEIKIKA_CONNECTOR_CONFIG"]))
    serve(
        "gitlab",
        "0.1.0",
        {
            "group": RecordKind(source.groups, source.group_by_id),
            "project": RecordKind(source.projects, source.project_by_id),
        },
    )
