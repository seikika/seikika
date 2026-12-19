"""Direct ServiceAccount bindings and Service selectors, without prejoining permissions."""

from collections import defaultdict

PROVIDER = "kubernetes"
KINDS = (
    "Pod",
    "Service",
    "ServiceAccount",
    "Role",
    "RoleBinding",
    "ClusterRole",
    "ClusterRoleBinding",
)
PLURALS = (
    "pods",
    "services",
    "serviceaccounts",
    "roles.rbac.authorization.k8s.io",
    "rolebindings.rbac.authorization.k8s.io",
    "clusterroles.rbac.authorization.k8s.io",
    "clusterrolebindings.rbac.authorization.k8s.io",
)


def fetch(run, scope):
    data = {}
    for kind, resource in zip(KINDS, PLURALS):
        page = run(
            "kubectl",
            "--context",
            scope,
            "get",
            resource,
            "--all-namespaces",
            "-o",
            "json",
        )
        if page["metadata"].get("continue"):
            raise ValueError("incomplete Kubernetes list")
        rows = []
        for item in page["items"]:
            if item["kind"] != kind:
                raise ValueError("unexpected Kubernetes kind")
            # Exclude pod environment variables, commands, volumes and annotations.
            row = {
                "metadata": {
                    k: v
                    for k, v in item["metadata"].items()
                    if k in ("name", "namespace", "labels", "uid")
                }
            }
            if kind in ("Pod", "Service"):
                row["spec"] = {
                    k: v
                    for k, v in item["spec"].items()
                    if k in ("type", "selector", "serviceAccountName")
                }
            for key in ("rules", "roleRef", "subjects"):
                if key in item:
                    row[key] = item[key]
            rows.append(row)
        data[kind] = rows
    return data


def cost_center(labels):
    return (labels if labels is not None else {}).get("billing.example.com/center", "")


def counts(raw):
    return {k: len(raw[k]) for k in KINDS}


def resource_rules(role):
    # Kubernetes can mix non-resource URLs and resource grants in one ClusterRole.
    rules = role.get("rules")
    if rules is None:
        return []
    if not isinstance(rules, list):
        raise ValueError("invalid RBAC rules")
    result = []
    for rule in rules:
        if rule.get("nonResourceURLs"):
            if "apiGroups" in rule or "resources" in rule:
                raise ValueError("mixed resource and URL grant")
            continue
        for field in ("apiGroups", "resources", "verbs"):
            values = rule.get(field)
            if (
                not isinstance(values, list)
                or not values
                or not all(isinstance(v, str) for v in values)
            ):
                raise ValueError("incomplete RBAC resource grant")
        result.append(rule)
    return result


def subjects(binding, namespace):
    accounts = set()
    for subject in binding.get("subjects") or []:
        if subject["kind"] == "ServiceAccount":
            account_ns = subject.get("namespace") or namespace
            if account_ns == "_" or not subject["name"] or subject.get("apiGroup"):
                raise ValueError("invalid service account subject")
            accounts.add((account_ns, subject["name"]))
        elif subject["kind"] not in {"User", "Group"}:
            raise ValueError("unsupported RBAC subject")
    return sorted(accounts)


def normalize(scope, raw, owners):
    inventory = {}
    for kind in KINDS:
        rows = inventory[kind] = {}
        for obj in raw[kind]:
            meta = obj["metadata"]
            if obj.get("kind", kind) != kind or not meta["name"] or "/" in meta["name"]:
                raise ValueError("invalid object identity")
            if kind.startswith("Cluster"):
                if meta.get("namespace"):
                    raise ValueError("unexpected namespace on cluster identity")
            elif (
                not meta["namespace"]
                or meta["namespace"] == "_"
                or "/" in meta["namespace"]
            ):
                raise ValueError("invalid namespace")
            key = (
                "_" if kind.startswith("Cluster") else meta["namespace"],
                meta["name"],
            )
            if key in rows:
                raise ValueError(f"duplicate {kind} {key}")
            rows[key] = obj

    def uid(kind, key):
        return f"{kind}:{scope}/{key[0]}/{key[1]}"

    def record(kind, key, **data):
        name = uid(kind, key)
        return dict(
            type="record", kind=kind, externalId=name, data=dict(id=name, **data)
        )

    accounts = inventory["ServiceAccount"]
    for key in accounts:
        yield record("account", key)
    pods = defaultdict(list)
    for key, obj in inventory["Pod"].items():
        meta = obj["metadata"]
        acct = key[0], obj["spec"].get("serviceAccountName") or "default"
        if acct not in accounts:
            raise ValueError("unresolved pod account")
        labels = meta.get("labels") or {}
        if not meta["uid"] or not isinstance(labels, dict):
            raise ValueError("invalid Pod metadata")
        pods[key[0]].append((uid("pod", key), labels))
        native = "/".join(key)
        owner = owners.get(native, "")
        yield "workload", native, key[1], "cluster"
        yield record(
            "pod", key, uid=meta["uid"], account=uid("account", acct), owner=owner
        )
    for key, obj in inventory["Service"].items():
        selector = obj["spec"].get("selector") or {}
        mode = obj["spec"].get("type", "ClusterIP")
        if mode not in (
            "ClusterIP",
            "LoadBalancer",
            "NodePort",
            "ExternalName",
        ) or not isinstance(selector, dict):
            raise ValueError("invalid Service specification")
        if mode == "LoadBalancer" and not selector:
            raise ValueError("selectorless load balancer needs EndpointSlice evidence")
        targets = [
            pid
            for pid, labels in pods[key[0]]
            if selector and selector.items() <= labels.items()
        ]
        yield record(
            "service",
            key,
            mode=mode,
            targets=targets,
            costCenter=cost_center(obj["metadata"].get("labels")),
        )
    for kind in ("Role", "ClusterRole"):
        for key, obj in inventory[kind].items():
            yield record("role", key, rules=resource_rules(obj))
    for kind in ("RoleBinding", "ClusterRoleBinding"):
        for key, obj in inventory[kind].items():
            ref = obj["roleRef"]
            target = ("_" if ref["kind"] == "ClusterRole" else key[0], ref["name"])
            if (
                ref.get("apiGroup", "rbac.authorization.k8s.io")
                != "rbac.authorization.k8s.io"
                or ref["kind"] not in ("Role", "ClusterRole")
                or target not in inventory[ref["kind"]]
            ):
                raise ValueError("unresolved role")
            grants = set()
            for account in subjects(obj, key[0]):
                if account not in accounts:
                    raise ValueError("unresolved binding account")
                grants.add(uid("account", account))
            yield record(
                "binding", key, role=uid("role", target), accounts=sorted(grants)
            )


def assignments(scope, raw):
    for kind in ("RoleBinding", "ClusterRoleBinding"):
        for binding in raw[kind]:
            meta = binding["metadata"]
            ns = "_" if kind == "ClusterRoleBinding" else meta["namespace"]
            ref = binding["roleRef"]
            role_ns = "_" if ref["kind"] == "ClusterRole" else ns
            for account, name in subjects(binding, ns):
                yield (
                    f"account:{scope}/{account}/{name}",
                    f"binding:{scope}/{ns}/{meta['name']}",
                    f"role:{scope}/{role_ns}/{ref['name']}",
                    ns,
                )
