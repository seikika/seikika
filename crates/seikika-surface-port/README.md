# seikika-surface-port

[Configure the Port integration](https://seikika.com/connectors/port/).

This supervised surface serves the Seikika catalog under `/x/<name>/v1` using Port's catalog REST API. Each request uses the caller's Seikika authorization. The surface builds its view per request so permission changes take effect on the next read.

```yaml
surfaces:
  - name: port
    package: builtin:port
    config:
      includeImports: true
      kinds:
        Component:
          blueprint: service
          properties:
            lifecycle: {type: string, title: Lifecycle}
```

Each native kind mapping declares a unique blueprint name, property schemas and optional relations. A relation maps an existing Seikika outbound relation to a configured Port blueprint, with `target` and optional `many`. Native entities use their Seikika IDs as Port identifiers when representable. Imported blueprints use installation-prefixed identifiers such as `acme__service`. Imported entities retain their Port identifiers and their visible properties. Relations are projected only when the caller can see both ends.

| Endpoint | Behavior |
| --- | --- |
| `GET /v1/blueprints` and `GET /v1/blueprints/{blueprint}` | List and retrieve the caller's projected blueprints. |
| `GET /v1/blueprints/{blueprint}/entities[/{identifier}]` | List or retrieve projected entities, with repeated `include` and `exclude` query parameters. |
| `POST /v1/blueprints/{blueprint}/entities/search` | Search a blueprint with `query`, `limit`, `from`, `include`, and `exclude` in the body. |
| `POST /v1/blueprints/{blueprint}/entities/search/count` | Count matched entities. |
| `POST /v1/entities/search` | Search across blueprints. |
| `POST /v1/auth/access_token` | Exchange explicitly enrolled machine credentials when the mount configures this path. |

The filter grammar covers nested `and` and `or` queries, equality, numeric and string comparisons, inclusion, prefix and suffix matching, and presence checks. Context-dependent rules, relation traversal, date presets, and dynamic Port behavior return 422. Requests outside the catalog read surface return 501.

Use Seikika sign-in for interactive access. For clients that expect Port's client credentials exchange, add the following beside the surface's `config`. Use a least-privilege Seikika user and distinct randomly generated secrets of at least 32 bytes. Share these server-side configuration values among replicas serving the same portal. Rotate credentials with an operator rollout.

```yaml
tokenExchange:
  path: /v1/auth/access_token
  clientId: port-catalog-reader
  clientSecret: ${secret:surface-port-client}
  signingKey: ${secret:surface-port-signing}
  user: user:port-catalog-reader
```

Set the client's Port base URL to `https://PORTAL/x/port` if it adds `/v1`, or `https://PORTAL/x/port/v1` if it expects a versioned URL. Use the client ID and client secret above. The signing key stays with Seikika. Tokens expire after five minutes and grant access only at the configured mount. See the [operator example](../../examples/port-federation/README.md).
