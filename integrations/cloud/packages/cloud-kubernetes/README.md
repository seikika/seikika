# Kubernetes workload review

Use kubectl with an explicit context for each scope and read-only list access to
the seven kinds below. The capture excludes commands, volumes, environment values
and annotations. Treat labels, identities and permissions as sensitive. Use an
operator-only portal for this trial. [Run the package](../../README.md) with
kubernetes-plan.json and kubernetes.json.

```json
{
  "provider":"kubernetes",
  "scopes":{"demo":{
    "minimum":{"Pod":3,"Service":1,"ServiceAccount":2,"Role":1,"RoleBinding":1,"ClusterRole":0,"ClusterRoleBinding":0},
    "owners":{"shop-0/api":"group:payments","shop-0/job":"group:payments"},
    "requiredIds":["binding:demo/shop-0/grant"]
  }}
}
```

The workload rule starts at each Pod. It checks inbound Service selectors and
walks runsAs, reverse grants and references to the role. The same rule must match
the core API group, ConfigMaps and get, including wildcards. The rule covers direct
ServiceAccount subjects in RoleBindings and ClusterRoleBindings. Groups, users,
impersonation, effective credentials, ingress, EndpointSlices, network policy and
actual internet exposure remain outside its scope. A selectorless LoadBalancer
stops collection. A positive review asks the owner to confirm the need for access.
A passing result only covers this direct-grant question.

Owner keys are namespace/name. Use the namespace of the binding to identify the
target namespace for a namespaced permission. A ServiceAccount subject may live in
a different namespace. Cluster-scoped role and binding keys use an underscore in
the namespace position. Recheck assignments when workloads roll over.
